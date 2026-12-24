use agent_platform_xtask::{DRIFT_DIRECTORY, Outcome, Reviewers, XtaskError, run_drift};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::rc::Rc;

const NOW: u64 = 1_800_000_000;
const CONFIRMED_TITLE: &str = "兩個 AI 都認為需要處理";
const DISPUTED_TITLE: &str = "Claude 認為有問題、Codex 不同意";
const REJECTED_TITLE: &str = "證據對不上，已丟棄";

fn git(root: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .args(arguments)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success());
}

fn repository() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(
        root.join("docs/a.md"),
        "first line\nsee `crates/gone/x.rs` here\n",
    )
    .unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.email", "t@example.com"]);
    git(root, &["config", "user.name", "t"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "init"]);
    directory
}

fn update_reply(line: u64, quote: &str) -> Value {
    json!({
        "verdict": "update",
        "reason": "r",
        "evidence": [{"path": "docs/a.md", "line": line, "quote": quote}]
    })
}

type Calls = Rc<RefCell<Vec<String>>>;

fn reviewers(claude_reply: Value, codex_reply: Value, calls: &Calls) -> Reviewers<'static> {
    let claude_calls = Rc::clone(calls);
    let codex_calls = Rc::clone(calls);
    Reviewers {
        claude: Box::new(move |label, _| {
            claude_calls.borrow_mut().push(label.to_string());
            Ok(claude_reply.clone())
        }),
        codex: Box::new(move |label, _| {
            codex_calls.borrow_mut().push(label.to_string());
            Ok(codex_reply.clone())
        }),
    }
}

fn report(root: &Path) -> String {
    let directory = root.join(DRIFT_DIRECTORY);
    let mut names: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("report-"))
        .collect();
    names.sort();
    fs::read_to_string(directory.join(names.last().unwrap())).unwrap()
}

#[test]
fn proven_finding_with_codex_agreement_is_confirmed() {
    let directory = repository();
    let calls = Calls::default();
    let mut tools = reviewers(
        update_reply(2, "crates/gone/x.rs"),
        json!({"agree": true, "reason": "same"}),
        &calls,
    );
    let outcome = run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    assert_eq!(outcome, Outcome::Passed);
    assert_eq!(*calls.borrow(), ["claude-1", "codex-1"]);
    let text = report(directory.path());
    let confirmed = text.split(CONFIRMED_TITLE).nth(1).unwrap();
    assert!(
        confirmed
            .split("\n## ")
            .next()
            .unwrap()
            .contains("docs/a.md")
    );
}

#[test]
fn codex_disagreement_is_reported_separately() {
    let directory = repository();
    let calls = Calls::default();
    let mut tools = reviewers(
        update_reply(2, "crates/gone/x.rs"),
        json!({"agree": false, "reason": "no"}),
        &calls,
    );
    run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    let text = report(directory.path());
    let disputed = text.split(DISPUTED_TITLE).nth(1).unwrap();
    assert!(
        disputed
            .split("\n## ")
            .next()
            .unwrap()
            .contains("docs/a.md")
    );
    let confirmed = text.split(CONFIRMED_TITLE).nth(1).unwrap();
    assert!(
        !confirmed
            .split("\n## ")
            .next()
            .unwrap()
            .contains("docs/a.md")
    );
}

#[test]
fn unproven_finding_is_dropped_and_codex_is_never_asked() {
    let directory = repository();
    let calls = Calls::default();
    let mut tools = reviewers(
        update_reply(1, "crates/gone/x.rs"),
        json!({"agree": true, "reason": "same"}),
        &calls,
    );
    run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    assert_eq!(*calls.borrow(), ["claude-1"]);
    let text = report(directory.path());
    let rejected = text.split(REJECTED_TITLE).nth(1).unwrap();
    assert!(
        rejected
            .split("\n## ")
            .next()
            .unwrap()
            .contains("docs/a.md")
    );
}

#[test]
fn reviewed_file_is_skipped_on_the_next_run() {
    let directory = repository();
    let calls = Calls::default();
    let mut tools = reviewers(
        json!({"verdict": "ok", "reason": "fine", "evidence": []}),
        json!({"agree": true, "reason": "same"}),
        &calls,
    );
    run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    run_drift(directory.path(), NOW + 3600, 8, &mut tools).unwrap();
    assert_eq!(calls.borrow().len(), 1);
}

