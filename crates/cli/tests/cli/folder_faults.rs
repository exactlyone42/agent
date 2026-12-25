use crate::await_flag::await_flag;
use crate::compile_fixture::compile_fixture;
use crate::fake_server::FakeServer;
use crate::folder_task::{Call, FolderTask, edit, read, replies, serve};
use crate::held_task::WAIT;
use crate::run_each::run_each;
use crate::set_access_rules::set_access_rules;
use crate::set_mode::set_mode;
use crate::sync_pipes::SyncPipes;
use crate::task_id_of::task_id_of;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn one_edit() -> Vec<Call> {
    vec![read("a.txt"), edit("a.txt", "one", "two")]
}

fn names_in(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

fn folder_as_prefix(folder: &Path) -> String {
    format!("{}/", folder.to_str().unwrap())
}

#[test]
fn a_folder_replaced_by_a_link_just_before_it_is_opened_is_rejected() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let outside = task.case.root().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("a.txt"), "SECRET").unwrap();
    let server = serve(one_edit(), |_| {});
    let mut command = task.command(&server, &json!({}));
    command
        .env("LD_PRELOAD", compile_fixture(task.case.root()))
        .env("AGENT_TEST_REPLACE_INPUT", &task.folder)
        .env("AGENT_TEST_ORIGINAL_INPUT", task.case.root().join("moved"))
        .env("AGENT_TEST_REPLACEMENT_KIND", "symlink")
        .env("AGENT_TEST_REPLACEMENT_FILE", &outside);
    let outcome = task.case.execute(command);
    assert!(task.folder.is_symlink(), "the folder was not replaced");
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    assert_eq!(outcome.error_code(), "folder_rejected");
    assert_eq!(server.requests().len(), 0);
}

#[test]
fn a_full_disk_leaves_the_file_as_it_was() {
    run_each(["original", "file"], |full| {
        let task = FolderTask::new(&[("a.txt", "one")]);
        let place = match full {
            "original" => task.case.state().join("originals"),
            _ => task.folder.clone(),
        };
        let server = serve(one_edit(), |_| {});
        let mut command = task.command(&server, &json!({}));
        command
            .env("LD_PRELOAD", compile_fixture(task.case.root()))
            .env("AGENT_TEST_DISK_FULL", folder_as_prefix(&place));
        let outcome = task.case.execute(command);
        assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
        let reply = &replies(&server)[1];
        assert!(reply.contains("was not changed"), "{reply}");
        assert!(reply.contains("No space left on device"), "{reply}");
        assert_eq!(task.read("a.txt"), "one");
        assert_eq!(names_in(&task.folder), ["a.txt"]);
        let id = task_id_of(&outcome.stderr);
        let result = task.case.run(&["result", &id]).json();
        assert_eq!(result["files"], json!([]));
    });
}

fn killed_at_sync(task: &FolderTask, place: &str) -> Value {
    let library = compile_fixture(task.case.root());
    let server = serve(one_edit(), |_| {});
    let mut command = task.command(&server, &json!({}));
    let mut sync = SyncPipes::attach(&mut command, &library, Path::new(place));
    let mut running = task.case.spawn(command);
    assert!(sync.reached(&mut running), "the edit was not reached");
    let id = task_id_of(&running.stderr_line(WAIT).unwrap());
    running.kill();
    let outcome = task.case.run(&["resume", &id]);
    assert_eq!(outcome.error_code(), "outcome_unknown");
    task.case.run(&["result", &id]).json()
}

#[test]
fn an_edit_killed_before_the_file_is_replaced_changes_nothing() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let result = killed_at_sync(&task, &folder_as_prefix(&task.folder));
    assert_eq!(result["files"], json!([]), "{result}");
    assert_eq!(result["state"], "outcome_unknown");
    assert_eq!(task.read("a.txt"), "one");
    assert_eq!(names_in(&task.folder), ["a.txt"]);
}

#[test]
fn an_edit_killed_after_the_file_is_replaced_can_be_put_back() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let result = killed_at_sync(&task, task.folder.to_str().unwrap());
    let change = &result["files"][0];
    let path = task.folder.join("a.txt");
    assert_eq!(change["path"], path.to_str().unwrap(), "{result}");
    assert_eq!(change["change"], "unconfirmed");
    assert_eq!(change["diff"], json!(null));
    assert_eq!(change["changed_after_task"], json!(null));
    assert_eq!(task.read("a.txt"), "two");
    let original = change["original_path"].as_str().unwrap();
    assert_eq!(std::fs::read_to_string(original).unwrap(), "one");
}

#[test]
fn an_edit_that_may_not_survive_a_power_failure_stops_the_task() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let server = serve(one_edit(), |_| {});
    let mut command = task.command(&server, &json!({}));
    command
        .env("LD_PRELOAD", compile_fixture(task.case.root()))
        .env("AGENT_TEST_FAIL_SYNC", &task.folder);
    let outcome = task.case.execute(command);
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    assert_eq!(server.requests().len(), 2, "the task went on");
    let id = task_id_of(&outcome.stderr);
    let result = task.case.run(&["result", &id]).json();
    assert_eq!(result["state"], "outcome_unknown");
    assert_eq!(result["files"][0]["change"], "unconfirmed", "{result}");
    assert_eq!(task.read("a.txt"), "two");
}

