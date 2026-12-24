use crate::prelude::*;
use crate::store::append::append;
use rusqlite::Row;

const REPLIED: &str = "replied";

#[derive(Debug, PartialEq, Serialize)]
pub struct ModelCallRecord {
    pub outcome: String,
    pub attempt: i64,
    pub duration_ms: i64,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
}

impl ModelCallRecord {
    pub(crate) fn from_row(row: &Row<'_>) -> rusqlite::Result<Option<Self>> {
        let Some(outcome) = row.get("outcome")? else {
            return Ok(None);
        };
        Ok(Some(Self {
            outcome,
            attempt: row.get("attempt")?,
            duration_ms: row.get("duration_ms")?,
            input_tokens: row.get("input_tokens")?,
            output_tokens: row.get("output_tokens")?,
        }))
    }
}

impl TaskStore {
    pub fn save_model_call(&mut self, task_id: &str, call: ModelCall) -> Result<(), StoreError> {
        let call_id = Uuid::new_v4().to_string();
        let outcome = call.result.map_or_else(failure_name, |_| REPLIED);
        let usage = call.result.unwrap_or_default();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO model_calls(call_id,task_id,generation,step_id,attempt,outcome,duration_ms,input_tokens,output_tokens)
             SELECT ?1,task_id,generation,?3,?4,?5,?6,?7,?8 FROM tasks WHERE task_id=?2",
            params![
                call_id,
                task_id,
                call.turn as i64,
                call.attempt as i64,
                outcome,
                call.duration.as_millis() as i64,
                usage.input_tokens,
                usage.output_tokens
            ],
        )?;
        append(&transaction, task_id, EventKind::ModelCalled, &call_id)?;
        transaction.commit()?;
        Ok(())
    }
}

fn failure_name(failure: ModelFailure) -> &'static str {
    match failure {
        ModelFailure::Unreachable => "unreachable",
        ModelFailure::Unavailable => "unavailable",
        ModelFailure::OutOfQuota => "out_of_quota",
        ModelFailure::KeyRejected => "key_rejected",
        ModelFailure::Refused => "refused",
        ModelFailure::BadReply => "bad_reply",
        ModelFailure::TimedOut => "timed_out",
        ModelFailure::Cancelled => "cancelled",
    }
}
