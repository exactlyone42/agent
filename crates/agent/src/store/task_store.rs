use crate::prelude::*;
use crate::store::{
    append::record_event,
    approval_limits::EXPECTED_ROWS_CHANGED,
    approvals::TaskSpec,
    close_intents::close_intents,
    conversation::add_message,
    instructions::settle_instructions,
    migrate::migrate,
    sqlite_settings::{
        FIRST_SEQ, FOREIGN_KEYS_ON, JOURNAL_MODE_WAL, MAX_SPEC_BYTES, MIN_SQLITE_VERSION,
        PRAGMA_JOURNAL_MODE, PRAGMA_SYNCHRONOUS, PRAGMA_TRUSTED_SCHEMA, SYNCHRONOUS_FULL,
        SYNCHRONOUS_MODE_FULL,
    },
    task_lock::TaskLocks,
    task_state::INTERRUPTED,
};
use crate::task::{ArtifactState, TaskError, TaskReport};

#[derive(Clone, Copy, PartialEq)]
pub enum StoreAccess {
    Read,
    Write,
    Create,
}

#[derive(Debug, Serialize)]
pub struct TaskRecord {
    pub task_id: String,
    pub schema_version: i64,
    pub generation: i64,
    pub state: String,
    pub recorded_state: String,
    pub artifact_created: Option<bool>,
    pub last_seq: i64,
    pub updated_at: String,
}

pub struct TaskStore {
    pub(crate) connection: Connection,
    pub(crate) schema_version: i64,
    pub(crate) locks: TaskLocks,
}

