use crate::prelude::*;
use crate::store::{
    append::append,
    approval_limits::{
        APPROVAL_TTL_SECONDS, CALL_ID_LIMIT, EXPECTED_ROWS_CHANGED, MAX_ARGS_BYTES,
        TOOL_CALL_LIMIT, TOOL_VERSION,
    },
    conversation::add_message,
    file_reads::record_read,
    sqlite_settings::{DECIDED_BY_TASK_POLICY, USES_SPENT},
};
use crate::task::{FileTask, ReadArgs, WriteArgs};
use agent_harness::{Outcome, ToolResult};
use serde_json::{Map, Value};

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskSpec {
    #[serde(default)]
    pub task_file: PathBuf,
    pub workspace: PathBuf,
    pub endpoint: String,
    pub model: String,
    #[serde(default)]
    pub model_parameters: Map<String, Value>,
    pub task: FileTask,
}

impl TaskSpec {
    pub(crate) fn from_saved(json: &str, hash: &str) -> Result<Self, StoreError> {
        if digest(json) != hash {
            return Err(StoreError::InvalidSpec);
        }
        serde_json::from_str(json).map_err(|_| StoreError::InvalidSpec)
    }
}

pub struct PreparedIntent {
    pub intent_id: String,
    pub approval_id: String,
    pub task_id: String,
    pub call_id: String,
    pub args_hash: String,
    pub spec_revision: i64,
}

#[derive(Debug, PartialEq)]
pub enum Claim {
    Granted,
    Denied,
}

