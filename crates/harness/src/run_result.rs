use crate::prelude::*;
use crate::{ModelError, ModelFailure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    Completed,
    LimitReached,
    Cancelled,
    TimedOut,
    ModelFailed,
    Stalled,
    StoppedByRule,
}

#[derive(Debug)]
pub struct RunOutput {
    pub messages: Vec<Message>,
    pub result: Result<String, RunError>,
}

impl RunOutput {
    pub fn stop_reason(&self) -> StopReason {
        match &self.result {
            Ok(_) => StopReason::Completed,
            Err(RunError::Cancelled) => StopReason::Cancelled,
            Err(RunError::TimedOut) => StopReason::TimedOut,
            Err(RunError::TurnLimit) => StopReason::LimitReached,
            Err(RunError::Model(_)) => StopReason::ModelFailed,
            Err(RunError::Stopped(_)) => StopReason::StoppedByRule,
            Err(RunError::Stalled) => StopReason::Stalled,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("the run was asked to stop")]
    Cancelled,
    #[error("the run passed its time limit")]
    TimedOut,
    #[error("the turn limit or the reminder limit was reached")]
    TurnLimit,
    #[error("the model failed: {0}")]
    Model(#[source] ModelError),
    #[error("the run was stopped by a hook: {0}")]
    Stopped(String),
    #[error("no capability proposed a next step and there is no answer")]
    Stalled,
}

impl From<ModelError> for RunError {
    fn from(error: ModelError) -> Self {
        match error.failure {
            ModelFailure::Cancelled => Self::Cancelled,
            ModelFailure::TimedOut => Self::TimedOut,
            _ => Self::Model(error),
        }
    }
}