impl TaskStore {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::connect(path, StoreAccess::Create)
    }

    pub fn read(path: &Path) -> Result<Self, StoreError> {
        Self::connect(path, StoreAccess::Read)
    }

    pub fn write(path: &Path) -> Result<Self, StoreError> {
        Self::connect(path, StoreAccess::Write)
    }

    fn connect(path: &Path, access: StoreAccess) -> Result<Self, StoreError> {
        let create = access == StoreAccess::Create;
        if rusqlite::version_number() < MIN_SQLITE_VERSION {
            return Err(StoreError::Incompatible);
        }
        let flags = if create {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
        } else if access == StoreAccess::Write {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        let mut connection = open_connection(path, flags)?;
        let (application, version) = stored_versions(&connection)?;
        if !matches!(
            (application, version),
            (UNSET_APPLICATION_ID, UNSET_USER_VERSION)
                | (APPLICATION_ID, FIRST_SCHEMA_VERSION..=SCHEMA_VERSION)
        ) {
            return Err(StoreError::Incompatible);
        }
        if version == UNSET_USER_VERSION && !create {
            return Err(StoreError::Incompatible);
        }
        if access == StoreAccess::Write && version != SCHEMA_VERSION {
            return Err(StoreError::Incompatible);
        }
        if create && version < SCHEMA_VERSION {
            migrate(&mut connection, path)?;
        }
        let journal: String = if create {
            connection.pragma_update_and_check(
                None,
                PRAGMA_JOURNAL_MODE,
                JOURNAL_MODE_WAL,
                |r| r.get(0),
            )?
        } else {
            connection.pragma_query_value(None, PRAGMA_JOURNAL_MODE, |r| r.get(0))?
        };
        connection.pragma_update(None, PRAGMA_SYNCHRONOUS, SYNCHRONOUS_MODE_FULL)?;
        connection.pragma_update(None, PRAGMA_FOREIGN_KEYS, true)?;
        connection.pragma_update(None, PRAGMA_TRUSTED_SCHEMA, false)?;
        let synchronous: i64 =
            connection.pragma_query_value(None, PRAGMA_SYNCHRONOUS, |r| r.get(0))?;
        let foreign_keys: i64 =
            connection.pragma_query_value(None, PRAGMA_FOREIGN_KEYS, |r| r.get(0))?;
        if (create && journal != JOURNAL_MODE_WAL)
            || synchronous != SYNCHRONOUS_FULL
            || foreign_keys != FOREIGN_KEYS_ON
        {
            return Err(StoreError::Incompatible);
        }
        let schema_version =
            connection.pragma_query_value(None, PRAGMA_USER_VERSION, |r| r.get(0))?;
        Ok(Self {
            connection,
            schema_version,
            locks: TaskLocks::beside(path),
        })
    }

    fn missing_cause(
        transaction: &Transaction<'_>,
        task_id: &str,
    ) -> Result<StoreError, StoreError> {
        let exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE task_id=?1)",
            [task_id],
            |r| r.get(0),
        )?;
        if exists {
            return Ok(StoreError::Conflict);
        }
        Ok(StoreError::NotFound)
    }

    pub fn start(&mut self) -> Result<(String, i64), StoreError> {
        self.create_task(None)
    }

    pub fn start_spec(&mut self, spec: &TaskSpec) -> Result<(String, i64), StoreError> {
        self.locks.take_run_slot()?;
        self.create_task(Some(spec))
    }

    fn create_task(&mut self, spec: Option<&TaskSpec>) -> Result<(String, i64), StoreError> {
        let spec_json = spec
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| StoreError::InvalidSpec)?;
        if spec_json
            .as_ref()
            .is_some_and(|value| value.len() > MAX_SPEC_BYTES)
        {
            return Err(StoreError::InvalidSpec);
        }
        let task_id = Uuid::new_v4().to_string();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (generation, seq) = transaction.query_row(
            "INSERT INTO tasks (task_id, recorded_state, last_seq) VALUES (?1, ?2, ?3) RETURNING generation, last_seq",
            params![task_id, TaskState::Running, FIRST_SEQ],
            |r| Ok((r.get::<_, i64>("generation")?, r.get::<_, i64>("last_seq")?)),
        )?;
        transaction.execute(
            "INSERT INTO events (event_id, task_id, seq, event_type) VALUES (?1, ?2, ?3, ?4)",
            params![Uuid::new_v4().to_string(), task_id, seq, EventKind::Started],
        )?;
        if let Some(spec_json) = spec_json {
            transaction.execute(
                "INSERT INTO task_specs(task_id,spec_json,spec_hash) VALUES (?1,?2,?3)",
                params![task_id, spec_json, digest(&spec_json)],
            )?;
        }
        if let Some(spec) = spec {
            let prompt = Message::User(spec.task.prompt.clone());
            add_message(&transaction, &task_id, &prompt)?;
        }
        self.locks.hold(&task_id)?;
        transaction.commit()?;
        Ok((task_id, generation))
    }

    pub fn finish(
        &mut self,
        task_id: &str,
        expected_generation: i64,
        result: &Result<TaskReport, TaskError>,
    ) -> Result<(), StoreError> {
        let state = match result {
            Ok(report) => match report.artifact {
                ArtifactState::Verified => TaskState::Succeeded,
                ArtifactState::AwaitingReview => TaskState::NeedsReview,
            },
            Err(TaskError::Cancelled { .. }) => TaskState::Cancelled,
            Err(
                TaskError::Timeout
                | TaskError::Harness(_)
                | TaskError::OutOfQuota
                | TaskError::KeyRejected
                | TaskError::State,
            ) => TaskState::OutcomeUnknown,
            Err(_) => TaskState::Failed,
        };
        let artifact_created = match result {
            Ok(report) => Some(report.artifact_created),
            Err(TaskError::IncompleteArtifact | TaskError::Verification(_)) => Some(true),
            Err(TaskError::Cancelled { artifact_created }) => Some(*artifact_created),
            Err(
                TaskError::InvalidTask
                | TaskError::InvalidInput
                | TaskError::Input(_)
                | TaskError::MissingArtifact,
            ) => Some(false),
            Err(_) => None,
        };
        self.close_task(task_id, expected_generation, state, artifact_created)
    }

    pub(crate) fn close_task(
        &mut self,
        task_id: &str,
        expected_generation: i64,
        state: TaskState,
        artifact_created: Option<bool>,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let unresolved: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM tool_intents WHERE task_id=?1 AND status=?2)",
            params![task_id, IntentStatus::Dispatched],
            |r| r.get(0),
        )?;
        let state = if unresolved {
            TaskState::OutcomeUnknown
        } else {
            state
        };
        let closed = transaction.execute(
            "UPDATE tasks SET recorded_state = ?1,
             artifact_created = ?4 OR EXISTS(SELECT 1 FROM file_changes WHERE task_id = ?2)
             WHERE task_id = ?2 AND recorded_state = ?5 AND generation = ?3",
            params![
                state,
                task_id,
                expected_generation,
                artifact_created,
                TaskState::Running
            ],
        )?;
        if closed != EXPECTED_ROWS_CHANGED {
            return Err(Self::missing_cause(&transaction, task_id)?);
        }
        record_event(&transaction, task_id, state, None)?;
        close_intents(&transaction, task_id)?;
        settle_instructions(&transaction, task_id, EventKind::InstructionMissed)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn status(&self, task_id: &str) -> Result<TaskRecord, StoreError> {
        let record = self.record(task_id)?;
        if record.recorded_state != TaskState::Running.as_str() || self.locks.is_held(task_id)? {
            return Ok(record);
        }
        let mut record = self.record(task_id)?;
        if record.recorded_state == TaskState::Running.as_str() {
            record.state = INTERRUPTED.into();
        }
        Ok(record)
    }

    pub(crate) fn record(&self, task_id: &str) -> Result<TaskRecord, StoreError> {
        self.connection
            .query_row(
                "SELECT task_id, schema_version, generation, recorded_state, last_seq, updated_at, artifact_created
             FROM tasks WHERE task_id = ?1",
                [task_id],
                |r| {
                    Ok(TaskRecord {
                        task_id: r.get("task_id")?,
                        schema_version: r.get("schema_version")?,
                        generation: r.get("generation")?,
                        state: r.get("recorded_state")?,
                        recorded_state: r.get("recorded_state")?,
                        last_seq: r.get("last_seq")?,
                        updated_at: r.get("updated_at")?,
                        artifact_created: r.get("artifact_created")?,
                    })
                },
            )
            .optional()?
            .ok_or(StoreError::NotFound)
    }
}
