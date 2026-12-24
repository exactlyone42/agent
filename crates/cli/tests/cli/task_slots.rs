use crate::await_flag::await_flag;
use crate::case::Case;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::held_task::WAIT;
use crate::output_only_task::output_only_task;
use crate::running::Running;
use crate::text_message::text_message;
use crate::write_json::write_json;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn start(case: &Case, run: &[&str]) -> (Running, String) {
    let running = case.spawn(case.cli(run));
    let line = running.stdout_line(WAIT).expect("started line");
    let started: serde_json::Value = serde_json::from_str(&line).expect("started json");
    let task_id = started["task_id"].as_str().expect("task id").to_string();
    (running, task_id)
}

fn refuse(case: &Case, args: &[&str]) {
    let running = case.spawn(case.cli(args));
    let line = running.stdout_line(WAIT).expect("a refusal");
    assert!(line.contains("too_many_tasks"), "{line}");
    assert_eq!(running.finish().code(), Some(1));
}

#[test]
fn a_fifth_task_is_refused_until_one_of_the_four_ends() {
    let answer = Arc::new(AtomicBool::default());
    let held = answer.clone();
    let server = FakeServer::start(move |_, _, stream| {
        assert!(await_flag(&held, 3 * WAIT));
        write_json(stream, &completion(text_message("done"), "stop"));
    });
    let case = Case::new();
    let task = output_only_task(&case, &server);
    let run = ["run", task.to_str().expect("task path")];
    let mut tasks = Vec::from([(); 4].map(|()| start(&case, &run)));
    refuse(&case, &run);
    assert_eq!(case.run(&["list"]).lines().len(), 4);
    let (stopped, task_id) = tasks.pop().expect("running task");
    stopped.kill();
    tasks.push(start(&case, &run));
    refuse(&case, &["resume", &task_id]);
    let status = case.run(&["status", &task_id]).json();
    assert_eq!(status["state"], "interrupted");
    assert_eq!(status["generation"], 1);
    answer.store(true, Ordering::SeqCst);
    for (running, _) in tasks {
        let ended = running.finish();
        assert_eq!(ended.error_code(), "artifact_missing", "{}", ended.stderr);
    }
    let resumed = case.run(&["resume", &task_id]);
    assert_eq!(resumed.error_code(), "artifact_missing");
}
