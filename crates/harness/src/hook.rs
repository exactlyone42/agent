use crate::prelude::*;
use crate::{ModelFailure, Usage};
use std::time::Duration;

pub struct Dispatch<'a> {
    pub turn: usize,
    pub call: &'a ToolCall,
}

#[derive(Debug, PartialEq)]
pub enum DispatchAction {
    Proceed,
    Skip(String),
    Stop(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToolResult {
    Succeeded,
    Failed,
}

pub struct Outcome<'a> {
    pub turn: usize,
    pub call: &'a ToolCall,
    pub result: ToolResult,
    pub content: &'a str,
    pub source_hash: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelCall {
    pub turn: usize,
    pub attempt: usize,
    pub duration: Duration,
    pub result: Result<Usage, ModelFailure>,
}

#[derive(Debug, PartialEq)]
pub enum OutcomeAction {
    Proceed,
    Stop(String),
}

pub trait Hook: Send + Sync {
    fn on_dispatch(&self, _: Dispatch<'_>) -> impl Future<Output = DispatchAction> + Send {
        async { DispatchAction::Proceed }
    }

    fn on_outcome(&self, _: Outcome<'_>) -> impl Future<Output = OutcomeAction> + Send {
        async { OutcomeAction::Proceed }
    }

    fn on_model_call(&self, _: ModelCall) -> impl Future<Output = OutcomeAction> + Send {
        async { OutcomeAction::Proceed }
    }

    fn on_message(&self, _: &Message) -> impl Future<Output = OutcomeAction> + Send {
        async { OutcomeAction::Proceed }
    }

    fn instructions(&self) -> impl Future<Output = Result<Vec<String>, String>> + Send {
        async { Ok(Vec::new()) }
    }
}

impl Hook for () {}
