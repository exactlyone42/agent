use crate::prelude::*;
use crate::runtime::pending_tools::PendingTools;
use agent_harness::{CapabilityContext, Work};
use std::collections::VecDeque;

const NOT_RUN: &str = "the tool was not run because the run stopped";
pub const RESULT_UNKNOWN: &str =
    "the tool was started, but the run stopped before its result arrived";
pub const TOOLS_OFF: &str = "the tool was not run because the time for this task is almost over";

pub struct RunState {
    pub work: Work,
    pub pending: PendingTools,
    pub queue: VecDeque<Event>,
    pub turn: usize,
    answer: Option<String>,
    stop: bool,
    open_calls: Vec<String>,
    started: Option<String>,
    ask_pending: bool,
    notes: Vec<String>,
    saved: usize,
    answered: usize,
}

impl RunState {
    pub fn from_history(messages: Vec<Message>) -> Self {
        let mut state = Self {
            work: Work::default(),
            pending: PendingTools::default(),
            queue: VecDeque::new(),
            turn: 0,
            answer: None,
            stop: false,
            open_calls: Vec::new(),
            started: None,
            ask_pending: false,
            notes: Vec::new(),
            saved: messages.len(),
            answered: 0,
        };
        for message in messages {
            state.restore(message);
        }
        state
    }

    fn restore(&mut self, message: Message) {
        match message {
            Message::User(text) => self.restore_user(text),
            Message::Tool {
                call_id,
                content,
                is_error,
            } => {
                self.answered += 1;
                self.record_report(&call_id, content, is_error);
            }
            reply => {
                self.answered = 0;
                self.queue.clear();
                self.record_reply(reply);
            }
        }
    }

    fn restore_user(&mut self, text: String) {
        let event = match self.queue.back() {
            None => Some(Event::TaskReceived(text.clone())),
            Some(Event::ModelReplied(_)) => Some(Event::InstructionsReceived),
            Some(_) => None,
        };
        self.queue.extend(event);
        self.work.push(Message::User(text));
    }

    pub fn take_answered(&mut self) -> usize {
        std::mem::take(&mut self.answered)
    }

    pub fn unsaved(&self) -> &[Message] {
        &self.work.messages()[self.saved..]
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.work.messages().len();
    }

    pub fn stopped(&self) -> bool {
        self.stop
    }

    pub fn add_instructions(&mut self, instructions: Vec<String>) {
        for text in instructions {
            self.work.push(Message::User(text));
        }
        self.mark_saved();
    }

    pub fn context(&self) -> CapabilityContext {
        CapabilityContext {
            turn: self.turn,
            pending_tools: self.pending.len(),
        }
    }

    pub fn accepts(&mut self, event: &Event) -> bool {
        match event {
            Event::ToolReported { call_id, .. } => self.pending.report(call_id),
            _ => true,
        }
    }

    pub fn adopt(&mut self, arbitration: &Arbitration) {
        self.stop |= arbitration.stop;
        self.ask_pending |= arbitration.ask;
        self.notes.extend(arbitration.notes.iter().cloned());
        if self.answer.is_none() {
            self.answer.clone_from(&arbitration.answer);
        }
    }

    pub fn expect_calls(&mut self, calls: &[ToolCall]) -> Vec<bool> {
        calls
            .iter()
            .map(|call| self.pending.expect(&call.id))
            .collect()
    }

    pub fn refuse_duplicate(&mut self, call: &ToolCall) {
        let content = format!("the call id {} is already in use", call.id);
        self.answer_call(&call.id, content, true);
    }

    pub fn start_call(&mut self, call_id: &str) {
        self.started = Some(call_id.to_owned());
    }

    pub fn record_report(&mut self, call_id: &str, content: String, is_error: bool) {
        self.started = None;
        self.answer_call(call_id, content.clone(), is_error);
        self.queue.push_back(Event::ToolReported {
            call_id: call_id.to_owned(),
            content,
            is_error,
        });
    }

    pub fn ready_to_ask(&self) -> bool {
        self.ask_pending && self.pending.is_empty() && !self.stop
    }

    pub fn start_model_call(&mut self) {
        self.ask_pending = false;
        self.answer = None;
        for note in std::mem::take(&mut self.notes) {
            self.work.push(Message::User(note));
        }
    }

    pub fn record_last_reply(&mut self, reply: Message) {
        let (Message::User(text)
        | Message::Assistant { text, .. }
        | Message::Tool { content: text, .. }) = reply;
        self.work.push(Message::text(text.clone()));
        self.answer = Some(text);
    }

    pub fn record_reply(&mut self, reply: Message) {
        self.turn += 1;
        if let Message::Assistant { calls, .. } = &reply {
            self.open_calls
                .extend(calls.iter().map(|call| call.id.clone()));
        }
        self.work.push(reply.clone());
        self.queue.push_back(Event::ModelReplied(reply));
    }

    pub fn finish(mut self, ended: Result<(), RunError>) -> RunOutput {
        self.close_open_calls();
        RunOutput {
            messages: self.work.messages().to_vec(),
            result: ended.and_then(|()| self.conclude()),
        }
    }

    fn conclude(self) -> Result<String, RunError> {
        if self.stop {
            return Err(RunError::TurnLimit);
        }
        self.answer.ok_or(RunError::Stalled)
    }

    fn close_open_calls(&mut self) {
        for call_id in std::mem::take(&mut self.open_calls) {
            let content = self.unfinished_note(&call_id);
            self.answer_call(&call_id, content.to_owned(), true);
        }
    }

    fn unfinished_note(&mut self, call_id: &str) -> &'static str {
        if self.started.take_if(|id| id == call_id).is_some() {
            return RESULT_UNKNOWN;
        }
        NOT_RUN
    }

    fn answer_call(&mut self, call_id: &str, content: String, is_error: bool) {
        if let Some(position) = self.open_calls.iter().position(|id| id == call_id) {
            self.open_calls.remove(position);
        }
        self.work.push(Message::Tool {
            call_id: call_id.to_owned(),
            content,
            is_error,
        });
    }
}
