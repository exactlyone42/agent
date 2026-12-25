use crate::case::Case;
use crate::empty_store::empty_store;
use crate::file_task_run::FileTaskRun;
use crate::old_store::{OldStore, SAVED_TASK, shorten};
use crate::run_each::run_each;
use serde_json::Value;

fn listed(case: &Case, after: Option<&str>) -> Vec<String> {
    let args: Vec<&str> = ["list"].into_iter().chain(after).collect();
    let result = case.run(&args);
    assert_eq!(result.code(), Some(0), "{}", result.stderr);
    assert_eq!(result.stderr, "");
    result
        .lines()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect()
}

#[test]
fn an_empty_store_lists_nothing() {
    let (case, _) = empty_store();
    assert!(listed(&case, None).is_empty());
}

#[test]
fn the_latest_update_comes_first() {
    let (case, database) = empty_store();
    database
        .execute_batch(
            "INSERT INTO tasks(task_id, recorded_state, last_seq, updated_at) VALUES
             ('a', 'succeeded', 1, '2026-12-24T00:00:02.000Z'),
             ('b', 'succeeded', 1, '2026-12-24T00:00:01.000Z'),
             ('c', 'succeeded', 1, '2026-12-24T00:00:03.000Z');",
        )
        .expect("saved tasks");
    assert_eq!(listed(&case, None), ["c", "a", "b"]);
    assert_eq!(listed(&case, Some("a")), ["b"]);
    let absent = case.run(&["list", "absent"]);
    assert_eq!(absent.code(), Some(1));
    assert_eq!(absent.error_code(), "task_not_found");
}

#[test]
fn pages_show_every_task_once_when_the_times_are_equal() {
    let (case, database) = empty_store();
    database
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 201)
             INSERT INTO tasks(task_id, recorded_state, last_seq, updated_at)
             SELECT printf('task-%03d', i), 'succeeded', 1, '2026-12-24T00:00:00.000Z' FROM n;",
        )
        .expect("saved tasks");
    let mut all = listed(&case, None);
    for size in [100, 1, 0] {
        let page = listed(&case, all.last().map(String::as_str));
        assert_eq!(page.len(), size);
        all.extend(page);
    }
    let expected: Vec<String> = (1..=201).rev().map(|i| format!("task-{i:03}")).collect();
    assert_eq!(all, expected);
}

#[test]
fn a_task_from_an_older_store_has_no_workspace() {
    let old = OldStore::new();
    let result = old.case.run(&["list"]);
    assert_eq!(result.code(), Some(0), "{}", result.stderr);
    let task = result.json();
    assert_eq!(task["task_id"], SAVED_TASK);
    assert_eq!(task["workspace"], Value::Null);
    assert_eq!(old.version(), 3);
}

#[test]
fn a_task_shows_the_folder_it_worked_in() {
    let run = FileTaskRun::new("denied", 1);
    let (outcome, _) = run.execute();
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stderr);
    let task = run.case.run(&["list"]).json();
    assert_eq!(task["recorded_state"], "failed");
    let folder = run.case.root().canonicalize().expect("workspace");
    assert_eq!(task["workspace"], folder.to_str().expect("workspace path"));
}

#[test]
fn a_damaged_store_reports_one_failure_and_no_task() {
    run_each(["garbage", "shortened"], |damage| {
        let old = OldStore::new();
        let database = old.case.database();
        match damage {
            "garbage" => std::fs::write(&database, "not a database".repeat(1000)).unwrap(),
            _ => shorten(&database),
        }
        for command in ["list", "result", "events"] {
            let args: &[&str] = match command {
                "list" => &["list"],
                "result" => &["result", SAVED_TASK],
                _ => &["events", SAVED_TASK, "--follow"],
            };
            let result = old.case.run(args);
            assert_eq!(result.code(), Some(1), "{command}");
            assert_eq!(result.lines().len(), 1, "{}", result.stdout);
            assert_eq!(result.error_code(), "database_failed", "{command}");
        }
    });
}
