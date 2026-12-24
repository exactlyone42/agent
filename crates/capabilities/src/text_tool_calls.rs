use crate::prelude::*;

const MAX_REMINDERS: usize = 2;
const SEND_AGAIN: &str = "Your last reply was a tool call written as text, so nothing ran. Send the call again through the tool calling interface, or answer without any tool call markup.";
const CALL_MARKERS: [&str; 7] = [
    "<tool_call>",
    "<tool_calls>",
    "<function_calls>",
    "<function=",
    "<invoke name=",
    "<|tool_call",
    "[TOOL_CALLS]",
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
        if !calls.is_empty() || !CALL_MARKERS.iter().any(|marker| text.contains(marker)) {
            return Vec::new();
        }
        if self.reminders == MAX_REMINDERS {
            return vec![Intent::Stop];
        }
        self.reminders += 1;
        vec![Intent::Note(SEND_AGAIN.to_owned()), Intent::AskModel]
    }
}
