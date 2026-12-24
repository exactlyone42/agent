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
    #[error("the event cursor must not be negative")]
    InvalidCursor,
    #[error("the task specification is outside the limits")]
    InvalidSpec,
    #[error("the tool name or arguments are outside the limits")]
    InvalidToolCall,
}
