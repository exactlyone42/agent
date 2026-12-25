use crate::assert_contract::assert_contract;
use crate::case::{Case, ENGLISH, LANGUAGE_ENV, TRADITIONAL_CHINESE};
use crate::fake_server::FakeServer;
use crate::outcome::Outcome;
use crate::run_each::run_each;
use crate::write_reply::write_reply;
use serde_json::{Value, json};

const NO_SERVICE: &str = "http://127.0.0.1:1/v1";
const COMPANY: &str = "https://gateway.example.com/v1";

fn service(status: u16, body: Value) -> FakeServer {
    FakeServer::start(move |_, _, stream| write_reply(stream, status, "", &body))
}

fn models() -> FakeServer {
    service(200, json!({"object": "list", "data": []}))
}

fn check(outcome: &Outcome, name: &str) -> Value {
    let checks = outcome.started()["checks"].take();
    let checks = checks.as_array().expect("checks");
    let found = checks.iter().find(|check| check["name"] == name);
    found.expect("one check of that name").clone()
}

fn assert_failed(outcome: &Outcome, name: &str, code: &str) {
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    let failed = check(outcome, name);
    assert_eq!(failed["state"], "failed", "{failed}");
    assert_eq!(failed["error_code"], code, "{failed}");
    let reason = failed["message"].as_str().expect("reason");
    assert!(outcome.stderr.contains(reason), "{}", outcome.stderr);
    let lines = outcome.lines();
    assert_eq!(lines.len(), 2, "{}", outcome.stdout);
    assert_eq!(lines[1]["error_code"], "checks_failed");
}

fn left_behind(case: &Case) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(case.state())
        .expect("state folder")
        .map(|entry| entry.expect("entry").path())
        .collect()
}

#[test]
fn a_computer_that_is_ready_passes_every_check() {
    let server = models();
    let case = Case::new();
    let outcome = case.run(&["doctor", &server.endpoint()]);
    assert_eq!(outcome.code(), Some(0), "{}", outcome.stdout);
    let report = outcome.json();
    let state = case.state();
    assert_eq!(report["state_dir"], state.to_str().expect("path"));
    let settings = state.join("settings.json");
    assert_eq!(report["settings_file"], settings.to_str().expect("path"));
    assert_contract("doctor", report);
    assert_eq!(server.requests(), [json!("GET /v1/models HTTP/1.1")]);
    assert!(left_behind(&case).is_empty());
}

#[test]
fn without_an_address_the_service_is_not_checked() {
    let outcome = Case::new().run(&["doctor"]);
    assert_eq!(outcome.code(), Some(0), "{}", outcome.stdout);
    let skipped =
        json!({"name": "gateway", "state": "skipped", "error_code": null, "message": null});
    assert_eq!(check(&outcome, "gateway"), skipped);
    assert_eq!(check(&outcome, "state_folder")["state"], "passed");
    let next = "agent-platform doctor http";
    assert!(outcome.stderr.contains(next), "{}", outcome.stderr);
}

#[test]
fn a_service_that_does_not_answer_as_expected_fails_the_check() {
    let refusal = || json!({"error": {"code": "fixture_reason"}});
    let answers = [
        (401, refusal(), "api_key_rejected"),
        (404, refusal(), "gateway_check_failed"),
        (503, refusal(), "gateway_check_failed"),
        (200, json!({}), "gateway_check_failed"),
        (200, json!({"data": "text"}), "gateway_check_failed"),
    ];
    for (status, body, code) in answers {
        let server = service(status, body);
        let outcome = Case::new().run(&["doctor", &server.endpoint()]);
        assert_failed(&outcome, "gateway", code);
        assert_eq!(server.requests().len(), 1, "{status}");
        assert_eq!(check(&outcome, "state_folder")["state"], "passed");
    }
    let outcome = Case::new().run(&["doctor", NO_SERVICE]);
    assert_failed(&outcome, "gateway", "gateway_check_failed");
}

#[test]
fn an_address_that_no_task_may_use_is_refused() {
    let addresses = [
        COMPANY,
        "http://gateway.example.com/v1",
        "http://user@127.0.0.1:1/v1",
        "127.0.0.1",
        "",
    ];
    run_each(addresses, |address| {
        let outcome = Case::new().run(&["doctor", address]);
        assert_failed(&outcome, "gateway", "endpoint_rejected");
    });
}

#[test]
fn a_settings_file_that_cannot_be_read_is_named() {
    let case = Case::new();
    assert_eq!(case.run(&["doctor"]).code(), Some(0));
    let settings = case.state().join("settings.json");
    std::fs::write(&settings, "{").expect("settings");
    let outcome = case.run(&["doctor", COMPANY]);
    assert_failed(&outcome, "gateway", "settings_invalid");
    let path = settings.to_str().expect("settings path");
    assert!(outcome.stderr.contains(path), "{}", outcome.stderr);
}

