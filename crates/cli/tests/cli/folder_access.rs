use crate::folder_task::{FolderTask, edit, read};
use crate::run_each::run_each;
use crate::set_access_rules::set_access_rules;
use crate::set_mode::set_mode;
use std::os::unix::fs::{MetadataExt, chown};
use std::path::Path;
use std::process::Command;

fn output_of(command: &mut Command) -> String {
    let output = command.output().expect("run a system tool");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("text")
}

fn rules_of(path: &Path) -> String {
    output_of(
        Command::new("getfacl")
            .args(["--absolute-names", "--numeric"])
            .arg(path),
    )
}

fn edit_once(task: &FolderTask) {
    let run = task.run(vec![read("a.txt"), edit("a.txt", "one", "two")]);
    assert_eq!(run.outcome.code(), Some(2), "{}", run.outcome.stderr);
    assert_eq!(task.read("a.txt"), "two", "{}", run.replies[1]);
}

#[test]
fn an_edit_keeps_the_group() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let path = task.folder.join("a.txt");
    let own = std::fs::metadata(&path).unwrap().gid();
    let groups = output_of(Command::new("id").arg("-G"));
    let other = groups
        .split_whitespace()
        .map(|group| group.parse().unwrap())
        .find(|group| *group != own)
        .expect("this test needs an account with two groups");
    chown(&path, None, Some(other)).unwrap();
    edit_once(&task);
    assert_eq!(std::fs::metadata(&path).unwrap().gid(), other);
}

#[test]
fn an_edit_keeps_the_rules_for_single_users() {
    run_each(["on the file", "on the folder"], |place| {
        let task = FolderTask::new(&[("a.txt", "one")]);
        let path = task.folder.join("a.txt");
        match place {
            "on the file" => set_access_rules(&path, &["--modify", "user:1:rw,group::---"]),
            _ => set_access_rules(&task.folder, &["--default", "--modify", "user:1:rw"]),
        }
        let before = rules_of(&path);
        assert_eq!(before.contains("user:1:rw-"), place == "on the file");
        edit_once(&task);
        assert_eq!(rules_of(&path), before);
    });
}

#[test]
fn an_edited_program_no_longer_runs_as_its_owner() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let path = task.folder.join("a.txt");
    set_mode(&path, 0o4755);
    edit_once(&task);
    assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o7777, 0o755);
}
