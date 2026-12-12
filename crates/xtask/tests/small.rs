use agent_platform_xtask::{
    Outcome, Step, Task, XtaskError, all_passed, exit_status, now_seconds, run_steps, source_hashes,
};
use std::collections::BTreeMap;
use std::fs;
use std::process::{Command, ExitCode};

#[test]
fn clock_is_after_2023() {
    assert!(now_seconds() > 1.7e9);
}

#[test]
fn all_passed_needs_every_code_zero() {
    let mut results: BTreeMap<&str, i32> = BTreeMap::new();
    assert!(all_passed(&results));
    results.insert("a", 0);
    assert!(all_passed(&results));
    results.insert("b", 3);
    assert!(!all_passed(&results));
}

#[test]
fn exit_status_maps_results() {
    assert_eq!(exit_status(Ok(Outcome::Passed)), ExitCode::SUCCESS);
    assert_eq!(exit_status(Ok(Outcome::Failed)), ExitCode::FAILURE);
    assert_eq!(
        exit_status(Err(XtaskError::EmptySnapshot)),
        ExitCode::FAILURE
    );
}

#[test]
fn task_names_are_parsed() {
    assert_eq!(Task::parse(Some("gate")), Some(Task::Gate));
    assert_eq!(Task::parse(Some("all")), Some(Task::All));
    assert_eq!(Task::parse(Some("other")), None);
    assert_eq!(Task::parse(None), None);
}

#[test]
fn binary_rejects_missing_and_unknown_task() {
    let program = env!("CARGO_BIN_EXE_xtask");
    assert_eq!(Command::new(program).status().unwrap().code(), Some(2));
    let unknown = Command::new(program).arg("other").status().unwrap();
    assert_eq!(unknown.code(), Some(2));
}

#[test]
fn run_steps_stops_at_first_failure() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let good = Step::new("rustc", &["--print", "sysroot"]);
    let bad = Step::new("rustc", &["--print", "no-such-print-value"]);
    let mark = Step::new("git", &["init", "-q", "marker"]);
    let outcome = run_steps(root, &[good.clone(), bad, mark.clone()]).unwrap();
    assert_eq!(outcome, Outcome::Failed);
    assert!(!root.join("marker").exists());
    assert_eq!(run_steps(root, &[good, mark]).unwrap(), Outcome::Passed);
    assert!(root.join("marker").exists());
}

#[test]
fn source_hashes_cover_nested_files_with_known_digests() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"] {
        fs::write(root.join(name), "hello").unwrap();
    }
    fs::create_dir_all(root.join("crates/a/b")).unwrap();
    fs::write(root.join("crates/a/b/deep.rs"), "hello").unwrap();
    let hashes = source_hashes(root).unwrap();
    let digest = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    assert_eq!(hashes.len(), 4);
    assert!(hashes.values().all(|value| value == digest));
    assert!(hashes.contains_key("crates/a/b/deep.rs"));
    assert!(hashes.contains_key("Cargo.lock"));
}

#[test]
fn source_hashes_reject_unreadable_directory() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "scripts"] {
        fs::write(root.join(name), "hello").unwrap();
    }
    assert!(source_hashes(root).is_err());
}

#[test]
fn drift_task_names_are_parsed() {
    assert_eq!(Task::parse(Some("drift")), Some(Task::Drift));
    assert_eq!(Task::parse(Some("drift-scan")), Some(Task::DriftScan));
}

#[cfg(unix)]
fn gate_with_fake_cargo(tools: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let cargo = tools.join("cargo");
    fs::write(&cargo, "#!/bin/sh\necho \"$1\" >> cargo.calls\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(root.join("README.md"), "readme").unwrap();
    for arguments in [["init", "-q"], ["add", "README.md"]] {
        let status = Command::new("git")
            .args(arguments)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success());
    }
    assert_eq!(Task::Gate.run(root).unwrap(), Outcome::Passed);
    assert!(root.join("cargo.calls").exists());
}

#[cfg(unix)]
#[test]
fn gate_runs_its_steps_only_after_the_structure_passes() {
    if let Ok(tools) = std::env::var("XTASK_FAKE_CARGO") {
        gate_with_fake_cargo(std::path::Path::new(&tools));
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
            "gate_runs_its_steps_only_after_the_structure_passes",
        ])
        .env("XTASK_FAKE_CARGO", tools.path())
        .env("PATH", search)
        .status()
        .unwrap();
    assert!(status.success());
}