#[test]
fn an_edit_is_refused_when_its_folder_or_its_access_changes_meanwhile() {
    run_each(["folder", "permissions", "rules"], |changed| {
        let task = FolderTask::new(&[("sub/a.txt", "one")]);
        let library = compile_fixture(task.case.root());
        let server = serve(
            vec![read("sub/a.txt"), edit("sub/a.txt", "one", "two")],
            |_| {},
        );
        let mut command = task.command(&server, &json!({}));
        let folder = task.folder.join("sub");
        let copies = folder_as_prefix(&folder);
        let mut sync = SyncPipes::attach(&mut command, &library, Path::new(&copies));
        let mut running = task.case.spawn(command);
        assert!(sync.reached(&mut running), "the edit was not reached");
        let moved = task.case.root().join("moved");
        match changed {
            "folder" => {
                std::fs::rename(&folder, &moved).unwrap();
                task.write("sub/a.txt", "one");
            }
            "rules" => set_access_rules(&folder.join("a.txt"), &["--modify", "user:1:r"]),
            _ => set_mode(&folder.join("a.txt"), 0o444),
        }
        sync.release();
        let outcome = running.finish();
        assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
        let reply = &replies(&server)[1];
        assert!(reply.contains("changed after"), "{reply}");
        assert_eq!(task.read("sub/a.txt"), "one");
        assert_eq!(names_in(&folder), ["a.txt"]);
        if changed == "folder" {
            assert_eq!(names_in(&moved), ["a.txt"]);
            assert_eq!(std::fs::read_to_string(moved.join("a.txt")).unwrap(), "one");
        }
    });
}

#[test]
fn an_edit_checks_once_more_just_before_the_file_is_replaced() {
    run_each(
        [("changed", Some(2), "mine"), ("stopped", Some(130), "one")],
        |(event, code, kept)| {
            let task = FolderTask::new(&[("a.txt", "one")]);
            let library = compile_fixture(task.case.root());
            let server = serve(one_edit(), |_| {});
            let mut command = task.command(&server, &json!({}));
            let copies = folder_as_prefix(&task.folder);
            let mut sync = SyncPipes::attach(&mut command, &library, Path::new(&copies));
            let mut running = task.case.spawn(command);
            assert!(sync.reached(&mut running), "the edit was not reached");
            match event {
                "changed" => task.write("a.txt", "mine"),
                _ => {
                    running.signal(libc::SIGINT);
                    assert!(!running.wait_for(Duration::from_millis(200)));
                }
            }
            sync.release();
            let outcome = running.finish();
            assert_eq!(outcome.code(), code, "{}", outcome.stderr);
            assert_eq!(task.read("a.txt"), kept);
            assert_eq!(names_in(&task.folder), ["a.txt"]);
        },
    );
}

fn killed_after_an_edit(task: &FolderTask) -> (FakeServer, String) {
    let reached = Arc::new(AtomicBool::default());
    let released = Arc::new(AtomicBool::default());
    let (waiting, gate) = (reached.clone(), released.clone());
    let calls = one_edit()
        .into_iter()
        .chain([edit("a.txt", "two", "three")])
        .collect();
    let server = serve(calls, move |answered| {
        if answered == 2 && !waiting.swap(true, Ordering::SeqCst) {
            await_flag(&gate, WAIT);
        }
    });
    let running = task.case.spawn(task.command(&server, &json!({})));
    assert!(await_flag(&reached, WAIT), "the edit was not answered");
    let id = task_id_of(&running.stderr_line(WAIT).unwrap());
    running.kill();
    released.store(true, Ordering::SeqCst);
    assert_eq!(task.read("a.txt"), "two");
    (server, id)
}

#[test]
fn a_resumed_task_edits_what_it_read_before_without_reading_again() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let (server, id) = killed_after_an_edit(&task);
    let outcome = task.case.run(&["resume", &id]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    assert_eq!(task.read("a.txt"), "three", "{:?}", replies(&server));
    let files = task.case.run(&["result", &id]).json()["files"].clone();
    let no_end = "\\ No newline at end of file\n";
    let diff = format!("@@ -1 +1 @@\n-one\n{no_end}+three\n{no_end}");
    assert_eq!(files[0]["diff"], diff);
    assert_eq!(files.as_array().unwrap().len(), 1);
    let original = files[0]["original_path"].as_str().unwrap();
    assert_eq!(std::fs::read_to_string(original).unwrap(), "one");
}

#[test]
fn a_task_does_not_resume_over_files_that_someone_else_changed() {
    let task = FolderTask::new(&[("a.txt", "one")]);
    let (_server, id) = killed_after_an_edit(&task);
    let refused = |code: &str| {
        let outcome = task.case.run(&["resume", &id]);
        assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
        assert_eq!(outcome.error_code(), code, "{}", outcome.stderr);
    };
    task.write("a.txt", "mine");
    refused("task_files_changed");
    let moved = task.folder.with_file_name("moved");
    std::fs::rename(&task.folder, &moved).unwrap();
    refused("folder_rejected");
    std::os::unix::fs::symlink(&moved, &task.folder).unwrap();
    refused("folder_rejected");
    std::fs::remove_file(&task.folder).unwrap();
    std::fs::rename(&moved, &task.folder).unwrap();
    task.write("a.txt", "two");
    assert_eq!(task.case.run(&["resume", &id]).code(), Some(2));
    assert_eq!(task.read("a.txt"), "three");
}
