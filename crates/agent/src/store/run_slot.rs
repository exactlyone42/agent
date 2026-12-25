use crate::prelude::*;
use crate::store::task_lock::TaskLocks;

const MAX_RUNNING_TASKS: usize = 4;

impl TaskLocks {
    pub(crate) fn take_run_slot(&mut self) -> Result<(), StoreError> {
        (0..MAX_RUNNING_TASKS)
            .map(|slot| self.hold(&format!("running-{slot}")))
            .find(|taken| !matches!(taken, Err(StoreError::Busy)))
            .unwrap_or(Err(StoreError::TooManyTasks))
    }
}
