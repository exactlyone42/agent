use crate::case::Case;
use crate::fake_server::FakeServer;
use crate::open_database::open_database;
use crate::output_only_task::output_only_task;
use std::io::PipeWriter;
use std::process::{Command, Output};

fn closed_pipe() -> PipeWriter {
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    writer
}

fn finish(command: &mut Command) -> Output {
    command.output().expect("run agent-platform")
}

#[test]
fn a_closed_stdout_is_an_error_without_a_panic() {
    let case = Case::new();
    for args in [["version"], ["--help"]] {
        let output = finish(case.cli(&args).stdout(closed_pipe()));
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let shown = String::from_utf8_lossy(&output.stderr);
        assert!(shown.contains("無法輸出"), "{shown}");
    }
}

#[test]
fn a_closed_stderr_does_not_hide_the_error_code() {
    let case = Case::new();
    let output = finish(case.cli(&["status", "absent"]).stderr(closed_pipe()));
    assert_eq!(output.status.code(), Some(1));
    let shown = String::from_utf8_lossy(&output.stdout);
    assert!(shown.contains("state_dir_missing"), "{shown}");
}

#[test]
fn a_task_nobody_can_follow_is_cancelled_before_the_model() {
    let case = Case::new();
    let server = FakeServer::start(|_, _, _| {});
    let task = output_only_task(&case, &server);
    let mut command = case.cli(&["run", task.to_str().expect("task path")]);
    let output = finish(command.stdout(closed_pipe()));
    assert_eq!(output.status.code(), Some(1));
    assert!(server.requests().is_empty());
    let state: String = open_database(&case.database())
        .query_row("SELECT recorded_state FROM tasks", [], |row| row.get(0))
        .expect("stored task");
    assert_eq!(state, "cancelled");
}
