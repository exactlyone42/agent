use crate::prelude::*;

pub fn en_store_text(error: &StoreError) -> &'static str {
    match error {
        StoreError::Database(_) => "Could not save or read the task record",
        StoreError::Incompatible => "The task database version or settings are incompatible",
        StoreError::Backup(_) => {
            "The backup before the database upgrade could not be made or checked; nothing was upgraded and the old records are unchanged. Check the free disk space, then try again"
        }
        StoreError::NotFound => "The task was not found",
        StoreError::Conflict => {
            "The task record has changed; do not save a result from a stale state or run it again"
        }
        StoreError::Busy => {
            "Another process is running this task; wait for it to end, or stop it first"
        }
        StoreError::Lock(_) => {
            "The task lock file could not be created or checked, so it is unknown whether another process is running the task. Check that locks in the state folder is a folder you can read and write"
        }
        StoreError::TooManyTasks => {
            "The limit of 4 tasks running at the same time is reached, so nothing was started; try again after one of them ends"
        }
        StoreError::Finished => "The task has ended, so it can no longer be continued or changed",
        StoreError::OutcomeUnknown => {
            "The task was writing when it stopped, so it is unknown whether the write was completed. It is not repeated automatically; check the records and the artifact"
        }
        StoreError::NotResumable => {
            "The task has no saved conversation that this version can read, so it cannot be continued; start a new task"
        }
        StoreError::InvalidCursor => "The event position must not be negative",
        StoreError::InvalidSpec => {
            "The task specification is outside the limits, so it cannot continue"
        }
        StoreError::InvalidToolCall => "The tool name or arguments are outside the limits",
    }
}
