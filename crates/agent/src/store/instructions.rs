use crate::prelude::*;
use crate::store::{append::record_event, conversation::add_message};

const INSTRUCT_REQUEST: &str = "instruct";

impl TaskStore {
    pub fn queue_instruction(&mut self, task_id: &str, text: &str) -> Result<(), StoreError> {
        if !self.add_request(task_id, INSTRUCT_REQUEST, Some(text))? {
            return Err(StoreError::Finished);
        }
        Ok(())
    }

    pub fn take_instructions(&mut self, task_id: &str) -> Result<Vec<String>, StoreError> {
        if !self.has_request(task_id, INSTRUCT_REQUEST)? {
            return Ok(Vec::new());
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let instructions = settle_instructions(&transaction, task_id, EventKind::InstructionAdded)?;
        for text in &instructions {
            add_message(&transaction, task_id, &Message::User(text.clone()))?;
        }
        transaction.commit()?;
        Ok(instructions)
    }
}

pub(crate) fn settle_instructions(
    transaction: &Transaction<'_>,
    task_id: &str,
    kind: EventKind,
) -> Result<Vec<String>, StoreError> {
    let waiting = {
        let mut query = transaction.prepare(
            "SELECT request_id, body FROM task_requests
             WHERE task_id=?1 AND kind=?2 AND handled_at IS NULL ORDER BY request_id",
        )?;
        query
            .query_map(params![task_id, INSTRUCT_REQUEST], |r| {
                Ok((r.get("request_id")?, r.get("body")?))
            })?
            .collect::<Result<Vec<(i64, String)>, _>>()?
    };
    for (request_id, _) in &waiting {
        transaction.execute(
            &format!("UPDATE task_requests SET handled_at={TIMESTAMP_NOW} WHERE request_id=?1"),
            [request_id],
        )?;
        record_event(transaction, task_id, kind, Some(&request_id.to_string()))?;
    }
    Ok(waiting.into_iter().map(|(_, text)| text).collect())
}
