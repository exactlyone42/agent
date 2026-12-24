use crate::interrupted_task::InterruptedTask;
use crate::prelude::*;
use crate::store::{append::record_event, approvals::TaskSpec, close_intents::close_intents};
use std::{thread::sleep, time::Instant};

const LOCK_WAIT: Duration = Duration::from_millis(500);
const LOCK_RETRY: Duration = Duration::from_millis(20);

impl TaskStore {
    pub fn take_over(&mut self, task_id: &str) -> Result<InterruptedTask, StoreError> {
        self.wait_for_lock(task_id)?;
        let record = self.record(task_id)?;
        if record.recorded_state == TaskState::OutcomeUnknown.as_str() {
            return Err(StoreError::OutcomeUnknown);
        }
        if record.recorded_state != TaskState::Running.as_str() {
            return Err(StoreError::Finished);
        }
        if self.write_is_unconfirmed(task_id)? {
            self.close_task(task_id, record.generation, TaskState::OutcomeUnknown, None)?;
            return Err(StoreError::OutcomeUnknown);
        }
        let messages = self.messages(task_id)?;
        if messages.is_empty() {
            return Err(StoreError::NotResumable);
        }
        Ok(InterruptedTask {
            spec: self.spec(task_id)?,
            generation: record.generation,
            messages,
            reads: self.file_reads(task_id)?,
            written: self.written_file(task_id)?,
        })
    }

    pub fn begin_again(&mut self, task_id: &str, generation: i64) -> Result<i64, StoreError> {
        self.locks.take_run_slot()?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        close_intents(&transaction, task_id)?;
        let next = transaction
            .query_row(
                "UPDATE tasks SET generation=generation+1
                 WHERE task_id=?1 AND generation=?2 AND recorded_state=?3 RETURNING generation",
                params![task_id, generation, TaskState::Running],
                |r| r.get("generation"),
            )
            .optional()?
            .ok_or(StoreError::Conflict)?;
        record_event(&transaction, task_id, EventKind::Resumed, None)?;
        transaction.commit()?;
        Ok(next)
    }

    fn wait_for_lock(&mut self, task_id: &str) -> Result<(), StoreError> {
        let deadline = Instant::now() + LOCK_WAIT;
        let mut locked = self.lock_task(task_id);
        while matches!(locked, Err(StoreError::Busy))
            && deadline.checked_duration_since(Instant::now()).is_some()
        {
            sleep(LOCK_RETRY);
            locked = self.lock_task(task_id);
        }
        locked
    }

    fn write_is_unconfirmed(&self, task_id: &str) -> Result<bool, StoreError> {
        Ok(self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM tool_intents
             WHERE task_id=?1 AND status=?2 AND tool_name IN (?3, ?4))",
            params![
                task_id,
                IntentStatus::Dispatched,
                WRITE_OUTPUT_TOOL,
                EDIT_FILE_TOOL
            ],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn spec(&self, task_id: &str) -> Result<TaskSpec, StoreError> {
        let (json, hash): (String, String) = self.connection.query_row(
            "SELECT spec_json, spec_hash FROM task_specs WHERE task_id=?1",
            [task_id],
            |r| Ok((r.get("spec_json")?, r.get("spec_hash")?)),
        )?;
        TaskSpec::from_saved(&json, &hash)
    }
}
