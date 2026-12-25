use crate::prelude::*;

const MAX_REMINDERS: usize = 2;
const SEND_AGAIN: &str = "Your last reply was a tool call written as text, so nothing ran. Send the call again through the tool calling interface, or answer without any tool call markup.";
const CALL_MARKERS: [&str; 2] = ["<|tool_call", "[TOOL_CALLS]"];
const CALL_TAGS: [&str; 8] = [
    "call_tools>",
    "tool_call>",
    "tool_calls>",
    "function_calls>",
    "function=",
    "invoke name=",
    "invoke>",
    "parameter name=",
];

#[derive(Default)]
pub struct TextToolCalls {
    reminders: usize,
}

impl Capability for TextToolCalls {
    fn id(&self) -> &str {
        "text_tool_calls"
    }

    fn on_event(&mut self, event: &Event, _: &CapabilityContext) -> Vec<Intent> {
        let Event::ModelReplied(Message::Assistant { text, calls }) = event else {
            return Vec::new();
        };
        if !calls.is_empty() {
            self.reminders = 0;
            return Vec::new();
        }
        if !has_written_call(text) {
            return Vec::new();
        }
        if self.reminders == MAX_REMINDERS {
            return vec![Intent::Stop];
        }
        self.reminders += 1;
        vec![Intent::Note(SEND_AGAIN.to_owned()), Intent::AskModel]
    }
}

fn has_written_call(text: &str) -> bool {
    CALL_MARKERS.iter().any(|marker| text.contains(marker))
        || text.split('<').skip(1).any(is_call_tag)
}

fn is_call_tag(tag: &str) -> bool {
    let tag = tag.trim_start_matches('/');
    let without_prefix = tag.split_once(':').map_or(tag, |(_, name)| name);
    CALL_TAGS
        .iter()
        .any(|call| tag.starts_with(call) || without_prefix.starts_with(call))
}
