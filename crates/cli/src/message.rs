use crate::error_code::ErrorCode;
use crate::prelude::*;
use crate::text::{en_text::en_text, zh_tw_text::zh_tw_text};
use agent_harness_openai::{ModelError, ModelFailure};
use std::path::PathBuf;

#[derive(Debug)]
pub enum Message {
    Help,
    StateDirEmpty,
    NoUserDataDir,
    StateDirNotAbsolute,
    StateDirCreateFailed,
    StateDirMissing,
    StateDirNotPlain,
    StateDirTooOpen,
    DatabaseNotPlain,
    DatabaseHardLink,
    DatabaseUnreadable,
    InvalidTaskId,
    InvalidEventPosition,
    OutputFailed,
    TaskFileOpenFailed,
    TaskFileReadFailed,
    TaskFileTooLarge,
    TaskFileInvalid,
    EndpointRejected,
    SettingsInvalid(PathBuf),
    ApiKeyInvalid,
    ModelClientFailed,
    InterruptHandlerFailed,
    WorkingDirUnavailable,
    TaskRecordPoisoned,
    TaskFilesChanged(PathBuf),
    FolderRejected(PathBuf),
    OutputRejected(PathBuf),
    CpuMismatch(String),
    StateDirNotWritable,
    GatewayCheckFailed(ModelError),
    ChecksFailed,
    Store(StoreError),
    Task(TaskError),
    FinishUnconfirmed(StoreError),
}

impl Message {
    pub fn text(&self, locale: Locale) -> String {
        match locale {
            Locale::ZhTw => zh_tw_text(self),
            Locale::En => en_text(self),
        }
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Help => ErrorCode::InvalidArguments,
            Self::StateDirEmpty => ErrorCode::StateDirEmpty,
            Self::NoUserDataDir => ErrorCode::UserDataDirNotFound,
            Self::StateDirNotAbsolute => ErrorCode::StateDirNotAbsolute,
            Self::StateDirCreateFailed => ErrorCode::StateDirCreateFailed,
            Self::StateDirMissing => ErrorCode::StateDirMissing,
            Self::StateDirNotPlain => ErrorCode::StateDirNotPlain,
            Self::StateDirTooOpen => ErrorCode::StateDirTooOpen,
            Self::DatabaseNotPlain => ErrorCode::DatabaseNotPlain,
            Self::DatabaseHardLink => ErrorCode::DatabaseHardLink,
            Self::DatabaseUnreadable => ErrorCode::DatabaseUnreadable,
            Self::InvalidTaskId => ErrorCode::InvalidTaskId,
            Self::InvalidEventPosition => ErrorCode::InvalidEventPosition,
            Self::OutputFailed => ErrorCode::OutputFailed,
            Self::TaskFileOpenFailed => ErrorCode::TaskFileOpenFailed,
            Self::TaskFileReadFailed => ErrorCode::TaskFileReadFailed,
            Self::TaskFileTooLarge => ErrorCode::TaskFileTooLarge,
            Self::TaskFileInvalid => ErrorCode::TaskFileInvalid,
            Self::EndpointRejected => ErrorCode::EndpointRejected,
            Self::SettingsInvalid(_) => ErrorCode::SettingsInvalid,
            Self::ApiKeyInvalid => ErrorCode::ApiKeyInvalid,
            Self::ModelClientFailed => ErrorCode::ModelClientFailed,
            Self::InterruptHandlerFailed => ErrorCode::InterruptHandlerFailed,
            Self::WorkingDirUnavailable => ErrorCode::WorkingDirUnavailable,
            Self::TaskRecordPoisoned => ErrorCode::TaskRecordPoisoned,
            Self::TaskFilesChanged(_) => ErrorCode::TaskFilesChanged,
            Self::FolderRejected(_) => ErrorCode::FolderRejected,
            Self::OutputRejected(_) => ErrorCode::OutputRejected,
            Self::CpuMismatch(_) => ErrorCode::CpuMismatch,
            Self::StateDirNotWritable => ErrorCode::StateDirNotWritable,
            Self::GatewayCheckFailed(error) if error.failure == ModelFailure::KeyRejected => {
                ErrorCode::ApiKeyRejected
            }
            Self::GatewayCheckFailed(_) => ErrorCode::GatewayCheckFailed,
            Self::ChecksFailed => ErrorCode::ChecksFailed,
            Self::Store(error) => store_code(error),
            Self::Task(error) => task_code(error),
            Self::FinishUnconfirmed(_) => ErrorCode::FinishUnconfirmed,
        }
    }
}

fn store_code(error: &StoreError) -> ErrorCode {
    match error {
        StoreError::Database(_) => ErrorCode::DatabaseFailed,
        StoreError::Incompatible => ErrorCode::DatabaseIncompatible,
        StoreError::Backup(_) => ErrorCode::DatabaseBackupFailed,
        StoreError::NotFound => ErrorCode::TaskNotFound,
        StoreError::Conflict => ErrorCode::TaskConflict,
        StoreError::Busy => ErrorCode::TaskAlreadyRunning,
        StoreError::Lock(_) => ErrorCode::TaskLockFailed,
        StoreError::TooManyTasks => ErrorCode::TooManyTasks,
        StoreError::Finished => ErrorCode::TaskFinished,
        StoreError::OutcomeUnknown => ErrorCode::OutcomeUnknown,
        StoreError::NotResumable => ErrorCode::TaskNotResumable,
        StoreError::InvalidCursor => ErrorCode::NegativeEventPosition,
        StoreError::InvalidSpec => ErrorCode::TaskSpecInvalid,
        StoreError::InvalidToolCall => ErrorCode::ToolCallInvalid,
    }
}

fn task_code(error: &TaskError) -> ErrorCode {
    match error {
        TaskError::Cancelled { .. } => ErrorCode::TaskCancelled,
        TaskError::InvalidTask => ErrorCode::TaskContentInvalid,
        TaskError::InvalidInput => ErrorCode::SourceInvalid,
        TaskError::Input(_) => ErrorCode::SourceOpenFailed,
        TaskError::Harness(_) => ErrorCode::ModelRunFailed,
        TaskError::OutOfQuota => ErrorCode::ModelQuotaExhausted,
        TaskError::KeyRejected => ErrorCode::ApiKeyRejected,
        TaskError::Timeout => ErrorCode::TaskTimedOut,
        TaskError::State => ErrorCode::ToolStateInvalid,
        TaskError::MissingArtifact => ErrorCode::ArtifactMissing,
        TaskError::IncompleteArtifact => ErrorCode::ArtifactIncomplete,
        TaskError::Verification(_) => ErrorCode::VerificationFailed,
    }
}

impl From<StoreError> for Message {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<TaskError> for Message {
    fn from(error: TaskError) -> Self {
        Self::Task(error)
    }
}