#[test]
fn a_state_folder_that_cannot_be_used_does_not_stop_the_other_checks() {
    let server = models();
    let case = Case::new();
    let mut command = case.cli(&["doctor", &server.endpoint()]);
    command.env("AGENT_STATE_DIR", "relative");
    let outcome = case.execute(command);
    assert_failed(&outcome, "state_folder", "state_dir_not_absolute");
    assert_eq!(check(&outcome, "gateway")["state"], "passed");
    let report = outcome.started();
    assert_eq!(report["state_dir"], Value::Null);
    assert_eq!(report["settings_file"], Value::Null);
}

#[test]
fn each_language_names_the_check_and_its_reason() {
    let languages = [
        (
            TRADITIONAL_CHINESE,
            ["狀態資料夾：", "模型服務："],
            "不接受金鑰",
            "沒有正常回應",
        ),
        (
            ENGLISH,
            ["State folder: ", "Model service: "],
            "did not accept the key",
            "did not answer as expected",
        ),
    ];
    for (language, names, key_rejected, no_answer) in languages {
        for (status, reason, other) in [
            (401, key_rejected, no_answer),
            (503, no_answer, key_rejected),
        ] {
            let server = service(status, json!({"error": {"code": "fixture_reason"}}));
            let case = Case::new();
            let mut command = case.cli(&["doctor", &server.endpoint()]);
            command.env(LANGUAGE_ENV, language);
            let outcome = case.execute(command);
            assert_eq!(outcome.stdout.is_ascii(), language == ENGLISH);
            let told = outcome.stderr;
            assert!(names.iter().all(|name| told.contains(name)), "{told}");
            assert!(told.contains(reason), "{told}");
            assert!(!told.contains(other), "{told}");
            assert_eq!(told.is_ascii(), language == ENGLISH, "{told}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_state_folder_with_wrong_access_fails_the_check() {
    use crate::set_mode::set_mode;
    let modes = [
        (0o755, "state_dir_too_open"),
        (0o500, "state_dir_not_writable"),
    ];
    run_each(modes, |(mode, code)| {
        let case = Case::new();
        std::fs::create_dir(case.state()).expect("state folder");
        set_mode(&case.state(), mode);
        let outcome = case.run(&["doctor"]);
        set_mode(&case.state(), 0o700);
        assert_failed(&outcome, "state_folder", code);
    });
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_fails_the_check_and_leaves_nothing() {
    use crate::compile_fixture::compile_fixture;
    let case = Case::new();
    let mut command = case.cli(&["doctor"]);
    command
        .env("LD_PRELOAD", compile_fixture(case.root()))
        .env("AGENT_TEST_DISK_FULL", case.state().join(""));
    let outcome = case.execute(command);
    assert_failed(&outcome, "state_folder", "state_dir_not_writable");
    assert!(left_behind(&case).is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn checking_the_computer_does_not_upgrade_the_task_database() {
    use crate::old_store::OldStore;
    let old = OldStore::new();
    let files = old.files();
    let outcome = old.case.run(&["doctor"]);
    assert_eq!(outcome.code(), Some(0), "{}", outcome.stdout);
    assert_eq!(old.version(), 3);
    assert_eq!(old.files(), files);
}

#[cfg(target_os = "linux")]
#[test]
fn a_computer_without_certificates_is_told_what_to_install() {
    let case = Case::new();
    let mut command = case.cli(&["doctor", NO_SERVICE]);
    let missing = case.root().join("no-certificates");
    command
        .env("SSL_CERT_FILE", &missing)
        .env("SSL_CERT_DIR", &missing);
    let outcome = case.execute(command);
    assert_failed(&outcome, "gateway", "model_client_failed");
    let next = "sudo apt install ca-certificates";
    assert!(outcome.stderr.contains(next), "{}", outcome.stderr);
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_program_for_another_processor_fails_the_check() {
    let case = Case::new();
    let mut command = std::process::Command::new("setarch");
    command
        .args(["i686", env!("CARGO_BIN_EXE_agent-platform"), "doctor"])
        .current_dir(case.root())
        .env("AGENT_STATE_DIR", case.state())
        .env(LANGUAGE_ENV, ENGLISH);
    let outcome = case.execute(command);
    assert_failed(&outcome, "cpu", "cpu_mismatch");
    let reason = check(&outcome, "cpu")["message"].to_string();
    assert!(reason.contains("i686"), "{reason}");
    assert!(reason.contains("x86_64"), "{reason}");
    assert_eq!(check(&outcome, "state_folder")["state"], "passed");
}
