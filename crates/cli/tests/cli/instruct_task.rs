use crate::await_flag::await_flag;
use crate::count_events::count_events;
use crate::held_task::{HeldTask, INSTRUCTION, WAIT};
use crate::run_each::run_each;
use crate::stored_result::stored_result;
use std::sync::atomic::Ordering;

#[test]
fn an_instruction_joins_the_next_request() {
    let held = HeldTask::new();
    let (running, task_id) = held.start();
    assert!(await_flag(&held.waiting, WAIT), "the model was not asked");
    held.instruct(&task_id);
    held.answer.store(true, Ordering::SeqCst);
    let outcome = running.finish();
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    assert_eq!(held.server.requests().len(), 3);
    assert_eq!(held.instructed_requests(), 1);
    assert_eq!(count_events(&held.case, &task_id, "instruction_added"), 1);
    assert_eq!(count_events(&held.case, &task_id, "tool_dispatched"), 1);
}

#[test]
fn a_finished_task_refuses_an_instruction_and_a_resume() {
    let held = HeldTask::new();
    held.answer.store(true, Ordering::SeqCst);
    let (running, task_id) = held.start();
    assert_eq!(running.finish().code(), Some(2));
    let stored = stored_result(&held.case, &task_id);
    let refused: [(&[&str], &str); 5] = [
        (&["instruct", &task_id, INSTRUCTION], "task_finished"),
        (&["resume", &task_id], "task_finished"),
        (&["instruct", "absent", INSTRUCTION], "task_not_found"),
        (&["resume", "absent"], "task_not_found"),
        (&["instruct", &task_id, " \n"], "task_content_invalid"),
    ];
    run_each(refused, |(command, code)| {
        let outcome = held.case.run(command);
        assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
        assert_eq!(outcome.error_code(), code);
    });
    assert_eq!(stored_result(&held.case, &task_id), stored);
    assert_eq!(held.server.requests().len(), 2);
}

#[test]
fn an_instruction_near_the_end_is_used_refused_or_reported() {
    run_each(0..5, |_| {
        let held = HeldTask::new();
        let (running, task_id) = held.start();
        assert!(await_flag(&held.waiting, WAIT), "the model was not asked");
        let command = held.case.cli(&["instruct", &task_id, INSTRUCTION]);
        let request = held.case.spawn(command);
        held.answer.store(true, Ordering::SeqCst);
        let answer = request.finish();
        assert_eq!(running.finish().code(), Some(2));
        let used = held.instructed_requests();
        let missed = count_events(&held.case, &task_id, "instruction_missed");
        match answer.code() {
            Some(0) => assert_eq!(used + missed, 1),
            _ => assert_eq!((answer.error_code().as_str(), used), ("task_finished", 0)),
        }
    });
}
