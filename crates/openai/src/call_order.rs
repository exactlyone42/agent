use agent_harness::Message;
use std::collections::VecDeque;

pub(crate) fn results_follow_calls(messages: &[Message]) -> bool {
    let mut open = VecDeque::new();
    let in_order = messages.iter().all(|message| match message {
        Message::Tool { call_id, .. } => open.pop_front() == Some(call_id),
        Message::Assistant { calls, .. } if open.is_empty() => {
            open.extend(calls.iter().map(|call| &call.id));
            true
        }
        _ => open.is_empty(),
    });
    in_order && open.is_empty()
}
