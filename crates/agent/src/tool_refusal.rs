use crate::prelude::*;
use crate::tool_refusal_messages::{
    ARTIFACT_EXISTS, ARTIFACT_STATE, ARTIFACT_TOO_LARGE, FILE_CHANGED, FILE_NOT_READ,
    FILE_NOT_SAVED, FILE_NOT_TEXT, FILE_READ_ONLY, FILE_TOO_LARGE, FILE_UNAVAILABLE,
    FOLDER_UNAVAILABLE, INVALID_ARGUMENTS, OFFSET_OUTSIDE, READ_CANCELLED, READ_NOT_AUTHORIZED,
    SOURCE_STATE, SOURCE_TOO_LARGE, TEXT_NOT_UNIQUE, WRITE_CANCELLED, WRITE_NOT_AUTHORIZED,
};
use std::fmt;

#[derive(Debug)]
pub enum ToolRefusal {
    ReadCancelled,
    SourceState,
    ReadNotAuthorized,
    SourceTooLarge,
    OffsetOutside,
    InvalidArguments,
    WriteCancelled,
    WriteNotAuthorized,
    ArtifactTooLarge,
    ArtifactState,
    ArtifactExists,
    FolderUnavailable,
    FileUnavailable,
    FileTooLarge,
    FileNotText,
    FileNotRead,
    FileChanged,
    TextNotUnique,
    FileReadOnly,
    FileNotSaved(io::Error),
}

impl ToolRefusal {
    fn message(&self) -> &'static str {
        match self {
            Self::ReadCancelled => READ_CANCELLED,
            Self::SourceState => SOURCE_STATE,
            Self::ReadNotAuthorized => READ_NOT_AUTHORIZED,
            Self::SourceTooLarge => SOURCE_TOO_LARGE,
            Self::OffsetOutside => OFFSET_OUTSIDE,
            Self::InvalidArguments => INVALID_ARGUMENTS,
            Self::WriteCancelled => WRITE_CANCELLED,
            Self::WriteNotAuthorized => WRITE_NOT_AUTHORIZED,
            Self::ArtifactTooLarge => ARTIFACT_TOO_LARGE,
            Self::ArtifactState => ARTIFACT_STATE,
            Self::ArtifactExists => ARTIFACT_EXISTS,
            Self::FolderUnavailable => FOLDER_UNAVAILABLE,
            Self::FileUnavailable => FILE_UNAVAILABLE,
            Self::FileTooLarge => FILE_TOO_LARGE,
            Self::FileNotText => FILE_NOT_TEXT,
            Self::FileNotRead => FILE_NOT_READ,
            Self::FileChanged => FILE_CHANGED,
            Self::TextNotUnique => TEXT_NOT_UNIQUE,
            Self::FileReadOnly => FILE_READ_ONLY,
            Self::FileNotSaved(_) => FILE_NOT_SAVED,
        }
    }
}

impl fmt::Display for ToolRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(self.message())?;
        match self {
            Self::FileNotSaved(error) => write!(formatter, ": {error}"),
            _ => Ok(()),
        }
    }
}

impl std::error::Error for ToolRefusal {}

impl From<ToolRefusal> for ToolError {
    fn from(refusal: ToolRefusal) -> Self {
        Self::refused(&refusal.to_string())
    }
}
