use crate::assert_contract::assert_contract;
use crate::held_task::{HeldTask, INSTRUCTION, WAIT};
use crate::stored_result::stored_result;
use serde_json::json;
use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::{Duration, Instant};

#[test]
fn only_one_of_two_terminals_resumes_a_task() {
    let (held, task_id) = HeldTask::interrupted();
    let case = &held.case;
    let mut terminals = [(); 2].map(|()| case.spawn(case.cli(&["resume", &task_id])));
    let until = Instant::now() + WAIT;
    let refused = loop {
        if let Some(position) = terminals.iter_mut().position(|terminal| terminal.exited()) {
            break position;
        }
        assert!(Instant::now() < until, "both terminals resumed the task");
        sleep(Duration::from_millis(10));
    };
    held.answer.store(true, Ordering::SeqCst);
    let [first, second] = terminals.map(|terminal| terminal.finish());
    let (refused, resumed) = match refused {
        0 => (first, second),
        _ => (second, first),
    };
    assert_eq!(refused.code(), Some(1), "{}", refused.stdout);
    assert_eq!(refused.error_code(), "task_already_running");
    assert_eq!(resumed.code(), Some(2), "{}", resumed.stderr);
    assert_contract("run_started", resumed.started());
    assert_eq!(resumed.json()["artifact"], "awaiting_review");
    let (status, events) = stored_result(case, &task_id);
    assert_eq!(status["generation"], 2);
    let kinds: Vec<_> = events
        .iter()
        .map(|event| {
            (
                event["event_type"].as_str().expect("type"),
                &event["generation"],
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("started", &json!(1)),
            ("model_called", &json!(1)),
            ("approval_granted", &json!(1)),
            ("tool_dispatched", &json!(1)),
            ("tool_succeeded", &json!(1)),
            ("resumed", &json!(2)),
            ("model_called", &json!(2)),
            ("needs_review", &json!(2)),
        ]
    );
}

#[test]
fn an_instruction_for_an_interrupted_task_waits_for_its_resume() {
    let (held, task_id) = HeldTask::interrupted();
    held.instruct(&task_id);
    assert_eq!(held.instructed_requests(), 0);
    held.answer.store(true, Ordering::SeqCst);
    let outcome = held.case.run(&["resume", &task_id]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    assert_eq!(held.server.requests().len(), 3);
    assert_eq!(held.instructed_requests(), 1);
    let last = held.server.requests().pop().expect("request");
    let texts: Vec<_> = last["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|message| (message["role"].clone(), message["content"].clone()))
        .collect();
    assert_eq!(texts[0], (json!("user"), json!("produce output")));
    assert_eq!(texts[2].0, "tool");
    assert_eq!(texts[3], (json!("user"), json!(INSTRUCTION)));
}

#[test]
fn a_changed_output_stops_the_resume_until_it_is_put_back() {
    let (held, task_id) = HeldTask::interrupted();
    held.answer.store(true, Ordering::SeqCst);
    let output = held.case.root().join("output.txt");
    std::fs::write(&output, "changed by a person").expect("changed output");
    let before = stored_result(&held.case, &task_id);
    let refused = held.case.run(&["resume", &task_id]);
    assert_eq!(refused.code(), Some(1), "{}", refused.stdout);
    assert_eq!(refused.error_code(), "task_files_changed");
    assert!(refused.stderr.contains("output.txt"), "{}", refused.stderr);
    assert_eq!(stored_result(&held.case, &task_id), before);
    assert_eq!(before.0["state"], "interrupted");
    let content = std::fs::read_to_string(&output).expect("output");
    assert_eq!(content, "changed by a person");
    std::fs::write(&output, "kept").expect("restored output");
    let resumed = held.case.run(&["resume", &task_id]);
    assert_eq!(resumed.code(), Some(2), "{}", resumed.stderr);
}
