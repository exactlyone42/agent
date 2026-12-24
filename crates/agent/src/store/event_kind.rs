use crate::prelude::*;

pub const EVENT_TYPES: [&str; 20] = [
    EventKind::Started.as_str(),
    "approval_requested",
    EventKind::ApprovalGranted.as_str(),
    EventKind::ApprovalDenied.as_str(),
    EventKind::ApprovalExpired.as_str(),
    EventKind::ApprovalRevoked.as_str(),
    EventKind::ToolDispatched.as_str(),
    EventKind::ToolSucceeded.as_str(),
    EventKind::ToolFailed.as_str(),
    EventKind::ToolRejected.as_str(),
    EventKind::ToolOutcomeUnknown.as_str(),
    TaskState::Succeeded.as_str(),
    TaskState::NeedsReview.as_str(),
    TaskState::Failed.as_str(),
    TaskState::Cancelled.as_str(),
    TaskState::OutcomeUnknown.as_str(),
    EventKind::Resumed.as_str(),
    EventKind::InstructionAdded.as_str(),
    EventKind::InstructionMissed.as_str(),
    EventKind::ModelCalled.as_str(),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EventKind {
    Started,
    ApprovalGranted,
    ApprovalDenied,
    ApprovalExpired,
    ApprovalRevoked,
    ToolDispatched,
    ToolSucceeded,
    ToolFailed,
    ToolRejected,
    ToolOutcomeUnknown,
    Resumed,
    InstructionAdded,
    InstructionMissed,
    ModelCalled,
}

impl EventKind {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::ApprovalGranted => "approval_granted",
            Self::ApprovalDenied => "approval_denied",
            Self::ApprovalExpired => "approval_expired",
            Self::ApprovalRevoked => "approval_revoked",
            Self::ToolDispatched => "tool_dispatched",
            Self::ToolSucceeded => "tool_succeeded",
            Self::ToolFailed => "tool_failed",
            Self::ToolRejected => "tool_rejected",
            Self::ToolOutcomeUnknown => "tool_outcome_unknown",
            Self::Resumed => "resumed",
            Self::InstructionAdded => "instruction_added",
            Self::InstructionMissed => "instruction_missed",
            Self::ModelCalled => "model_called",
        }
    }
}

impl ToSql for EventKind {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.as_str().to_sql()
    }
}
