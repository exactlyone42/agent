use crate::open_database::open_database;
use crate::run_each::run_each;
use crate::stored_result::stored_result;
use crate::sync_pipes::SyncPipes;
use crate::task_id_of::task_id_of;
use crate::write_once::{CONTENT, WriteOnce};
use serde_json::Value;
use std::time::Duration;

#[test]
fn a_run_killed_around_a_write_shows_as_interrupted() {
    run_each(
        [("before", None), ("after", Some(CONTENT))],
        |(when, kept)| {
            let run = WriteOnce::new();
            let mut command = run.command();
            let mut write = match when {
                "before" => SyncPipes::attach_open(&mut command, &run.library, &run.output),
                _ => SyncPipes::attach(&mut command, &run.library, &run.output),
            };
            let mut running = run.case.spawn(command);
            assert!(write.reached(&mut running), "the write was not reached");
            let started = running.stderr_line(Duration::from_secs(5)).unwrap();
            let task_id = task_id_of(&started);
            let (status, _) = stored_result(&run.case, &task_id);
            assert_eq!(status["state"], "running");
            assert_eq!(status["recorded_state"], "running");
            let follow = run.case.cli(&["events", &task_id, "--follow"]);
            let mut follower = run.case.spawn(follow);
            assert!(follower.stdout_line(Duration::from_secs(5)).is_some());
            assert!(!follower.wait_for(Duration::from_millis(500)));
            running.signal(libc::SIGKILL);
            assert_eq!(running.finish().signal(), Some(libc::SIGKILL));
            let followed = follower.finish();
            assert_eq!(followed.code(), Some(0), "{}", followed.stderr);
            assert!(followed.stderr.contains("任務已中斷"));
            let (status, events) = stored_result(&run.case, &task_id);
            assert_eq!(followed.lines(), events);
            assert_eq!(status["state"], "interrupted");
            assert_eq!(run.case.run(&["list"]).json()["state"], "interrupted");
            let result = run.case.run(&["result", &task_id]).json();
            assert_eq!(result["state"], "interrupted");
            assert_eq!(result["verification"], "not_run");
            assert_eq!(result["files"][0]["change"], "unconfirmed");
            assert_eq!(result["files"][0]["diff"], Value::Null);
            assert_eq!(status["recorded_state"], "running");
            assert_eq!(events.last().unwrap()["event_type"], "tool_dispatched");
            assert_eq!(run.written().as_deref(), kept);
            assert_eq!(run.server.requests().len(), 1);
            let intent: String = open_database(&run.case.database())
                .query_row("SELECT status FROM tool_intents", [], |row| row.get(0))
                .unwrap();
            assert_eq!(intent, "dispatched");
        },
    );
}

#[test]
fn a_run_stopped_during_a_write_keeps_that_write_and_ends_cancelled() {
    let run = WriteOnce::new();
    let mut command = run.command();
    let mut write = SyncPipes::attach(&mut command, &run.library, &run.output);
    let mut running = run.case.spawn(command);
    assert!(write.reached(&mut running), "the write was not reached");
    running.signal(libc::SIGINT);
    assert!(!running.wait_for(Duration::from_millis(200)));
    write.release();
    let outcome = running.finish();
    assert_eq!(outcome.code(), Some(130), "{}", outcome.stderr);
    let report = outcome.json();
    assert_eq!(report["state"], "cancelled");
    assert_eq!(report["artifact_created"], true);
    assert_eq!(run.written().as_deref(), Some(CONTENT));
    let (status, events) = stored_result(&run.case, report["task_id"].as_str().unwrap());
    assert_eq!(status["state"], "cancelled");
    assert_eq!(events.last().unwrap()["event_type"], "cancelled");
}
