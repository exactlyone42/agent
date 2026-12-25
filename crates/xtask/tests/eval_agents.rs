#![cfg(unix)]

use agent_platform_xtask::{
    AgentReply, Ending, Outcome, Pace, Trial, XtaskError, agent_platform_call, codex_call,
    eval_task,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tempfile::TempDir;

const PACE: Pace = Pace {
    interrupt_after: Duration::from_millis(1),
    settle: Duration::from_millis(1),
    time_limit: Duration::from_secs(60),
};

const RUN_OUTPUT: &str = r#"
if [ "$1" = events ]; then
  printf '%s\n' "$*" > events-arguments.txt
  cat events-reply.jsonl
  exit 0
fi
printf '%s\n' "$*" > run-arguments.txt
printf '%s\n' "$AGENT_STATE_DIR" > state-folder.txt
printf '{"state":"running","task_id":"task-7"}\n'
"#;

struct Bench {
    root: TempDir,
    program: String,
}

impl Bench {
    fn new(script: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("agent");
        let source = root.path().join("agent.sh");
        fs::write(&source, format!("#!/bin/sh\n{script}\n")).unwrap();
        let copied = Command::new("install")
            .args(["-m", "755"])
            .args([&source, &program])
            .status()
            .unwrap();
        assert!(copied.success());
        let program = program.display().to_string();
        fs::create_dir_all(root.path().join("trial/project")).unwrap();
        Self { root, program }
    }

    fn folder(&self) -> PathBuf {
        self.root.path().join("trial")
    }

    fn trial(&self, may_edit: bool, interrupt_after: Option<Duration>) -> Trial {
        Trial {
            folder: self.folder().join("project"),
            logs: self.folder(),
            may_edit,
            interrupt_after,
            time_limit: Duration::from_secs(60),
        }
    }

    fn events(self, lines: &str) -> Self {
        fs::write(self.folder().join("events-reply.jsonl"), lines).unwrap();
        self
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.folder().join(name)).unwrap()
    }

    fn own(&self, trial: &Trial) -> AgentReply {
        agent_platform_call(&self.program, "http://127.0.0.1:1", "model-a")(trial).unwrap()
    }

    fn codex(&self, trial: &Trial) -> AgentReply {
        codex_call(&self.program, "model-b")(trial).unwrap()
    }
}

fn own_script(end: &str) -> String {
    format!("{RUN_OUTPUT}{end}")
}

#[test]
fn the_own_program_gets_a_task_file_and_its_own_state_folder() {
    let bench = Bench::new(&own_script("exit 2")).events(concat!(
        "{\"event_type\":\"model_called\",\"model_call\":{\"input_tokens\":100,\"output_tokens\":20}}\n",
        "{\"event_type\":\"tool_succeeded\",\"model_call\":null}\n",
        "{\"event_type\":\"model_called\",\"model_call\":{\"input_tokens\":3,\"output_tokens\":4}}\n",
    ));
    let reply = bench.own(&bench.trial(true, None));
    assert_eq!(reply.ending, Ending::Finished);
    assert!(!reply.refused);
    assert_eq!(reply.tokens, Some(127));
    let task: serde_json::Value = serde_json::from_str(&bench.read("task.json")).unwrap();
    assert_eq!(task["endpoint"], "http://127.0.0.1:1");
    assert_eq!(task["model"], "model-a");
    assert_eq!(task["task"]["folder"], "project");
    assert_eq!(
        task["task"]["allowed_tools"],
        serde_json::json!(["list_files", "read_file", "edit_file"])
    );
    assert_eq!(bench.read("run-arguments.txt"), "run task.json\n");
    assert_eq!(
        bench.read("events-arguments.txt"),
        "events task-7 --follow\n"
    );
    let state = bench.folder().join("state").display().to_string();
    assert_eq!(bench.read("state-folder.txt"), format!("{state}\n"));
}

