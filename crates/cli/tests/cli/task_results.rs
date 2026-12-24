use crate::case::Case;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::file_task_run::FileTaskRun;
use crate::output_only_task::output_only_task;
use crate::run_each::run_each;
use crate::task_id_of::task_id_of;
use crate::text_message::text_message;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

fn written(content: &'static str) -> (Case, String) {
    let case = Case::new();
    let server = FakeServer::start(move |index, _, stream| {
        let reply = match index {
            1 => completion(
                tool_call_message("write", "write_output", &json!({"content": content})),
                "tool_calls",
            ),
            _ => completion(text_message("done"), "stop"),
        };
        write_json(stream, &reply);
    });
    let task = output_only_task(&case, &server);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let task_id = task_id_of(&outcome.stderr);
    (case, task_id)
}

fn result_of(case: &Case, task_id: &str) -> Value {
    let result = case.run(&["result", task_id]);
    assert_eq!(result.code(), Some(0), "{}", result.stderr);
    result.json()
}

fn rebuilt(folder: &Path, diff: &str) -> Vec<u8> {
    let names = if diff.is_empty() {
        ""
    } else {
        "--- /dev/null\n+++ b/rebuilt\n"
    };
    let patch = format!("diff --git a/rebuilt b/rebuilt\nnew file mode 100644\n{names}{diff}");
    std::fs::write(folder.join("result.patch"), patch).expect("patch file");
    let applied = Command::new("git")
        .args(["-c", "core.autocrlf=false", "apply", "result.patch"])
        .current_dir(folder)
        .output()
        .expect("run git");
    let message = String::from_utf8_lossy(&applied.stderr);
    assert!(applied.status.success(), "{message}\n{diff}");
    std::fs::read(folder.join("rebuilt")).expect("rebuilt file")
}

#[test]
fn the_diff_rebuilds_the_file_on_disk_byte_for_byte() {
    let contents = [
        "one line without an ending",
        "one line\n",
        "first\n\nthird\n",
        "windows\r\nlines\r\n",
        "中文內容\n第二行",
        "+plus\n-minus\n@@ marks\n",
        "\n",
        "",
    ];
    run_each(contents, |content| {
        let (case, task_id) = written(content);
        let result = result_of(&case, &task_id);
        let file = &result["files"][0];
        let output = case.root().join("output.txt");
        let on_disk = std::fs::read(&output).expect("artifact");
        assert_eq!(on_disk, content.as_bytes());
        let diff = file["diff"].as_str().expect("diff");
        assert_eq!(rebuilt(case.root(), diff), on_disk);
        assert_eq!(file["change"], "created");
        assert_eq!(file["changed_after_task"], false);
        let folder = case.root().canonicalize().expect("workspace");
        let path = folder.join("output.txt");
        assert_eq!(file["path"], path.to_str().expect("artifact path"));
        assert_eq!(result["verification"], "awaiting_review");
    });
}

#[test]
fn a_file_changed_after_the_task_is_marked_and_the_diff_stays() {
    run_each(["edited", "longer", "deleted", "folder"], |change| {
        let (case, task_id) = written("first\nsecond\n");
        let before = result_of(&case, &task_id);
        let output = case.root().join("output.txt");
        std::fs::remove_file(&output).expect("remove artifact");
        match change {
            "edited" => std::fs::write(&output, "first\nSECOND\n").expect("edit"),
            "longer" => std::fs::write(&output, "first\nsecond\nthird\n").expect("edit"),
            "folder" => std::fs::create_dir(&output).expect("folder"),
            _ => {}
        }
        let mut after = result_of(&case, &task_id);
        let marked = after["files"][0]["changed_after_task"].take();
        assert_eq!(marked, true);
        after["files"][0]["changed_after_task"] = false.into();
        assert_eq!(after, before);
    });
}

#[cfg(unix)]
#[test]
fn a_file_replaced_by_a_link_to_the_same_content_is_marked() {
    let (case, task_id) = written("first\nsecond\n");
    let output = case.root().join("output.txt");
    let moved = case.root().join("moved.txt");
    std::fs::rename(&output, &moved).expect("move artifact");
    std::os::unix::fs::symlink(&moved, &output).expect("link");
    let result = result_of(&case, &task_id);
    assert_eq!(result["files"][0]["changed_after_task"], true);
}

#[test]
fn verification_and_files_follow_what_the_task_reached() {
    let cases = [
        ("correct", 0, "verified", Some("created")),
        ("review", 2, "awaiting_review", Some("created")),
        ("wrong", 1, "failed", Some("created")),
        ("denied", 1, "not_run", None),
        ("existing", 1, "not_run", None),
        ("write_failed", 1, "not_run", Some("unconfirmed")),
        ("receipt_failed", 1, "not_run", Some("created")),
    ];
    let supported = |name: &str| cfg!(target_os = "linux") || name != "write_failed";
    let cases = cases.into_iter().filter(|(name, ..)| supported(name));
    run_each(cases, |(name, exit_code, verification, change)| {
        let run = FileTaskRun::new(name, exit_code);
        let (outcome, _) = run.execute();
        assert_eq!(outcome.code(), Some(exit_code), "{}", outcome.stderr);
        let result = result_of(&run.case, &task_id_of(&outcome.stderr));
        assert_eq!(result["verification"], verification);
        let files = result["files"].as_array().expect("files");
        let changes: Vec<&Value> = files.iter().map(|file| &file["change"]).collect();
        assert_eq!(changes, Vec::from_iter(change));
        for file in files.iter().filter(|file| file["change"] == "unconfirmed") {
            assert_eq!(file["diff"], Value::Null);
            assert_eq!(file["changed_after_task"], Value::Null);
        }
    });
}
