use crate::await_flag::await_flag;
use crate::case::{ENGLISH, LANGUAGE_ENV, TRADITIONAL_CHINESE};
use crate::held_task::{HeldTask, WAIT};
use crate::stored_result::stored_result;
use crate::sync_pipes::SyncPipes;
use crate::task_id_of::task_id_of;
use crate::write_once::{CONTENT, WriteOnce};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const CALLER_TIMEOUT: Duration = Duration::from_secs(15);

#[test]
fn a_request_during_a_write_is_confirmed_only_after_the_write_ends() {
    let run = WriteOnce::new();
    let mut command = run.command();
    let mut write = SyncPipes::attach(&mut command, &run.library, &run.output);
    let mut running = run.case.spawn(command);
    assert!(write.reached(&mut running), "the write was not reached");
    let task_id = task_id_of(&running.stderr_line(WAIT).expect("task identifier"));
    let languages = [
        (TRADITIONAL_CHINESE, "還沒確認任務已停止"),
        (ENGLISH, "not confirmed that the task stopped"),
    ];
    let asked = Instant::now();
    let requests = languages.map(|(language, notice)| {
        let mut command = run.case.cli(&["cancel", &task_id]);
        command.env(LANGUAGE_ENV, language);
        (run.case.spawn(command), notice)
    });
    for (request, notice) in requests {
        let outcome = request.finish();
        assert_eq!(outcome.code(), Some(0), "{}", outcome.stderr);
        assert_eq!(
            outcome.json(),
            json!({"cancel": "requested", "state": "running", "task_id": task_id})
        );
        assert!(outcome.stderr.contains(notice), "{}", outcome.stderr);
    }
    assert!(asked.elapsed() < CALLER_TIMEOUT);
    write.release();
    let outcome = running.finish();
    assert_eq!(outcome.code(), Some(130), "{}", outcome.stderr);
    assert_eq!(outcome.json()["artifact_created"], true);
    assert_eq!(run.written().as_deref(), Some(CONTENT));
    let report = run.case.run(&["cancel", &task_id]).json();
    assert_eq!(report["cancel"], "stopped");
    assert_eq!(report["state"], "cancelled");
}

#[test]
fn a_request_closes_a_task_whose_process_died_while_waiting() {
    let held = HeldTask::new();
    let (running, task_id) = held.start();
    assert!(await_flag(&held.waiting, WAIT), "the model was not asked");
    running.signal(libc::SIGKILL);
    assert_eq!(running.finish().signal(), Some(libc::SIGKILL));
    held.answer.store(true, Ordering::SeqCst);
    let outcome = held.case.run(&["cancel", &task_id]);
    assert_eq!(outcome.code(), Some(0), "{}", outcome.stderr);
    assert_eq!(outcome.json()["cancel"], "stopped");
    assert_eq!(outcome.json()["state"], "cancelled");
    let (status, events) = stored_result(&held.case, &task_id);
    assert_eq!(status["state"], "cancelled");
    assert_eq!(status["artifact_created"], Value::Null);
    assert_eq!(events.last().unwrap()["event_type"], "cancelled");
}

#[test]
fn a_request_does_not_hide_an_unconfirmed_write() {
    let run = WriteOnce::new();
    let mut command = run.command();
    let mut write = SyncPipes::attach(&mut command, &run.library, &run.output);
    let mut running = run.case.spawn(command);
    assert!(write.reached(&mut running), "the write was not reached");
    let task_id = task_id_of(&running.stderr_line(WAIT).expect("task identifier"));
    running.signal(libc::SIGKILL);
    assert_eq!(running.finish().signal(), Some(libc::SIGKILL));
    let report = run.case.run(&["cancel", &task_id]).json();
    assert_eq!(report["cancel"], "stopped");
    assert_eq!(report["state"], "outcome_unknown");
    let result = run.case.run(&["result", &task_id]).json();
    assert_eq!(result["files"][0]["change"], "unconfirmed");
}
