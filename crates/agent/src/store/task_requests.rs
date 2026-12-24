use crate::prelude::*;
use crate::store::task_state::INTERRUPTED;
use crate::store::task_store::TaskRecord;

const CANCEL_REQUEST: &str = "cancel";

impl TaskStore {
    pub fn request_cancel(&mut self, task_id: &str) -> Result<(), StoreError> {
        self.record(task_id)?;
        self.connection.execute(
            "INSERT INTO task_requests(task_id,kind) SELECT task_id,?2 FROM tasks WHERE task_id=?1 AND recorded_state=?3",
            params![task_id, CANCEL_REQUEST, TaskState::Running],
        )?;
        Ok(())
    }

    pub fn cancel_requested(&self, task_id: &str) -> Result<bool, StoreError> {
        Ok(self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_requests WHERE task_id=?1 AND kind=?2 AND handled_at IS NULL)",
            params![task_id, CANCEL_REQUEST],
            |r| r.get(0),
        )?)
    }

    pub fn cancel_interrupted(&mut self, task_id: &str) -> Result<TaskRecord, StoreError> {
        let record = self.status(task_id)?;
        if record.state != INTERRUPTED {
            return Ok(record);
        }
        let closed = self
            .lock_task(task_id)
            .and_then(|()| self.close_task(task_id, record.generation, TaskState::Cancelled, None));
        match closed {
            Ok(()) | Err(StoreError::Busy | StoreError::Conflict) => self.status(task_id),
            Err(error) => Err(error),
        }
    }
}
