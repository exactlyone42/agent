use crate::completion::completion;
use crate::tool_call_message::tool_call_message;
use serde_json::{Value, json};

pub fn output_call(content: &str) -> Value {
    let call = tool_call_message("write", "write_output", &json!({"content": content}));
    completion(call, "tool_calls")
}
