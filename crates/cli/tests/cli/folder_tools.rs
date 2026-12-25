use crate::folder_task::{Call, FolderTask, edit, read, replies, serve};
use crate::run_each::run_each;
use crate::stored_result::stored_result;
use crate::task_id_of::task_id_of;
use serde_json::json;

const REFUSED_PATH: &str = "not allowed";
const NOT_A_FILE: &str = "links are not followed";

fn list(path: &str) -> Call {
    ("list_files", json!({"path": path}))
}

#[test]
fn a_task_lists_reads_and_edits_files_in_its_folder() {
    let task = FolderTask::new(&[("a.txt", "one\ntwo\n"), ("notes/b.txt", "note")]);
    let run = task.run(vec![
        list("."),
        list("notes"),
        read("./a.txt"),
        edit("a.txt", "two", "2"),
        edit("a.txt", "one", "1"),
    ]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert_eq!(run.replies[0], "a.txt\nnotes/");
    assert_eq!(run.replies[1], "notes/b.txt");
    assert_eq!(run.replies[2], "one\ntwo\n");
    assert!(run.replies[3].contains("changed"), "{}", run.replies[3]);
    assert_eq!(task.read("a.txt"), "1\n2\n");
    let (status, _) = stored_result(&task.case, &task_id_of(&run.outcome.stderr));
    assert_eq!(status["state"], "needs_review");
    assert_eq!(status["artifact_created"], true);
}

#[test]
fn listing_without_naming_a_folder_is_refused_and_can_be_corrected() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let run = task.run(vec![("list_files", json!({})), list(".")]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert!(
        run.replies[0].contains("arguments are not allowed"),
        "{}",
        run.replies[0]
    );
    assert_eq!(run.replies[1], "a.txt");
}

#[test]
fn a_task_that_only_reads_its_folder_created_nothing() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let run = task.run(vec![read("a.txt")]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    let (status, _) = stored_result(&task.case, &task_id_of(&run.outcome.stderr));
    assert_eq!(status["artifact_created"], false);
}

#[test]
fn long_files_and_listings_are_read_in_parts() {
    let task = FolderTask::new(&[("long.txt", &"line\n".repeat(300))]);
    for index in 0..60 {
        task.write(&format!("many/file-number-{index:02}.txt"), "");
    }
    let calls = vec![
        read("long.txt"),
        ("read_file", json!({"path": "long.txt", "offset": 1020})),
        list("many"),
        ("list_files", json!({"path": "many", "offset": 1008})),
        ("read_file", json!({"path": "long.txt", "offset": 5000})),
    ];
    let server = serve(calls, |_| {});
    let outcome = task
        .case
        .execute(task.command(&server, &json!({"read_kib": 1})));
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let replies = replies(&server);
    assert!(
        replies[0].contains("the whole text has 1500 bytes"),
        "{}",
        replies[0]
    );
    assert_eq!(replies[1], "line\n".repeat(96));
    assert!(replies[2].starts_with("many/file-number-00.txt\n"));
    assert!(replies[2].contains("[cut here"), "{}", replies[2]);
    assert!(
        replies[3].ends_with("many/file-number-59.txt"),
        "{}",
        replies[3]
    );
    assert!(
        replies[4].contains("offset is past the end"),
        "{}",
        replies[4]
    );
}

#[test]
fn paths_that_leave_the_folder_are_refused() {
    let task = FolderTask::new(&[("notes/a.txt", "inside")]);
    let outside = task.case.root().join("outside.txt");
    std::fs::write(&outside, "SECRET").unwrap();
    let absolute = outside.to_str().unwrap().to_owned();
    run_each(
        [
            "../outside.txt",
            "notes/../../outside.txt",
            "notes/../notes/a.txt",
            absolute.as_str(),
        ],
        |path| {
            let run = task.run(vec![read(path), edit(path, "SECRET", "x"), list(path)]);
            assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
            assert_eq!(run.replies.len(), 3);
            for reply in &run.replies {
                assert!(reply.contains(REFUSED_PATH), "{reply}");
            }
        },
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "SECRET");
}

#[test]
fn things_that_are_not_text_files_are_refused() {
    let task = FolderTask::new(&[("notes/a.txt", "inside")]);
    std::fs::write(task.folder.join("binary"), [0xff, 0xfe]).unwrap();
    std::fs::write(task.folder.join("large"), "x".repeat(1024 * 1024 + 1)).unwrap();
    let run = task.run(vec![
        read("missing.txt"),
        read("notes"),
        read("."),
        list("notes/a.txt"),
        read("binary"),
        read("large"),
    ]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    for reply in &run.replies[..3] {
        assert!(reply.contains(NOT_A_FILE), "{reply}");
    }
    assert!(
        run.replies[3].contains("must name a folder"),
        "{}",
        run.replies[3]
    );
    assert!(run.replies[4].contains("UTF-8"), "{}", run.replies[4]);
    assert!(run.replies[5].contains("size limit"), "{}", run.replies[5]);
}

#[test]
fn an_edit_needs_a_fresh_read_and_one_matching_place() {
    let task = FolderTask::new(&[("a.txt", "aaa b"), ("empty.txt", "")]);
    let run = task.run(vec![
        edit("a.txt", "b", "c"),
        read("a.txt"),
        edit("a.txt", "missing", "c"),
        edit("a.txt", "aa", "c"),
        edit("a.txt", "", "c"),
        edit("a.txt", "b", &"x".repeat(60 * 1024)),
        read("empty.txt"),
        edit("empty.txt", "", "first"),
    ]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert!(
        run.replies[0].contains("read_file before"),
        "{}",
        run.replies[0]
    );
    for reply in &run.replies[2..5] {
        assert!(reply.contains("exactly one place"), "{reply}");
    }
    assert_eq!(task.read("a.txt").len(), 4 + 60 * 1024);
    assert_eq!(task.read("empty.txt"), "first");
}

#[test]
fn an_edit_that_would_pass_the_size_limit_changes_nothing() {
    let content = format!("{}b", "a".repeat(1024 * 1024 - 1));
    let task = FolderTask::new(&[("a.txt", &content)]);
    let run = task.run(vec![
        read("a.txt"),
        edit("a.txt", "b", "bb"),
        edit("a.txt", "b", "c"),
    ]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert!(run.replies[1].contains("size limit"), "{}", run.replies[1]);
    assert!(task.read("a.txt") == content.replace('b', "c"));
}

#[test]
fn a_file_changed_after_the_read_is_left_alone() {
    let task = FolderTask::new(&[("a.txt", "one\n")]);
    let file = task.folder.join("a.txt");
    let run = task.run_between(
        vec![read("a.txt"), edit("a.txt", "one", "1")],
        move |answered| {
            if answered == 1 {
                std::fs::write(&file, "one\nkeep me\n").unwrap();
            }
        },
    );
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert!(
        run.replies[1].contains("changed after"),
        "{}",
        run.replies[1]
    );
    assert_eq!(task.read("a.txt"), "one\nkeep me\n");
    let id = task_id_of(&run.outcome.stderr);
    assert_eq!(task.case.run(&["result", &id]).json()["files"], json!([]));
}

#[test]
fn folder_tools_outside_allowed_tools_do_not_run() {
    let task = FolderTask::new(&[("a.txt", "SECRET")]);
    let server = serve(vec![read("a.txt")], |_| {});
    let request = task.case.write_task(&json!({
        "endpoint": server.endpoint(),
        "model": "fixture-model",
        "task": {"prompt": "work", "folder": "project", "allowed_tools": ["list_files"]}
    }));
    let outcome = task.case.run(&["run", request.to_str().unwrap()]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    assert!(outcome.stderr.contains("read_file"), "{}", outcome.stderr);
    let replies = replies(&server);
    assert!(replies[0].contains("allowed_tools"), "{}", replies[0]);
}
