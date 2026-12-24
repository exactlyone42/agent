use crate::case::Case;
use crate::folder_task::{FolderTask, edit, read, replies, serve};
use crate::run_each::run_each;
use crate::task_id_of::task_id_of;
use serde_json::{Value, json};

fn rejected(case: &Case, task: &Value) -> String {
    let server = serve(Vec::new(), |_| {});
    let path = case.write_task(&json!({
        "endpoint": server.endpoint(),
        "model": "fixture-model",
        "task": task
    }));
    let outcome = case.run(&["run", path.to_str().unwrap()]);
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    assert_eq!(server.requests().len(), 0);
    outcome.error_code()
}

#[test]
fn a_folder_that_is_missing_or_holds_private_files_is_rejected() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    assert_eq!(task.run(Vec::new()).outcome.code(), Some(2));
    std::fs::create_dir(task.case.state().join("inside")).unwrap();
    run_each(
        [
            "missing",
            "project/a.txt",
            ".",
            "/",
            "project/..",
            "state",
            "state/inside",
        ],
        |folder| {
            let request =
                json!({"prompt": "work", "folder": folder, "allowed_tools": ["read_file"]});
            assert_eq!(rejected(&task.case, &request), "folder_rejected");
        },
    );
}

#[test]
fn a_folder_that_holds_only_the_task_file_or_only_the_state_is_rejected() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let server = serve(Vec::new(), |_| {});
    let request = json!({
        "endpoint": server.endpoint(),
        "model": "fixture-model",
        "task": {"prompt": "work", "folder": "project", "allowed_tools": ["read_file"]}
    });
    task.write("task.json", &request.to_string());
    let outside = task.case.write_task(&request);
    let attempts = [
        (task.folder.join("task.json"), task.case.state()),
        (outside, task.folder.join("state")),
    ];
    run_each(&attempts, |(file, state)| {
        let mut command = task.case.cli(&["run", file.to_str().unwrap()]);
        command.env("AGENT_STATE_DIR", state);
        let outcome = task.case.execute(command);
        assert_eq!(outcome.error_code(), "folder_rejected");
        assert_eq!(server.requests().len(), 0);
    });
}

#[test]
fn tools_and_paths_that_do_not_belong_together_are_rejected() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let requests = [
        json!({"folder": "project", "allowed_tools": ["read_input"]}),
        json!({"folder": "project", "allowed_tools": ["write_output"]}),
        json!({"output": "out.txt", "allowed_tools": ["list_files"]}),
        json!({"output": "out.txt", "allowed_tools": ["read_file"]}),
        json!({"output": "out.txt", "allowed_tools": ["edit_file"]}),
        json!({"input": "in.txt", "allowed_tools": []}),
        json!({"folder": "project", "expected": "text", "allowed_tools": ["read_file"]}),
        json!({"folder": "project", "output": "out.txt", "allowed_tools": ["edit_file"]}),
        json!({"folder": "project", "input": "project/a.txt", "allowed_tools": ["edit_file"]}),
    ];
    run_each(&requests, |request| {
        let mut request = request.clone();
        request["prompt"] = json!("work");
        assert_eq!(rejected(&task.case, &request), "task_content_invalid");
    });
}

#[test]
fn a_task_can_read_its_source_and_edit_its_folder() {
    run_each(["in.txt", "other/../project/a.txt"], |input| {
        let task = FolderTask::new(&[("a.txt", "one")]);
        std::fs::create_dir(task.case.root().join("other")).unwrap();
        std::fs::write(task.case.root().join("in.txt"), "one").unwrap();
        let server = serve(
            vec![
                read("a.txt"),
                edit("a.txt", "one", "two"),
                ("read_input", json!({})),
                edit("a.txt", "two", "three"),
            ],
            |_| {},
        );
        let path = task.case.write_task(&json!({
            "endpoint": server.endpoint(),
            "model": "fixture-model",
            "task": {
                "prompt": "work",
                "input": input,
                "folder": "project",
                "allowed_tools": ["read_input", "read_file", "edit_file"]
            }
        }));
        let outcome = task.case.run(&["run", path.to_str().unwrap()]);
        assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
        assert_eq!(replies(&server)[2], "one");
        assert_eq!(task.read("a.txt"), "three");
        let id = task_id_of(&outcome.stderr);
        let result = task.case.run(&["result", &id]).json();
        let files = result["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{result}");
        let original = files[0]["original_path"].as_str().unwrap();
        assert_eq!(std::fs::read_to_string(original).unwrap(), "one");
    });
}
