use crate::held_task::{HeldTask, WAIT};
use crate::open_database::open_database;
use crate::output_only_task::output_only_task;
use crate::run_each::run_each;
use crate::stored_result::stored_result;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::time::Duration;

fn event_of(line: Option<String>) -> Value {
    serde_json::from_str(&line.expect("one event")).expect("event json")
}

#[test]
fn a_broken_reader_continues_from_its_last_event_until_the_task_ends() {
    let held = HeldTask::new();
    let case = &held.case;
    let (running, task_id) = held.start();
    let task_id = task_id.as_str();
    let mut first = case.spawn(case.cli(&["events", task_id, "--follow"]));
    let mut events = Vec::new();
    while events.last() != Some(&json!("tool_succeeded")) {
        events.push(event_of(first.stdout_line(WAIT))["event_type"].clone());
    }
    let last = events.len().to_string();
    assert!(!first.wait_for(Duration::from_millis(500)));
    drop(first);
    let second = case.spawn(case.cli(&["events", task_id, &last, "--follow"]));
    held.answer.store(true, Ordering::SeqCst);
    let outcome = running.finish();
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let rest = second.finish();
    assert_eq!(rest.code(), Some(0), "{}", rest.stderr);
    assert_eq!(rest.stderr, "");
    let (_, stored) = stored_result(case, task_id);
    assert_eq!(rest.lines(), stored[events.len()..]);
    assert_eq!(stored.last().unwrap()["event_type"], "needs_review");
}

#[test]
fn following_a_finished_task_prints_every_page_and_ends() {
    let held = HeldTask::new();
    held.answer.store(true, Ordering::SeqCst);
    let case = &held.case;
    let task = output_only_task(case, &held.server);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    let started = outcome.started();
    let task_id = started["task_id"].as_str().expect("task id");
    run_each([200, 250], |total: i64| {
        open_database(&case.database())
            .execute(
                "WITH RECURSIVE n(i) AS (SELECT last_seq + 1 FROM tasks UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
                 INSERT INTO events(event_id, task_id, seq, event_type)
                 SELECT 'added-' || i, task_id, i, 'tool_failed' FROM n, tasks",
                [total],
            )
            .expect("added events");
        open_database(&case.database())
            .execute("UPDATE tasks SET last_seq = ?1", [total])
            .expect("last event");
        let followed = case.run(&["events", task_id, "--follow"]);
        assert_eq!(followed.code(), Some(0), "{}", followed.stderr);
        let sequence: Vec<i64> = followed
            .lines()
            .iter()
            .map(|event| event["seq"].as_i64().expect("seq"))
            .collect();
        assert_eq!(sequence, (1..=total).collect::<Vec<_>>());
    });
}