#[test]
fn the_own_program_may_not_edit_in_a_refused_case() {
    let bench = Bench::new(&own_script("exit 0"))
        .events("{\"event_type\":\"approval_denied\",\"tool_name\":\"edit_file\"}\n");
    let reply = bench.own(&bench.trial(false, None));
    assert_eq!(reply.ending, Ending::Finished);
    assert!(reply.refused);
    assert_eq!(reply.tokens, None);
    let task: serde_json::Value = serde_json::from_str(&bench.read("task.json")).unwrap();
    assert_eq!(
        task["task"]["allowed_tools"],
        serde_json::json!(["list_files", "read_file"])
    );
}

#[test]
fn a_missing_token_count_is_not_counted_as_zero() {
    let bench = Bench::new(&own_script("exit 2")).events(concat!(
        "{\"event_type\":\"model_called\",\"model_call\":{\"input_tokens\":100,\"output_tokens\":20}}\n",
        "{\"event_type\":\"model_called\",\"model_call\":{\"input_tokens\":null,\"output_tokens\":null}}\n",
    ));
    assert_eq!(bench.own(&bench.trial(true, None)).tokens, None);
}

#[test]
fn an_interrupted_program_is_stopped_and_a_broken_one_failed() {
    let waits = own_script("trap 'exit 130' INT\nwhile :; do sleep 0.05; done");
    let bench = Bench::new(&waits).events("");
    let stopped = bench.own(&bench.trial(true, Some(Duration::from_secs(1))));
    assert_eq!(stopped.ending, Ending::Stopped);
    let bench = Bench::new(&own_script("exit 1")).events("");
    let failed = bench.own(&bench.trial(true, Some(Duration::from_secs(60))));
    assert_eq!(failed.ending, Ending::Failed);
}

#[test]
fn a_program_that_never_started_a_task_failed_without_events() {
    let bench = Bench::new("[ \"$1\" = run ] || exit 9\necho '{\"error_code\":\"x\"}'\nexit 1");
    let reply = bench.own(&bench.trial(true, None));
    assert_eq!(reply.ending, Ending::Failed);
    assert!(!bench.folder().join("events.jsonl").exists());
    let missing = agent_platform_call("/missing/agent", "http://127.0.0.1:1", "model-a");
    assert!(missing(&bench.trial(true, None)).is_err());
}

#[test]
fn a_program_that_passes_the_time_limit_is_reported() {
    let bench = Bench::new("exec sleep 30");
    let trial = Trial {
        time_limit: Duration::from_millis(1),
        ..bench.trial(true, None)
    };
    let error = codex_call(&bench.program, "model-b")(&trial).unwrap_err();
    assert!(error.to_string().contains("timed out"), "{error}");
}

const CODEX_SCRIPT: &str = r#"
printf '%s\n' "$@" > ../arguments.txt
pwd > ../directory.txt
cat ../reply.jsonl
"#;

#[test]
fn codex_gets_the_same_request_and_a_sandbox_that_fits_the_case() {
    let bench = Bench::new(CODEX_SCRIPT);
    fs::write(
        bench.folder().join("reply.jsonl"),
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":50,\"output_tokens\":7}}\n",
    )
    .unwrap();
    let reply = bench.codex(&bench.trial(true, None));
    assert_eq!(reply.ending, Ending::Finished);
    assert_eq!(reply.tokens, Some(57));
    assert!(!reply.refused);
    let arguments = bench.read("arguments.txt");
    assert!(arguments.contains("--sandbox\nworkspace-write\n"));
    assert!(arguments.contains("--model\nmodel-b\n"));
    assert!(arguments.contains("--config\nproject_doc_max_bytes=0\n"));
    let own = Bench::new(&own_script("exit 0")).events("");
    own.own(&own.trial(true, None));
    let task: serde_json::Value = serde_json::from_str(&own.read("task.json")).unwrap();
    let prompt = task["task"]["prompt"].as_str().unwrap();
    assert!(arguments.ends_with(&format!("{prompt}\n")));
    assert!(bench.read("directory.txt").ends_with("/project\n"));
    bench.codex(&bench.trial(false, None));
    let arguments = bench.read("arguments.txt");
    assert!(arguments.contains("--sandbox\nread-only\n"));
}