impl TaskStore {
    pub fn prepare_intent(
        &mut self,
        task_id: &str,
        step_id: i64,
        call_id: &str,
        tool_name: &str,
        args: &str,
    ) -> Result<PreparedIntent, StoreError> {
        if step_id < 0 {
            return Err(StoreError::InvalidSpec);
        }
        if call_id.is_empty() || call_id.len() > CALL_ID_LIMIT || args.len() > MAX_ARGS_BYTES {
            return Err(StoreError::InvalidToolCall);
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (spec_json, spec_hash, spec_revision, policy_revision, generation): (String,String,i64,i64,i64) = transaction.query_row(
            "SELECT s.spec_json,s.spec_hash,s.spec_revision,s.policy_revision,t.generation FROM task_specs s JOIN tasks t USING(task_id)
             WHERE s.task_id=?1 AND t.recorded_state=?2", params![task_id, TaskState::Running],
             |r| Ok((r.get("spec_json")?,r.get("spec_hash")?,r.get("spec_revision")?,r.get("policy_revision")?,r.get("generation")?)))
            .optional()?.ok_or(StoreError::Conflict)?;
        let spec = TaskSpec::from_saved(&spec_json, &spec_hash)?;
        let (canonical, path, allowed) = match tool_name {
            READ_INPUT_TOOL => {
                let parsed: ReadArgs =
                    serde_json::from_str(args).map_err(|_| StoreError::InvalidToolCall)?;
                (
                    serde_json::to_string(&parsed),
                    spec.task.input.clone(),
                    spec.task.allows(READ_INPUT_TOOL),
                )
            }
            WRITE_OUTPUT_TOOL => {
                let parsed: WriteArgs = serde_json::from_str(args)
                    .ok()
                    .filter(|parsed: &WriteArgs| parsed.content.len() as u64 <= FILE_LIMIT)
                    .ok_or(StoreError::InvalidToolCall)?;
                (
                    serde_json::to_string(&parsed),
                    spec.task.output.clone(),
                    spec.task.allows(WRITE_OUTPUT_TOOL),
                )
            }
            _ => return Err(StoreError::InvalidToolCall),
        };
        let args_json = canonical.map_err(|_| StoreError::InvalidSpec)?;
        let scope = path
            .to_str()
            .filter(|_| path.is_absolute())
            .ok_or(StoreError::InvalidSpec)?;
        let calls: i64 = transaction.query_row(
            "SELECT count(*) FROM tool_intents WHERE task_id=?1",
            [task_id],
            |r| r.get(0),
        )?;
        if calls >= TOOL_CALL_LIMIT {
            return Err(StoreError::InvalidSpec);
        }
        let status = if allowed {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Denied
        };
        let intent_id = Uuid::new_v4().to_string();
        let approval_id = Uuid::new_v4().to_string();
        let args_hash = digest(&args_json);
        let intent_status = if allowed {
            IntentStatus::Prepared
        } else {
            IntentStatus::Denied
        };
        transaction.execute("INSERT INTO tool_intents(intent_id,task_id,generation,call_id,tool_name,tool_version,args_json,args_hash,scope_path,status,step_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![intent_id,task_id,generation,call_id,tool_name,TOOL_VERSION,args_json,args_hash,scope,intent_status,step_id])?;
        transaction.execute(&format!("INSERT INTO approvals(approval_id,intent_id,spec_revision,policy_revision,spec_hash,args_hash,tool_version,status,decision_source,expires_at,uses_remaining,decided_at)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,unixepoch()+?10,?11,{TIMESTAMP_NOW})"),
            params![approval_id,intent_id,spec_revision,policy_revision,spec_hash,args_hash,TOOL_VERSION,status,DECIDED_BY_TASK_POLICY,APPROVAL_TTL_SECONDS,USES_AVAILABLE])?;
        let kind = if allowed {
            EventKind::ApprovalGranted
        } else {
            EventKind::ApprovalDenied
        };
        append(&transaction, task_id, kind, &approval_id)?;
        transaction.commit()?;
        Ok(PreparedIntent {
            intent_id,
            approval_id,
            task_id: task_id.into(),
            call_id: call_id.into(),
            args_hash,
            spec_revision,
        })
    }

    pub fn claim(&mut self, prepared: &PreparedIntent) -> Result<Claim, StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value: Option<(String,i64,bool)> = transaction.query_row(
            "SELECT a.status AS approval_status,a.uses_remaining,a.expires_at>unixepoch() AS unexpired FROM approvals a JOIN tool_intents i USING(intent_id) JOIN tasks t USING(task_id) JOIN task_specs s USING(task_id)
             WHERE a.approval_id=?1 AND i.task_id=?2 AND i.call_id=?3 AND a.args_hash=?4 AND i.args_hash=a.args_hash AND a.spec_revision=?5
             AND a.spec_revision=s.spec_revision AND a.policy_revision=s.policy_revision AND a.spec_hash=s.spec_hash AND a.tool_version=i.tool_version
             AND i.generation=t.generation AND i.intent_id=?6 AND t.recorded_state=?7",
            params![prepared.approval_id,prepared.task_id,prepared.call_id,prepared.args_hash,prepared.spec_revision,prepared.intent_id,TaskState::Running], |r| Ok((r.get("approval_status")?,r.get("uses_remaining")?,r.get("unexpired")?))).optional()?;
        let (status, uses, valid) = value.ok_or(StoreError::Conflict)?;
        let closed = [
            ApprovalStatus::Denied,
            ApprovalStatus::Revoked,
            ApprovalStatus::Expired,
        ]
        .iter()
        .any(|closed| closed.as_str() == status);
        if uses != USES_AVAILABLE || closed {
            return Ok(Claim::Denied);
        }
        if !valid {
            transaction.execute(
                "UPDATE approvals SET status=?2 WHERE approval_id=?1",
                params![prepared.approval_id, ApprovalStatus::Expired],
            )?;
            append(
                &transaction,
                &prepared.task_id,
                EventKind::ApprovalExpired,
                &prepared.approval_id,
            )?;
            transaction.commit()?;
            return Ok(Claim::Denied);
        }
        if status != ApprovalStatus::Approved.as_str() {
            return Err(StoreError::Conflict);
        }
        transaction.execute(
            "UPDATE approvals SET uses_remaining=?2 WHERE approval_id=?1",
            params![prepared.approval_id, USES_SPENT],
        )?;
        let changed = transaction.execute(
            "UPDATE tool_intents SET status=?2 WHERE intent_id=?1 AND status=?3",
            params![
                prepared.intent_id,
                IntentStatus::Dispatched,
                IntentStatus::Prepared
            ],
        )?;
        if changed != EXPECTED_ROWS_CHANGED {
            return Err(StoreError::Conflict);
        }
        append(
            &transaction,
            &prepared.task_id,
            EventKind::ToolDispatched,
            &prepared.approval_id,
        )?;
        transaction.commit()?;
        Ok(Claim::Granted)
    }

    pub fn receipt(&mut self, task_id: &str, outcome: &Outcome<'_>) -> Result<(), StoreError> {
        let (status, kind) = match outcome.result {
            ToolResult::Succeeded => (IntentStatus::Succeeded, EventKind::ToolSucceeded),
            ToolResult::Failed => (IntentStatus::Failed, EventKind::ToolFailed),
        };
        let call_id = &outcome.call.id;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let intent_id: String = transaction.query_row("UPDATE tool_intents SET status=?3 WHERE task_id=?1 AND call_id=?2 AND step_id=?4 AND generation=(SELECT generation FROM tasks WHERE task_id=?1) AND status=?5 RETURNING intent_id",
            params![task_id,call_id,status,outcome.turn as i64,IntentStatus::Dispatched], |r| r.get(0)).optional()?.ok_or(StoreError::Conflict)?;
        append(&transaction, task_id, kind, &intent_id)?;
        if let (ToolResult::Succeeded, Some(content_hash)) = (outcome.result, outcome.source_hash) {
            record_read(&transaction, &intent_id, content_hash)?;
        }
        let message = Message::Tool {
            call_id: call_id.clone(),
            content: outcome.content.to_owned(),
            is_error: outcome.result == ToolResult::Failed,
        };
        add_message(&transaction, task_id, &message)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn denied_tools(&self, task_id: &str) -> Result<Vec<String>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT DISTINCT tool_name FROM tool_intents WHERE task_id=?1 AND status=?2 ORDER BY tool_name",
        )?;
        let names = query.query_map(params![task_id, IntentStatus::Denied], |r| {
            r.get("tool_name")
        })?;
        Ok(names.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn record_rejection(&mut self, task_id: &str, dispatch_id: &str) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        append(&transaction, task_id, EventKind::ToolRejected, dispatch_id)?;
        transaction.commit()?;
        Ok(())
    }
}
