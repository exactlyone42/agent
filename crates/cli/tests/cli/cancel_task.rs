use crate::assert_contract::assert_contract;
use crate::await_flag::await_flag;
use crate::held_task::{HeldTask, WAIT};
use crate::output_only_task::output_only_task;
use crate::stored_result::stored_result;
use serde_json::json;
use std::sync::atomic::Ordering;

#[test]
fn two_requests_stop_a_task_that_waits_for_its_model_once() {
    let held = HeldTask::new();
    let case = &held.case;
    let (running, task_id) = held.start();
    assert!(await_flag(&held.waiting, WAIT), "the model was not asked");
    let requests = [(); 2].map(|()| case.spawn(case.cli(&["cancel", &task_id])));
    for request in requests {
        let outcome = request.finish();
        assert_eq!(outcome.code(), Some(0), "{}", outcome.stderr);
        assert_eq!(outcome.stderr, "");
        assert_contract("cancel", outcome.json());
    }
    let stored = stored_result(case, &task_id);
    held.answer.store(true, Ordering::SeqCst);
    let outcome = running.finish();
    assert_eq!(outcome.code(), Some(130), "{}", outcome.stderr);
    assert_eq!(outcome.json()["state"], "cancelled");
    assert_eq!(stored_result(case, &task_id), stored);
    assert_eq!(stored.0["artifact_created"], true);
    let kinds: Vec<_> = stored.1.iter().map(|event| &event["event_type"]).collect();
    let ends = kinds.iter().filter(|kind| **kind == "cancelled").count();
    assert_eq!((ends, kinds.last()), (1, Some(&&json!("cancelled"))));
    assert_contract("cancel", case.run(&["cancel", &task_id]).json());
    assert_eq!(stored_result(case, &task_id), stored);
}

#[test]
fn a_finished_task_keeps_its_result() {
    let held = HeldTask::new();
    held.answer.store(true, Ordering::SeqCst);
    let case = &held.case;
    let task = output_only_task(case, &held.server);
    let finished = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(finished.code(), Some(2), "{}", finished.stderr);
    let started = finished.started();
    let task_id = started["task_id"].as_str().expect("task id");
    let stored = stored_result(case, task_id);
    let outcome = case.run(&["cancel", task_id]);
    assert_eq!(outcome.code(), Some(0), "{}", outcome.stderr);
    assert_eq!(
        outcome.json(),
        json!({"cancel": "stopped", "state": "needs_review", "task_id": task_id})
    );
    assert_eq!(stored_result(case, task_id), stored);
    let missing = case.run(&["cancel", "absent"]);
    assert_eq!(missing.code(), Some(1));
    assert_eq!(missing.error_code(), "task_not_found");
}
