use crate::await_flag::await_flag;
use crate::case::Case;
use crate::count_events::count_events;
use crate::crash_task::CrashTask;
use crate::held_task::WAIT;
use crate::open_database::open_database;
use crate::sync_pipes::SyncPipes;

const SAVED_REPLIES: &str = "SELECT count(*) FROM task_messages WHERE json_extract(message_json, '$.assistant') IS NOT NULL";
const CANCEL_REQUEST: &str = "INSERT INTO task_requests(task_id,kind) VALUES(?1,'cancel')";

fn reply_is_saved(case: &Case) -> bool {
    open_database(&case.database())
        .query_row(SAVED_REPLIES, [], |row| row.get::<_, i64>(0))
        .is_ok_and(|count| count > 0)
}

fn check_refused(crash: &CrashTask, task_id: &str) {
    let refused = crash.case.run(&["resume", task_id]);
    assert_eq!(refused.code(), Some(1), "{}", refused.stdout);
    assert_eq!(refused.error_code(), "task_files_changed");
    assert!(refused.stderr.contains("task.json"), "{}", refused.stderr);
    assert!(!crash.output.exists(), "the refused task wrote its output");
    let status = crash.case.run(&["status", task_id]).json();
    assert_eq!(status["state"], "interrupted");
}

fn kill_during_request(held_request: usize) -> (CrashTask, String) {
    let crash = CrashTask::holding(held_request);
    let running = crash.case.spawn(crash.command());
    assert!(await_flag(&crash.waiting, WAIT), "the model was not asked");
    let task_id = crash.kill(running);
    (crash, task_id)
}

#[test]
fn before_the_reply_is_saved_the_model_is_asked_again() {
    let (crash, task_id) = kill_during_request(1);
    assert!(!reply_is_saved(&crash.case));
    crash.check_resumed(&task_id, 3);
}

fn kill_after_the_reply_is_saved() -> (CrashTask, String) {
    let crash = CrashTask::holding(0);
    let mut command = crash.command();
    let log = crash.case.database().with_extension("sqlite3-wal");
    let mut save = SyncPipes::attach(&mut command, &crash.library, &log);
    let mut running = crash.case.spawn(command);
    loop {
        assert!(save.reached(&mut running), "the reply was not saved");
        if reply_is_saved(&crash.case) {
            break;
        }
        save.release();
    }
    let task_id = crash.kill(running);
    assert!(
        !crash.output.exists(),
        "the tool ran before the reply was saved"
    );
    assert_eq!(count_events(&crash.case, &task_id, "tool_dispatched"), 0);
    (crash, task_id)
}

#[test]
fn after_the_reply_is_saved_its_tool_runs_without_asking_again() {
    let (crash, task_id) = kill_after_the_reply_is_saved();
    crash.check_resumed(&task_id, 2);
}

#[test]
fn a_stored_cancel_request_stops_the_resume_before_the_saved_tool_runs() {
    let (crash, task_id) = kill_after_the_reply_is_saved();
    open_database(&crash.case.database())
        .execute(CANCEL_REQUEST, [&task_id])
        .expect("cancel request");
    let outcome = crash.case.run(&["resume", &task_id]);
    assert_eq!(outcome.code(), Some(130), "{}", outcome.stderr);
    assert_eq!(outcome.json()["state"], "cancelled");
    assert!(
        !crash.output.exists(),
        "the cancelled task wrote its output"
    );
    assert_eq!(count_events(&crash.case, &task_id, "tool_dispatched"), 0);
}

#[test]
fn a_permission_taken_out_of_the_task_file_stops_the_resume() {
    let (crash, task_id) = kill_after_the_reply_is_saved();
    let task_file = crash.case.root().join("task.json");
    let original = std::fs::read_to_string(&task_file).expect("task file");
    let revoked = original.replace("\"write_output\"", "");
    assert_ne!(revoked, original);
    std::fs::remove_file(&task_file).expect("removed task file");
    check_refused(&crash, &task_id);
    std::fs::write(&task_file, revoked).expect("changed task file");
    check_refused(&crash, &task_id);
    std::fs::write(&task_file, original).expect("restored task file");
    crash.check_resumed(&task_id, 2);
}

#[test]
fn after_the_tool_is_dispatched_the_write_is_not_repeated() {
    let crash = CrashTask::holding(0);
    let mut command = crash.command();
    let mut write = SyncPipes::attach(&mut command, &crash.library, &crash.output);
    let mut running = crash.case.spawn(command);
    assert!(write.reached(&mut running), "the write was not reached");
    let task_id = crash.kill(running);
    let left = std::fs::read(&crash.output).expect("output");
    for _ in 0..2 {
        let outcome = crash.case.run(&["resume", &task_id]);
        assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
        assert_eq!(outcome.error_code(), "outcome_unknown");
    }
    let status = crash.case.run(&["status", &task_id]).json();
    assert_eq!(status["state"], "outcome_unknown");
    assert_eq!(count_events(&crash.case, &task_id, "tool_dispatched"), 1);
    assert_eq!(std::fs::read(&crash.output).expect("output"), left);
}

#[test]
fn after_the_receipt_is_saved_the_write_is_not_repeated() {
    let (crash, task_id) = kill_during_request(2);
    crash.check_resumed(&task_id, 3);
}
