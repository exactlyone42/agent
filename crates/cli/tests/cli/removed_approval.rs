use crate::case::Case;
use crate::run_each::run_each;
use serde_json::json;

#[test]
fn removed_approval_commands_open_no_database() {
    let commands: [&[&str]; 3] = [
        &["approve", "missing", "1"],
        &["deny", "missing", "1"],
        &["approvals", "missing"],
    ];
    run_each(commands, |command| {
        let case = Case::new();
        let result = case.run(command);
        assert_eq!(result.code(), Some(1));
        assert_eq!(result.error_code(), "invalid_arguments");
        assert!(!case.state().exists());
    });
}

#[test]
fn removed_approval_fields_are_rejected() {
    run_each(["approval_mode", "allow_read", "allow_write"], |field| {
        let case = Case::new();
        let mut request = json!({
            "endpoint": "http://127.0.0.1:1/v1",
            "model": "fixture-model",
            "task": {"prompt": "work", "input": "unused", "output": "unused"}
        });
        let target = if field == "approval_mode" {
            &mut request
        } else {
            &mut request["task"]
        };
        target[field] = json!(true);
        let task = case.write_task(&request);
        let result = case.run(&["run", task.to_str().unwrap()]);
        assert_eq!(result.code(), Some(1));
        assert_eq!(result.error_code(), "task_file_invalid");
        assert!(!case.state().exists());
    });
}
