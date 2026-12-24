use crate::prelude::*;
use crate::store::approval_limits::EXPECTED_ROWS_CHANGED;
use crate::store::task_state::INTERRUPTED;
use crate::store::task_store::TaskRecord;

const CANCEL_REQUEST: &str = "cancel";

impl TaskStore {
    pub fn request_cancel(&mut self, task_id: &str) -> Result<(), StoreError> {
        self.add_request(task_id, CANCEL_REQUEST, None)?;
        Ok(())
    }

    pub fn cancel_requested(&self, task_id: &str) -> Result<bool, StoreError> {
        self.has_request(task_id, CANCEL_REQUEST)
    }

    pub(crate) fn has_request(&self, task_id: &str, kind: &str) -> Result<bool, StoreError> {
        Ok(self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_requests WHERE task_id=?1 AND kind=?2 AND handled_at IS NULL)",
            [task_id, kind],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn add_request(
        &self,
        task_id: &str,
        kind: &str,
        body: Option<&str>,
    ) -> Result<bool, StoreError> {
        self.record(task_id)?;
        let added = self.connection.execute(
            "INSERT INTO task_requests(task_id,kind,body) SELECT task_id,?2,?3 FROM tasks WHERE task_id=?1 AND recorded_state=?4",
            params![task_id, kind, body, TaskState::Running],
        )?;
        Ok(added == EXPECTED_ROWS_CHANGED)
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
