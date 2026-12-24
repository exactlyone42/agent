use crate::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub input_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelReply {
    pub message: Message,
    pub usage: Usage,
}

impl From<Message> for ModelReply {
    fn from(message: Message) -> Self {
        Self {
            message,
            usage: Usage::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ModelFailure {
    Unreachable,
    Unavailable,
    OutOfQuota,
    KeyRejected,
    Refused,
    BadReply,
    TimedOut,
    Cancelled,
}

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ModelError {
    pub failure: ModelFailure,
    pub message: String,
    pub retry_after: Option<Duration>,
}

impl ModelError {
    pub fn new(failure: ModelFailure, message: &str) -> Self {
        Self {
            failure,
            message: message.to_owned(),
            retry_after: None,
        }
    }
}

pub trait Model: Send + Sync {
    fn complete(
        &self,
        messages: &[Message],
        tools: &[ToolSpec],
    ) -> impl Future<Output = Result<ModelReply, ModelError>> + Send;
}
