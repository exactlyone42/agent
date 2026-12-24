use crate::case::{Case, ENGLISH, LANGUAGE_ENV, TRADITIONAL_CHINESE};
use crate::outcome::Outcome;
use crate::run_each::run_each;
use serde_json::json;

fn request(endpoint: &str, prompt: &str) -> String {
    json!({
        "endpoint": endpoint,
        "model": "fixture-model",
        "task": {
            "input": "missing.txt",
            "output": "new.txt",
            "prompt": prompt,
            "allowed_tools": ["read_input"]
        }
    })
    .to_string()
}

fn failure(case: &Case, args: &[&str], language: &str) -> Outcome {
    let mut command = case.cli(args);
    command.env(LANGUAGE_ENV, language);
    let result = case.execute(command);
    assert_eq!(result.code(), Some(1), "{}", result.stderr);
    let message = result.json()["message"].clone();
    let shown = message.as_str().expect("message text");
    assert!(result.stderr.ends_with(&format!("{shown}\n")), "{shown}");
    result
}

#[test]
fn a_failure_has_one_code_in_both_languages() {
    let case = Case::new();
    let local = "http://127.0.0.1:1/v1";
    for (name, content) in [
        ("broken.json", "{".to_string()),
        ("large.json", "x".repeat(65537)),
        ("remote.json", request("https://example.com/v1", "work")),
        ("no_prompt.json", request(local, "")),
        ("no_source.json", request(local, "work")),
    ] {
        std::fs::write(case.root().join(name), content).expect("task file");
    }
    let cases: [(&[&str], &str); 12] = [
        (&[], "invalid_arguments"),
        (&["other"], "invalid_arguments"),
        (&["status", "absent"], "state_dir_missing"),
        (&["events", "absent", "x"], "invalid_event_position"),
        (&["run", "absent.json"], "task_file_open_failed"),
        (&["run", "broken.json"], "task_file_invalid"),
        (&["run", "large.json"], "task_file_too_large"),
        (&["run", "remote.json"], "endpoint_rejected"),
        (&["run", "no_prompt.json"], "task_content_invalid"),
        (&["run", "no_source.json"], "source_open_failed"),
        (&["status", "absent"], "task_not_found"),
        (&["events", "absent", "-1"], "negative_event_position"),
    ];
    let check = |(args, code): (&[&str], &str)| {
        let chinese = failure(&case, args, TRADITIONAL_CHINESE);
        let english = failure(&case, args, ENGLISH);
        assert_eq!(chinese.error_code(), code);
        assert_eq!(english.error_code(), code);
        assert_ne!(chinese.stderr, english.stderr);
    };
    run_each(cases, check);
    let locks = case.state().join("locks");
    std::fs::remove_dir_all(&locks).expect("lock folder");
    std::fs::write(&locks, "").expect("a file in its place");
    check((&["run", "no_source.json"], "task_lock_failed"));
}
