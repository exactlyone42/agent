use crate::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Message {
    User(String),
    Assistant {
        text: String,
        calls: Vec<ToolCall>,
    },
    Tool {
        call_id: String,
        content: String,
        is_error: bool,
    },
}

impl Message {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Assistant {
            text: text.into(),
            calls: Vec::new(),
        }
    }

    pub fn call(id: &str, name: &str, args: Value) -> Self {
        let call = ToolCall {
            id: id.into(),
            name: name.into(),
            args,
        };
        Self::Assistant {
            text: String::new(),
            calls: vec![call],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    messages: Vec<Message>,
}

impl Work {
    pub fn new(prompt: &str) -> Self {
        Self {
            messages: vec![Message::User(prompt.to_owned())],
        }
    }

    pub fn push(&mut self, message: Message) {
        self.messages.push(message);
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }
}
