use crate::case::{Case, ENGLISH, LANGUAGE_ENV};
use crate::run_each::run_each;

#[test]
fn english_users_get_no_chinese_text() {
    let cases: [(&[&str], Option<&str>, &str); 3] = [
        (&["help", "extra"], None, "allowed_tools"),
        (&["status", "missing"], Some(""), "must not be empty"),
        (&["events", "missing", "x"], None, "must be an integer"),
    ];
    run_each(cases, |(args, state_dir, expected)| {
        let case = Case::new();
        let mut command = case.cli(args);
        command.env(LANGUAGE_ENV, ENGLISH);
        if let Some(value) = state_dir {
            command.env("AGENT_STATE_DIR", value);
        }
        let result = case.execute(command);
        assert_eq!(result.code(), Some(1));
        assert!(result.stderr.contains(expected), "{}", result.stderr);
        assert!(result.stderr.is_ascii(), "{}", result.stderr);
    });
}

#[test]
fn a_missing_source_is_explained_in_english() {
    let case = Case::new();
    let task = case.write_task(&serde_json::json!({
        "endpoint": "http://127.0.0.1:1/v1",
        "model": "fixture-model",
        "task": {
            "input": case.root().join("missing.txt"),
            "output": case.root().join("new.txt"),
            "prompt": "work",
            "allowed_tools": ["read_input"]
        }
    }));
    let mut command = case.cli(&["run", task.to_str().unwrap()]);
    command.env(LANGUAGE_ENV, ENGLISH);
    let result = case.execute(command);
    assert_eq!(result.code(), Some(1));
    let started = result.started();
    let task_id = started["task_id"].as_str().unwrap();
    assert!(
        result.stderr.contains(&format!("Task ID: {task_id}\n")),
        "{}",
        result.stderr
    );
    assert!(
        result
            .stderr
            .contains("Could not open the authorized source file"),
        "{}",
        result.stderr
    );
}
