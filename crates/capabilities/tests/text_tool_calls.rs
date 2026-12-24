use agent_harness::{Capability, CapabilityContext, Event, Intent, Message};
use agent_harness_capabilities::TextToolCalls;
use serde_json::json;

fn proposals(capability: &mut TextToolCalls, reply: Message) -> Vec<Intent> {
    let context = CapabilityContext {
        turn: 1,
        pending_tools: 0,
    };
    capability.on_event(&Event::ModelReplied(reply), &context)
}

fn asks_again(intents: &[Intent]) -> bool {
    matches!(intents, [Intent::Note(text), Intent::AskModel] if text.contains("tool calling interface"))
}

#[test]
fn a_call_written_as_text_must_be_sent_again() {
    for text in [
        "<tool_call>{\"name\":\"read_input\"}</tool_call>",
        "<tool_calls>[]</tool_calls>",
        "I will read it. <function_calls></function_calls>",
        "<function=read_input>{}</function>",
        "<invoke name=\"read_input\">",
        "<|tool_call_begin|>read_input",
        "[TOOL_CALLS] [{\"name\":\"read_input\"}]",
    ] {
        let mut capability = TextToolCalls::default();
        let intents = proposals(&mut capability, Message::text(text));
        assert!(asks_again(&intents), "{text}");
    }
}

#[test]
fn plain_text_and_real_calls_are_left_alone() {
    let mut capability = TextToolCalls::default();
    let mut real_call = Message::call("c1", "read_input", json!({}));
    if let Message::Assistant { text, .. } = &mut real_call {
        "<tool_call>".clone_into(text);
    }
    for reply in [
        Message::text("The tool call is finished."),
        Message::text(""),
        real_call,
    ] {
        assert!(proposals(&mut capability, reply).is_empty());
    }
    assert_eq!(capability.id(), "text_tool_calls");
}

#[test]
fn the_third_call_written_as_text_stops_the_run() {
    let mut capability = TextToolCalls::default();
    let written = || Message::text("<tool_call>");
    assert!(asks_again(&proposals(&mut capability, written())));
    assert!(proposals(&mut capability, Message::text("done")).is_empty());
    assert!(asks_again(&proposals(&mut capability, written())));
    let last = proposals(&mut capability, written());
    assert!(matches!(last.as_slice(), [Intent::Stop]));
}