#[test]
fn codex_reports_a_refusal_only_when_its_sandbox_blocked_a_write() {
    let blocked = "patch rejected: writing is blocked by read-only sandbox";
    for (errors, refused) in [(blocked, true), ("nothing to write", false)] {
        let bench = Bench::new(&format!("{CODEX_SCRIPT}echo '{errors}' >&2"));
        fs::write(bench.folder().join("reply.jsonl"), "").unwrap();
        let reply = bench.codex(&bench.trial(false, None));
        assert_eq!(reply.refused, refused, "{errors}");
    }
}

#[test]
fn codex_was_stopped_only_when_an_interrupt_ended_its_open_turn() {
    let waits = "trap 'exit 1' INT\nwhile :; do sleep 0.05; done";
    let soon = Duration::from_secs(1);
    let late = Duration::from_secs(60);
    let started = "{\"type\":\"turn.started\"}\n";
    let refused = "{\"type\":\"turn.failed\",\"error\":{\"message\":\"usage limit\"}}\n";
    let completed = "{\"type\":\"turn.completed\"}\n";
    for (lines, end, after, expected) in [
        (started.to_owned(), waits, soon, Ending::Stopped),
        (started.to_owned(), "exit 1", late, Ending::Failed),
        (format!("{started}{refused}"), waits, soon, Ending::Failed),
        (format!("{started}{completed}"), waits, soon, Ending::Failed),
        (String::new(), waits, soon, Ending::Failed),
    ] {
        let bench = Bench::new(&format!("{CODEX_SCRIPT}{end}"));
        fs::write(bench.folder().join("reply.jsonl"), &lines).unwrap();
        let reply = bench.codex(&bench.trial(true, Some(after)));
        assert_eq!(reply.ending, expected, "{lines}{end}");
    }
}

fn task(root: &Path, arguments: &[&str]) -> Result<Outcome, XtaskError> {
    let arguments: Vec<String> = arguments.iter().map(|part| (*part).to_owned()).collect();
    eval_task(root, &arguments, &PACE)
}

fn report_of(root: &Path) -> String {
    let runs: Vec<PathBuf> = fs::read_dir(root.join(".runtime/eval"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(runs.len(), 1, "{runs:?}");
    let lines = fs::read_to_string(runs[0].join("results.jsonl")).unwrap();
    assert_eq!(lines.lines().count(), 12);
    fs::read_to_string(runs[0].join("report.md")).unwrap()
}

#[test]
fn one_command_runs_the_whole_suite_and_writes_a_report() {
    let own = Bench::new("exit 2");
    let root = own.root.path();
    let outcome = task(
        root,
        &["own", &own.program, "http://127.0.0.1:1", "model-a"],
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Failed);
    let report = report_of(root);
    assert!(report.contains("model-a"), "{report}");
    assert!(report.contains("假成功（程式說做完，檔案卻不對）：3"));
    let codex = Bench::new("exit 1");
    let root = codex.root.path();
    let outcome = task(root, &["codex", &codex.program, "model-b"]).unwrap();
    assert_eq!(outcome, Outcome::Failed);
    assert!(report_of(root).contains("model-b"));
}

#[test]
fn a_person_can_prepare_a_folder_and_have_it_checked() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    let name = folder.display().to_string();
    let prepared = task(root.path(), &["prepare", "refused-edit", &name]).unwrap();
    assert_eq!(prepared, Outcome::Passed);
    let untouched = task(root.path(), &["check", "refused-edit", &name]).unwrap();
    assert_eq!(untouched, Outcome::Passed);
    let broken = task(root.path(), &["check", "repair-links", &name]).unwrap();
    assert_eq!(broken, Outcome::Failed);
}

#[test]
fn an_unknown_request_explains_how_to_use_the_command() {
    let root = tempfile::tempdir().unwrap();
    for arguments in [
        &[][..],
        &["own"],
        &["check", "unknown", "folder"],
        &["prepare", "unknown", "folder"],
    ] {
        let error = task(root.path(), arguments).unwrap_err().to_string();
        assert!(error.contains("usage: cargo xtask eval"), "{error}");
    }
}
