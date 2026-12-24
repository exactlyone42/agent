use crate::case::Case;
use crate::stored_result::stored_result;

pub fn count_events(case: &Case, task_id: &str, kind: &str) -> usize {
    let (_, events) = stored_result(case, task_id);
    let same = events.iter().filter(|event| event["event_type"] == kind);
    same.count()
}
