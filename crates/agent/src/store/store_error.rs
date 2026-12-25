use crate::prelude::*;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("could not save or read the task record")]
    Database(#[from] rusqlite::Error),
    #[error("the task database version or settings are incompatible")]
    Incompatible,
    #[error("the backup before the upgrade could not be made or checked")]
    Backup(#[from] BackupError),
    #[error("the task was not found")]
    NotFound,
    #[error("the task record changed; a stale state cannot be saved or rerun")]
    Conflict,
    #[error("another process is already running the task")]
    Busy,
    #[error("the task lock file could not be created or checked")]
    Lock(#[source] io::Error),
    #[error("the limit of tasks running at the same time is reached")]
    TooManyTasks,
    #[error("the task has already ended")]
    Finished,
    #[error("a write was started but its result is unknown")]
    OutcomeUnknown,
    #[error("the task has no readable conversation to continue from")]
    NotResumable,
    #[error("the event cursor must not be negative")]
    InvalidCursor,
    #[error("the task specification is outside the limits")]
    InvalidSpec,
    #[error("the tool name or arguments are outside the limits")]
    InvalidToolCall,
}
