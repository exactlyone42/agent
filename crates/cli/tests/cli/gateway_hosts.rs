use crate::case::Case;
use crate::run_each::run_each;
use agent_platform_agent::store::{TaskSpec, TaskStore};
use agent_platform_agent::task::FileTask;
use serde_json::{Value, json};
use std::path::PathBuf;

const COMPANY: &str = "https://gateway.example.com/v1";
const LOCAL: &str = "http://127.0.0.1:1/v1";
const LISTED: &str = r#"{"gateway_hosts": ["gateway.example.com"]}"#;

fn request(endpoint: &str) -> Value {
    json!({
        "endpoint": endpoint,
        "model": "fixture-model",
        "task": {
            "input": "missing.txt",
            "output": "output.txt",
            "prompt": "work",
            "allowed_tools": ["read_input"]
        }
    })
}

fn failure(case: &Case, endpoint: &str) -> String {
    let task = case.write_task(&request(endpoint));
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    outcome.error_code()
}

fn with_settings(content: &str) -> (Case, PathBuf) {
    let case = Case::new();
    assert_eq!(failure(&case, LOCAL), "source_open_failed");
    let settings = case.state().join("settings.json");
    std::fs::write(&settings, content).expect("settings");
    (case, settings)
}

#[test]
fn another_host_is_refused_until_the_user_lists_it() {
    let case = Case::new();
    assert_eq!(failure(&case, COMPANY), "endpoint_rejected");
    let (case, _) = with_settings(LISTED);
    let endpoints = [
        (COMPANY, "source_open_failed"),
        ("https://GATEWAY.example.com:8443/v1", "source_open_failed"),
        (LOCAL, "source_open_failed"),
        ("http://gateway.example.com/v1", "endpoint_rejected"),
        ("https://other.example.com/v1", "endpoint_rejected"),
        (
            "https://gateway.example.com.other.example/v1",
            "endpoint_rejected",
        ),
        ("https://192.0.2.1/v1", "endpoint_rejected"),
        ("https://user@gateway.example.com/v1", "endpoint_rejected"),
        (
            "https://gateway.example.com/v1?key=value",
            "endpoint_rejected",
        ),
    ];
    run_each(endpoints, |(endpoint, code)| {
        assert_eq!(failure(&case, endpoint), code, "{endpoint}");
    });
}

#[test]
fn a_settings_file_that_cannot_be_trusted_lists_no_host() {
    let padding = " ".repeat(64 * 1024);
    let large = format!("{LISTED}{padding}");
    let contents = [
        "{",
        r#"{"hosts": ["gateway.example.com"]}"#,
        r#"{"gateway_hosts": ["gateway.example.com", "https://other.example"]}"#,
        large.as_str(),
    ];
    run_each(contents, |content| {
        let (case, settings) = with_settings(content);
        let task = case.write_task(&request(COMPANY));
        let outcome = case.run(&["run", task.to_str().expect("task path")]);
        assert_eq!(outcome.error_code(), "settings_invalid", "{content:.80}");
        let path = settings.to_str().expect("settings path");
        assert!(outcome.stderr.contains(path), "{}", outcome.stderr);
        assert_eq!(failure(&case, LOCAL), "source_open_failed");
    });
    let (case, settings) = with_settings("");
    std::fs::remove_file(&settings).expect("settings");
    std::fs::create_dir(&settings).expect("a folder in its place");
    assert_eq!(failure(&case, COMPANY), "settings_invalid");
}

#[test]
fn a_settings_file_as_large_as_the_limit_is_still_read() {
    let padding = " ".repeat(64 * 1024 - LISTED.len());
    let (case, _) = with_settings(&format!("{LISTED}{padding}"));
    assert_eq!(failure(&case, COMPANY), "source_open_failed");
}

#[cfg(unix)]
#[test]
fn a_settings_file_that_cannot_be_opened_is_not_taken_as_missing() {
    let (case, settings) = with_settings(LISTED);
    crate::set_mode::set_mode(&settings, 0o000);
    assert_eq!(failure(&case, COMPANY), "settings_invalid");
}

fn save_task(case: &Case, request: &Value) -> String {
    let task_file = case.write_task(request);
    let mut task: FileTask = serde_json::from_value(request["task"].clone()).expect("task");
    task.input = task.input.map(|path| case.root().join(path));
    task.output = task.output.map(|path| case.root().join(path));
    let spec = TaskSpec {
        task_file,
        workspace: case.root().into(),
        endpoint: request["endpoint"].as_str().expect("endpoint").into(),
        model: "fixture-model".into(),
        model_parameters: serde_json::Map::new(),
        task,
    };
    let mut store = TaskStore::open(&case.database()).expect("task database");
    store.start_spec(&spec).expect("saved task").0
}

#[test]
fn a_host_that_is_no_longer_listed_stops_the_resume() {
    let (case, settings) = with_settings(LISTED);
    let task_id = save_task(&case, &request(COMPANY));
    let changes = [("{}", "endpoint_rejected"), ("{", "settings_invalid")];
    run_each(changes, |(content, code)| {
        std::fs::write(&settings, content).expect("settings");
        let outcome = case.run(&["resume", &task_id]);
        assert_eq!(outcome.code(), Some(1));
        assert_eq!(outcome.error_code(), code);
    });
    let status = case.run(&["status", &task_id]).json();
    assert_eq!(status["state"], "interrupted");
    assert_eq!(status["generation"], 1);
}

#[test]
fn a_task_cannot_write_into_the_state_folder() {
    let (case, settings) = with_settings(LISTED);
    std::fs::create_dir(case.root().join("other")).expect("another folder");
    std::fs::remove_file(&settings).expect("settings");
    let outputs = [
        "state/settings.json",
        "other/../state/settings.json",
        "state/locks/settings.json",
    ];
    let before = case.run(&["list"]).stdout;
    run_each(outputs, |output| {
        let mut request = request(LOCAL);
        request["task"]["output"] = json!(output);
        let task = case.write_task(&request);
        let outcome = case.run(&["run", task.to_str().expect("task path")]);
        assert_eq!(outcome.code(), Some(1));
        assert_eq!(outcome.error_code(), "output_rejected", "{output}");
        assert_eq!(case.run(&["list"]).stdout, before);
    });
}

#[test]
fn a_task_saved_by_an_older_version_cannot_write_into_the_state_folder_either() {
    let (case, settings) = with_settings(LISTED);
    std::fs::remove_file(&settings).expect("settings");
    let mut request = request(LOCAL);
    request["task"]["output"] = json!("state/settings.json");
    let task_id = save_task(&case, &request);
    let outcome = case.run(&["resume", &task_id]);
    assert_eq!(outcome.code(), Some(1));
    assert_eq!(outcome.error_code(), "output_rejected");
    let status = case.run(&["status", &task_id]).json();
    assert_eq!(status["state"], "interrupted");
}

#[cfg(unix)]
#[test]
fn a_link_does_not_lead_the_output_into_the_state_folder() {
    let (case, _) = with_settings(LISTED);
    std::os::unix::fs::symlink(case.state(), case.root().join("link")).expect("link");
    let mut request = request(LOCAL);
    request["task"]["output"] = json!("link/new/output.txt");
    let task = case.write_task(&request);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.error_code(), "output_rejected");
}