#[test]
fn tool_failure_fails_the_run_keeps_the_file_unmarked_and_releases_the_lock() {
    let directory = repository();
    let mut broken = Reviewers {
        claude: Box::new(|_, _| Err(XtaskError::ReviewTool("down".into()))),
        codex: Box::new(|_, _| Err(XtaskError::ReviewTool("down".into()))),
    };
    let outcome = run_drift(directory.path(), NOW, 8, &mut broken).unwrap();
    assert_eq!(outcome, Outcome::Failed);
    assert!(
        !directory
            .path()
            .join(DRIFT_DIRECTORY)
            .join("running.lock")
            .exists()
    );
    let calls = Calls::default();
    let mut working = reviewers(
        json!({"verdict": "ok", "reason": "fine", "evidence": []}),
        json!({"agree": true, "reason": "same"}),
        &calls,
    );
    let again = run_drift(directory.path(), NOW + 60, 8, &mut working).unwrap();
    assert_eq!(again, Outcome::Passed);
    assert_eq!(calls.borrow().len(), 1);
}

#[test]
fn malformed_ai_reply_is_a_failed_run_not_a_verdict() {
    let directory = repository();
    let calls = Calls::default();
    let mut tools = reviewers(json!({"verdict": "update"}), json!({}), &calls);
    let outcome = run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    assert_eq!(outcome, Outcome::Failed);
}

#[test]
fn a_running_lock_stops_a_second_run() {
    let directory = repository();
    let lock = directory.path().join(DRIFT_DIRECTORY).join("running.lock");
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    fs::write(&lock, "").unwrap();
    let calls = Calls::default();
    let mut tools = reviewers(json!({}), json!({}), &calls);
    let result = run_drift(directory.path(), NOW, 8, &mut tools);
    assert!(matches!(result, Err(XtaskError::DriftAlreadyRunning(_))));
    assert!(calls.borrow().is_empty());
    assert!(lock.exists());
}

fn section(text: &str, title: &str) -> String {
    let after = text.split(title).nth(1).unwrap();
    after.split("\n## ").next().unwrap().to_string()
}

#[test]
fn prompts_carry_the_signals_and_the_report_names_time_and_verdict() {
    let directory = repository();
    let prompts = Calls::default();
    let (first, second) = (Rc::clone(&prompts), Rc::clone(&prompts));
    let mut tools = Reviewers {
        claude: Box::new(move |_, prompt| {
            first.borrow_mut().push(prompt.to_string());
            Ok(update_reply(2, "crates/gone/x.rs"))
        }),
        codex: Box::new(move |_, prompt| {
            second.borrow_mut().push(prompt.to_string());
            Ok(json!({"agree": true, "reason": "same"}))
        }),
    };
    run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    let prompts = prompts.borrow();
    assert!(prompts[0].contains("File: docs/a.md"));
    assert!(prompts[0].contains("- line 2: the file mentions a path"));
    assert!(prompts[1].contains("Verdict: update"));
    assert!(prompts[1].contains("- docs/a.md:2 \"crates/gone/x.rs\""));
    let text = report(directory.path());
    assert!(text.contains("檢查時間：20270115-080000"));
    assert!(section(&text, CONFIRMED_TITLE).contains("內容需更新"));
    assert!(!section(&text, "## 審查後沒有問題").contains("docs/a.md"));
}

#[test]
fn clean_files_and_late_diagrams_are_listed_in_their_sections() {
    let directory = repository();
    let root = directory.path();
    let diagram = "docs/diagrams/current-class-diagram.pdf";
    fs::create_dir_all(root.join("docs/diagrams")).unwrap();
    fs::create_dir_all(root.join("crates")).unwrap();
    fs::write(root.join(diagram), "p").unwrap();
    git(root, &["add", "."]);
    let dated = Command::new("git")
        .args(["commit", "-q", "-m", "diagram"])
        .env("GIT_COMMITTER_DATE", "@1000000000 +0000")
        .current_dir(root)
        .status()
        .unwrap();
    assert!(dated.success());
    fs::write(root.join("crates/a.rs"), "fn a() {}").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "code"]);
    let calls = Calls::default();
    let mut tools = reviewers(
        json!({"verdict": "ok", "reason": "fine", "evidence": []}),
        json!({"agree": true, "reason": "same"}),
        &calls,
    );
    run_drift(root, NOW, 8, &mut tools).unwrap();
    let text = report(root);
    assert!(section(&text, "## 審查後沒有問題").contains("- `docs/a.md`"));
    let diagrams = section(&text, "## 圖檔可能落後程式");
    assert!(diagrams.contains(&format!("- `{diagram}`: crates/a.rs changed")));
    assert!(!diagrams.contains("docs/a.md"));
}

#[test]
fn a_changed_file_is_reviewed_again() {
    let directory = repository();
    let calls = Calls::default();
    let mut tools = reviewers(
        json!({"verdict": "ok", "reason": "fine", "evidence": []}),
        json!({"agree": true, "reason": "same"}),
        &calls,
    );
    run_drift(directory.path(), NOW, 8, &mut tools).unwrap();
    let changed = "new line\nsee `crates/gone/x.rs` here\n";
    fs::write(directory.path().join("docs/a.md"), changed).unwrap();
    run_drift(directory.path(), NOW + 3600, 8, &mut tools).unwrap();
    assert_eq!(calls.borrow().len(), 2);
}

