use crate::folder_task::{FolderTask, edit, read};
use crate::make_fifo::make_fifo;
use crate::set_mode::set_mode;
use serde_json::json;
use std::os::unix::fs::{PermissionsExt, symlink};

const NOT_A_FILE: &str = "links are not followed";

#[test]
fn links_and_special_files_are_neither_followed_nor_listed() {
    let task = FolderTask::new(&[("notes/a.txt", "inside")]);
    let outside = task.case.root().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("a.txt"), "SECRET").unwrap();
    symlink(outside.join("a.txt"), task.folder.join("file-link")).unwrap();
    symlink(&outside, task.folder.join("folder-link")).unwrap();
    symlink("notes", task.folder.join("inner-link")).unwrap();
    symlink("notes/a.txt", task.folder.join("inner-file-link")).unwrap();
    make_fifo(&task.folder.join("pipe"));
    task.write("bad\nname", "");
    let run = task.run(vec![
        ("list_files", json!({"path": "."})),
        read("file-link"),
        read("folder-link/a.txt"),
        read("inner-link/a.txt"),
        read("inner-file-link"),
        read("pipe"),
        edit("file-link", "SECRET", "x"),
        edit("folder-link/a.txt", "SECRET", "x"),
        ("list_files", json!({"path": "folder-link"})),
    ]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert!(
        run.replies[0].starts_with("notes/\n["),
        "{}",
        run.replies[0]
    );
    assert!(run.replies[0].contains("6 more"), "{}", run.replies[0]);
    for reply in &run.replies[1..8] {
        assert!(reply.contains(NOT_A_FILE), "{reply}");
    }
    assert!(
        run.replies[8].contains("must name a folder"),
        "{}",
        run.replies[8]
    );
    let kept = std::fs::read_to_string(outside.join("a.txt")).unwrap();
    assert_eq!(kept, "SECRET");
}

#[test]
fn a_folder_that_becomes_a_link_after_the_read_is_not_written() {
    let task = FolderTask::new(&[("notes/a.txt", "one")]);
    let outside = task.case.root().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("a.txt"), "one").unwrap();
    let (notes, target) = (task.folder.join("notes"), outside.clone());
    let calls = vec![read("notes/a.txt"), edit("notes/a.txt", "one", "two")];
    let run = task.run_between(calls, move |answered| {
        if answered == 1 {
            std::fs::rename(&notes, notes.with_file_name("moved")).unwrap();
            symlink(&target, &notes).unwrap();
        }
    });
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert!(run.replies[1].contains(NOT_A_FILE), "{}", run.replies[1]);
    assert_eq!(
        std::fs::read_to_string(outside.join("a.txt")).unwrap(),
        "one"
    );
    assert_eq!(task.read("moved/a.txt"), "one");
}

#[test]
fn a_task_folder_that_is_a_link_is_rejected() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let moved = task.case.root().join("moved");
    std::fs::rename(&task.folder, &moved).unwrap();
    symlink(&moved, &task.folder).unwrap();
    let run = task.run(vec![read("a.txt")]);
    assert_eq!(run.outcome.code(), Some(1), "{}", run.outcome.stdout);
    assert_eq!(run.outcome.error_code(), "folder_rejected");
    assert!(run.replies.is_empty());
}

#[test]
fn an_edit_keeps_the_mode_and_leaves_read_only_files_alone() {
    let task = FolderTask::new(&[("run.sh", "one"), ("locked.txt", "one")]);
    set_mode(&task.folder.join("run.sh"), 0o751);
    set_mode(&task.folder.join("locked.txt"), 0o444);
    let run = task.run(vec![
        read("run.sh"),
        edit("run.sh", "one", "two"),
        read("locked.txt"),
        edit("locked.txt", "one", "two"),
    ]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert_eq!(task.read("run.sh"), "two");
    let mode = std::fs::metadata(task.folder.join("run.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o7777, 0o751);
    assert!(run.replies[3].contains("read-only"), "{}", run.replies[3]);
    assert_eq!(task.read("locked.txt"), "one");
}
