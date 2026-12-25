use crate::assert_contract::assert_contract;
use crate::case::{Case, ENGLISH, LANGUAGE_ENV, TRADITIONAL_CHINESE};
use crate::file_task_run::FileTaskRun;
use crate::run_each::run_each;
use crate::stored_result::stored_result;
use serde_json::Value;
use std::collections::HashSet;

fn version() -> Value {
    let case = Case::new();
    let result = case.run(&["version"]);
    assert_eq!(result.code(), Some(0), "{}", result.stderr);
    assert!(!case.state().exists());
    result.json()
}

#[test]
fn version_matches_the_first_contract() {
    let report = version();
    assert_eq!(report["program_version"], env!("CARGO_PKG_VERSION"));
    assert_contract("version", report);
}

#[test]
fn contract_names_are_unique() {
    let report = version();
    run_each(["commands", "event_types", "error_codes"], |list| {
        let names = report[list].as_array().expect("list of names");
        let unique: HashSet<&Value> = names.iter().collect();
        assert_eq!(unique.len(), names.len(), "{names:?}");
    });
}

#[test]
fn the_document_explains_every_name() {
    let document = include_str!("../../../../docs/design/cli.md");
    let report = version();
    run_each(["commands", "event_types", "error_codes"], |list| {
        let names = report[list].as_array().expect("list of names");
        for name in names.iter().filter_map(Value::as_str) {
            let explained = [format!("`{name}`"), format!("`{name} ")]
                .iter()
                .any(|text| document.contains(text));
            assert!(explained, "{name}");
        }
    });
}

#[test]
fn the_document_explains_every_stored_state() {
    let document = include_str!("../../../../docs/design/cli.md");
    let states = include_str!("../../../../sql/store_v2.sql")
        .split_once("recorded_state IN (")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(states, _)| states.replace('\'', "`"))
        .expect("stored states");
    for state in states.split(", ") {
        assert!(document.contains(state), "{state}");
    }
}

#[test]
fn usage_names_every_command_except_itself() {
    let report = version();
    let commands = report["commands"].as_array().expect("commands");
    for language in [ENGLISH, TRADITIONAL_CHINESE] {
        let case = Case::new();
        let mut help = case.cli(&["--help"]);
        help.env(LANGUAGE_ENV, language);
        let usage = case.execute(help).stdout;
        for command in commands.iter().filter(|command| *command != "--help") {
            let line = format!("agent-platform {}", command.as_str().expect("name"));
            assert!(usage.contains(&line), "{line}: {usage}");
        }
    }
}

#[test]
fn a_finished_task_matches_the_first_contract() {
    let run = FileTaskRun::new("correct", 0);
    let (outcome, _) = run.execute();
    assert_eq!(outcome.code(), Some(0), "{}", outcome.stderr);
    let report = outcome.json();
    let task_id = report["task_id"].as_str().expect("task id").to_string();
    assert_eq!(outcome.started()["task_id"], report["task_id"]);
    assert_contract("run_started", outcome.started());
    let (status, events) = stored_result(&run.case, &task_id);
    assert_contract("run_finished", report);
    assert_contract("status", status);
    assert_contract("events", events.into());
    assert_contract("list", run.case.run(&["list"]).json());
    assert_contract("result", run.case.run(&["result", &task_id]).json());
    assert_contract("failure", run.case.run(&["status", "absent"]).json());
}