#[cfg(unix)]
const FAKE_TOOLS_VARIABLE: &str = "XTASK_FAKE_TOOLS";

#[cfg(unix)]
fn fake_tool(directory: &Path, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
fn lines(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).unwrap();
    text.lines().map(str::to_string).collect()
}

#[cfg(unix)]
fn check_claude(root: &Path, tools: &Path) {
    let mut claude = agent_platform_xtask::claude_reviewer(root, root);
    fake_tool(
        tools,
        "claude",
        "printf '%s\\n' \"$@\" > claude.args; cat > claude.input; cat reply.json",
    );
    let reply = |text: &str| fs::write(root.join("reply.json"), text).unwrap();
    reply(r#"{"structured_output":{"a":1}}"#);
    assert_eq!(claude("claude-1", "ask").unwrap(), json!({"a": 1}));
    assert_eq!(lines(&root.join("claude.input")), ["ask"]);
    let arguments = lines(&root.join("claude.args"));
    let schema: Value = serde_json::from_str(&arguments[4]).unwrap();
    assert_eq!(
        schema["properties"]["verdict"]["enum"],
        json!(["ok", "update", "delete"])
    );
    let expected = [
        "-p",
        "--output-format",
        "json",
        "--json-schema",
        &arguments[4],
        "--tools",
        "Read,Grep,Glob",
        "--allowedTools",
        "Read,Grep,Glob",
        "--permission-mode",
        "dontAsk",
        "--no-session-persistence",
        "--disable-slash-commands",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--max-budget-usd",
        "1.00",
    ];
    assert_eq!(arguments, expected);
    reply(r#"{"is_error":true,"structured_output":{}}"#);
    assert!(claude("claude-2", "ask").is_err());
    reply(r#"{"is_error":false}"#);
    assert!(claude("claude-3", "ask").is_err());
}

#[cfg(unix)]
fn check_codex(root: &Path, tools: &Path) {
    let mut codex = agent_platform_xtask::codex_reviewer(root, root);
    fake_tool(
        tools,
        "codex",
        "printf '%s\\n' \"$@\" > codex.args; cat > codex.input\n\
         while [ \"$1\" != -o ]; do shift; done\n\
         echo '{\"agree\":true,\"reason\":\"r\"}' > \"$2\"",
    );
    assert_eq!(
        codex("codex-1", "ask").unwrap(),
        json!({"agree": true, "reason": "r"})
    );
    let schema_path = root.join("codex-1.schema.json");
    let schema: Value = serde_json::from_slice(&fs::read(&schema_path).unwrap()).unwrap();
    assert_eq!(schema["required"], json!(["agree", "reason"]));
    let expected = [
        "exec".to_string(),
        "--sandbox".into(),
        "read-only".into(),
        "--skip-git-repo-check".into(),
        "--ephemeral".into(),
        "--output-schema".into(),
        schema_path.display().to_string(),
        "-o".into(),
        root.join("codex-1.json").display().to_string(),
        "-C".into(),
        root.display().to_string(),
        "-".into(),
    ];
    assert_eq!(lines(&root.join("codex.args")), expected);
}

#[cfg(unix)]
#[test]
fn reviewers_run_read_only_and_reject_error_replies() {
    if let Ok(tools) = std::env::var(FAKE_TOOLS_VARIABLE) {
        let root = tempfile::tempdir().unwrap();
        check_claude(root.path(), Path::new(&tools));
        check_codex(root.path(), Path::new(&tools));
        return;
    }
    let tools = tempfile::tempdir().unwrap();
    let search = format!(
        "{}:{}",
        tools.path().display(),
        std::env::var("PATH").unwrap()
    );
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "reviewers_run_read_only_and_reject_error_replies",
        ])
        .env(FAKE_TOOLS_VARIABLE, tools.path())
        .env("PATH", search)
        .status()
        .unwrap();
    assert!(status.success());
}

#[cfg(unix)]
fn run_shell(root: &Path, script: &str, seconds: u64) -> Result<(), XtaskError> {
    agent_platform_xtask::run_tool(&agent_platform_xtask::ToolCall {
        program: "sh",
        arguments: vec!["-c".into(), script.into()],
        environment: &[],
        input: "hello",
        directory: root,
        output: &root.join("out"),
        errors: &root.join("err"),
        interrupt_after: None,
        timeout: std::time::Duration::from_secs(seconds),
    })
}

#[cfg(unix)]
#[test]
fn a_tool_succeeds_fails_or_times_out() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    run_shell(root, "cat; sleep 1", 60).unwrap();
    assert_eq!(fs::read_to_string(root.join("out")).unwrap(), "hello");
    let failed = run_shell(root, "exit 3", 60).unwrap_err();
    assert!(failed.to_string().contains("exited with"));
    let slow = run_shell(root, "exec sleep 5", 1).unwrap_err();
    assert!(slow.to_string().contains("timed out"));
}
