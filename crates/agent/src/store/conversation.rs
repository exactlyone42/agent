use crate::prelude::*;
use crate::store::approval_limits::EXPECTED_ROWS_CHANGED;

impl TaskStore {
    pub fn save_message(&self, task_id: &str, message: &Message) -> Result<(), StoreError> {
        add_message(&self.connection, task_id, message)
    }

    pub fn messages(&self, task_id: &str) -> Result<Vec<Message>, StoreError> {
        let mut query = self
            .connection
            .prepare("SELECT message_json FROM task_messages WHERE task_id=?1 ORDER BY position")?;
        let saved = query
            .query_map([task_id], |r| r.get("message_json"))?
            .collect::<Result<Vec<String>, _>>()?;
        saved
            .iter()
            .map(|json| serde_json::from_str(json).map_err(|_| StoreError::NotResumable))
            .collect()
    }
}

pub(crate) fn add_message(
    connection: &Connection,
    task_id: &str,
    message: &Message,
) -> Result<(), StoreError> {
    let json = serde_json::to_string(message).map_err(|_| StoreError::InvalidSpec)?;
    let added = connection.execute(
        "INSERT INTO task_messages(task_id,position,generation,message_json)
         SELECT task_id,(SELECT count(*)+1 FROM task_messages WHERE task_id=?1),generation,?2
         FROM tasks WHERE task_id=?1 AND recorded_state=?3",
        params![task_id, json, TaskState::Running],
    )?;
    if added != EXPECTED_ROWS_CHANGED {
        return Err(StoreError::Conflict);
    }
    Ok(())
}
