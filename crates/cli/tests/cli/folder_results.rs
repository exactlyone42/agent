use crate::folder_task::{FolderTask, edit, read, serve};
use crate::task_id_of::task_id_of;
use serde_json::json;
use std::path::Path;
use std::process::Command;

fn git_apply(folder: &Path, reverse: bool, patch: &str) {
    std::fs::write(folder.join("result.patch"), patch).unwrap();
    let mut command = Command::new("git");
    command
        .args(["-c", "core.autocrlf=false", "apply"])
        .args(reverse.then_some("--reverse"))
        .arg("result.patch")
        .current_dir(folder);
    let output = command.output().unwrap();
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{message}\n{patch}");
}

#[test]
fn result_shows_every_change_and_both_ways_back() {
    let middle = "same\n".repeat(20);
    let files = [
        (
            "plain.txt",
            format!("first\n{middle}last\n"),
            "first",
            "1st",
        ),
        ("no-final-newline.txt", "a\nb".to_owned(), "b", "c"),
        ("crlf.txt", "a\r\nb\r\n".to_owned(), "b\r\n", "c\r\n"),
        ("carriage-return.txt", "a\rb\nc\n".to_owned(), "c", "d\re"),
        ("ends-with-return.txt", "a\rb\r".to_owned(), "b", "c"),
        ("emptied.txt", "gone\n".to_owned(), "gone\n", ""),
        (
            "chinese.txt",
            "第一行\n@@ -1 +1 @@\n".to_owned(),
            "第一行",
            "首行",
        ),
    ];
    let listed: Vec<(&str, &str)> = files.iter().map(|file| (file.0, &*file.1)).collect();
    let task = FolderTask::new(&listed);
    let calls = files
        .iter()
        .flat_map(|(name, _, old, new)| [read(name), edit(name, old, new)])
        .chain([edit("plain.txt", "last", "end")])
        .collect();
    let run = task.run(calls);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    let id = task_id_of(&run.outcome.stderr);
    let result = task.case.run(&["result", &id]).json();
    let changes = result["files"].as_array().unwrap();
    assert_eq!(changes.len(), files.len(), "{result}");
    for (change, (name, before, old, new)) in changes.iter().zip(&files) {
        let after = before.replacen(old, new, 1).replace("last\n", "end\n");
        assert_eq!(task.read(name), after, "{name}");
        assert_eq!(change["path"], task.folder.join(name).to_str().unwrap());
        assert_eq!(change["change"], "edited");
        assert_eq!(change["changed_after_task"], false);
        let original = change["original_path"].as_str().unwrap();
        assert_eq!(
            std::fs::read_to_string(original).unwrap(),
            *before,
            "{name}"
        );
        let check = task.case.root().join(format!("check-{name}"));
        std::fs::create_dir(&check).unwrap();
        std::fs::write(check.join("file"), before).unwrap();
        let diff = change["diff"].as_str().unwrap();
        let patch = format!("diff --git a/file b/file\n--- a/file\n+++ b/file\n{diff}");
        git_apply(&check, false, &patch);
        assert_eq!(
            std::fs::read_to_string(check.join("file")).unwrap(),
            after,
            "{name}"
        );
        git_apply(&check, true, &patch);
        assert_eq!(
            std::fs::read_to_string(check.join("file")).unwrap(),
            *before,
            "{name}"
        );
    }
}

#[test]
fn result_separates_the_edits_around_a_change_made_by_someone_else() {
    let task = FolderTask::new(&[("a.txt", "one\n")]);
    let file = task.folder.join("a.txt");
    let calls = vec![
        read("a.txt"),
        edit("a.txt", "one", "two"),
        read("a.txt"),
        edit("a.txt", "three", "four"),
    ];
    let run = task.run_between(calls, move |answered| {
        if answered == 2 {
            std::fs::write(&file, "three\n").unwrap();
        }
    });
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    let id = task_id_of(&run.outcome.stderr);
    let files = task.case.run(&["result", &id]).json()["files"].clone();
    assert_eq!(files[0]["diff"], "@@ -1 +1 @@\n-one\n+two\n");
    assert_eq!(files[0]["changed_after_task"], true);
    assert_eq!(files[1]["diff"], "@@ -1 +1 @@\n-three\n+four\n");
    assert_eq!(files[1]["changed_after_task"], false);
    assert_eq!(files.as_array().unwrap().len(), 2);
}

#[test]
fn result_says_when_a_file_or_its_original_is_gone() {
    let task = FolderTask::new(&[("a.txt", "one\n")]);
    let run = task.run(vec![read("a.txt"), edit("a.txt", "one", "two")]);
    let id = task_id_of(&run.outcome.stderr);
    let result = || task.case.run(&["result", &id]).json()["files"][0].clone();
    task.write("a.txt", "changed later");
    assert_eq!(result()["changed_after_task"], true);
    std::fs::remove_file(task.folder.join("a.txt")).unwrap();
    assert_eq!(result()["changed_after_task"], true);
    std::fs::write(result()["original_path"].as_str().unwrap(), "damaged").unwrap();
    assert_eq!(result()["original_path"], json!(null));
    assert_eq!(result()["diff"], json!(null));
    assert_eq!(result()["change"], "edited");
}

#[test]
fn a_task_that_ends_between_tool_calls_has_no_closing_message() {
    let task = FolderTask::new(&[("a.txt", "one\n")]);
    let server = serve(vec![read("a.txt")], |_| {});
    let command = task.command(&server, &json!({"turns": 1}));
    let outcome = task.case.execute(command);
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    let result = task
        .case
        .run(&["result", &task_id_of(&outcome.stderr)])
        .json();
    assert_eq!(result["assistant_message"], json!(null));
}
