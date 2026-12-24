use crate::case::Case;
use crate::compile_fixture::compile_fixture;
use crate::stored_result::stored_result;
use crate::sync_pipes::SyncPipes;
use crate::task_id_of::task_id_of;
use serde_json::json;
use std::time::Duration;

#[test]
fn second_interrupt_exits_even_when_file_open_is_stuck() {
    let case = Case::new();
    let library = compile_fixture(case.root());
    let source = case.root().join("source.txt");
    std::fs::write(&source, "preserve source").unwrap();
    let output = case.root().join("output.txt");
    let task = case.write_task(&json!({
        "endpoint": "http://127.0.0.1:1/v1",
        "model": "fixture-model",
        "task": {
            "prompt": "work",
            "input": source,
            "output": output,
            "allowed_tools": ["read_input", "write_output"]
        }
    }));
    let mut command = case.cli(&["run", task.to_str().unwrap()]);
    let mut stuck = SyncPipes::attach_open(&mut command, &library, &source);
    let mut running = case.spawn(command);
    assert!(
        stuck.reached(&mut running),
        "file open did not reach blocking boundary"
    );
    running.signal(libc::SIGINT);
    assert!(!running.wait_for(Duration::from_millis(500)));
    running.signal(libc::SIGINT);
    let outcome = running.finish();
    assert_eq!(outcome.code(), Some(130), "{}", outcome.stderr);
    assert_eq!(std::fs::read_to_string(&source).unwrap(), "preserve source");
    assert!(!output.exists());
    let task_id = task_id_of(&outcome.stderr);
    assert_eq!(outcome.json()["task_id"], task_id);
    let (status, events) = stored_result(&case, &task_id);
    assert_eq!(status["recorded_state"], "running");
    assert_eq!(status["state"], "interrupted");
    assert_eq!(events.len(), 1);
}
