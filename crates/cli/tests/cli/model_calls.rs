use crate::case::Case;
use crate::stored_result::stored_result;
use serde_json::Value;

pub fn model_calls(case: &Case, task_id: &str) -> Vec<Value> {
    let (_, events) = stored_result(case, task_id);
    let (calls, others): (Vec<_>, Vec<_>) = events
        .into_iter()
        .partition(|event| event["event_type"] == "model_called");
    assert!(others.iter().all(|event| event["model_call"].is_null()));
    calls
        .into_iter()
        .map(|event| event["model_call"].clone())
        .collect()
}
