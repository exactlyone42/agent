use crate::case::Case;
use crate::compile_fixture::compile_fixture;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::open_database::open_database;
use crate::outcome::Outcome;
use crate::running::Running;
use crate::stored_result::stored_result;
use crate::sync_pipes::SyncPipes;
use crate::text_message::text_message;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use serde_json::json;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

pub struct RecordScenario {
    action: &'static str,
    case: Case,
    artifact: PathBuf,
    server: FakeServer,
    running: Option<Running>,
    sync: Option<SyncPipes>,
    task_id: String,
}

fn trigger(action: &str) -> Option<&'static str> {
    match action {
        "claim_failure" => Some(
            "CREATE TRIGGER reject_dispatch BEFORE INSERT ON events WHEN NEW.event_type='tool_dispatched' BEGIN SELECT RAISE(ABORT,'injected failure'); END",
        ),
        "receipt_failure" => Some(
            "CREATE TRIGGER reject_tool_receipt BEFORE INSERT ON events WHEN NEW.event_type='tool_succeeded' BEGIN SELECT RAISE(ABORT,'injected receipt failure'); END",
        ),
        _ => None,
    }
}

impl RecordScenario {
    pub fn start(action: &'static str) -> Self {
        let case = Case::new();
        let artifact = case.root().join("output.txt");
        let database = case.database();
        let server = FakeServer::start(move |index, _, stream| {
            if index == 1
                && let Some(statement) = trigger(action)
            {
                open_database(&database)
                    .execute_batch(statement)
                    .expect("inject sql");
            }
            let reply = if index == 1 {
                let call =
                    tool_call_message("write-1", "write_output", &json!({"content": "WRITTEN"}));
                completion(call, "tool_calls")
            } else {
                completion(text_message("done"), "stop")
            };
            write_json(stream, &reply);
        });
        let allowed = if action == "unlisted" {
            "read_input"
        } else {
            "write_output"
        };
        let source = case.root().join("input.txt");
        std::fs::write(&source, "source").expect("source file");
        let task = case.write_task(&json!({
            "endpoint": server.endpoint(),
            "model": "fixture-model",
            "task": {
                "prompt": "create output",
                "input": source,
                "output": artifact,
                "allowed_tools": [allowed],
                "expected": "WRITTEN"
            }
        }));
        let mut command = case.cli(&["run", task.to_str().expect("task path")]);
        let sync = (cfg!(target_os = "linux") && action.starts_with("receipt_busy")).then(|| {
            let library = compile_fixture(case.root());
            SyncPipes::attach(&mut command, &library, &artifact)
        });
        let running = case.spawn(command);
        let first = running
            .stderr_line(Duration::from_secs(5))
            .expect("task identifier missing");
        assert!(first.starts_with("任務編號："), "{first}");
        let task_id = first
            .split('：')
            .nth(1)
            .expect("task id")
            .trim()
            .to_string();
        Self {
            action,
            case,
            artifact,
            server,
            running: Some(running),
            sync,
            task_id,
        }
    }

    fn running(&mut self) -> &mut Running {
        self.running.as_mut().expect("process still owned")
    }

    fn hold_receipt_lock(&mut self) {
        let mut sync = self.sync.take().expect("sync pipes");
        let reached = sync.reached(self.running());
        assert!(reached, "artifact sync not reached");
        let database = open_database(&self.case.database());
        database.execute_batch("BEGIN IMMEDIATE").unwrap();
        if self.action == "receipt_busy_cancel" {
            self.running().signal(libc::SIGINT);
            sleep(Duration::from_millis(100));
        }
        sync.release();
        match self.action {
            "receipt_busy_timeout" => {
                assert!(self.running().wait_for(Duration::from_secs(15)));
            }
            "receipt_busy_cancel" => {
                sleep(Duration::from_millis(950));
            }
            _ => {
                sleep(Duration::from_millis(900));
                assert!(!self.running().exited());
            }
        }
        database.execute_batch("ROLLBACK").unwrap();
    }

    pub fn act(&mut self) {
        if self.action.starts_with("receipt_busy") {
            self.hold_receipt_lock();
        }
    }

    fn check_outcome(&self, outcome: &Outcome) {
        let action = self.action;
        let requests = self.server.requests().len();
        if matches!(action, "listed" | "receipt_busy") {
            assert_eq!(outcome.code(), Some(0), "{}", outcome.stderr);
            assert_eq!(std::fs::read_to_string(&self.artifact).unwrap(), "WRITTEN");
            assert_eq!(outcome.json()["artifact"], "verified");
            assert_eq!(requests, 2);
            return;
        }
        let cancelled = action == "receipt_busy_cancel";
        assert_eq!(
            outcome.code(),
            Some(if cancelled { 130 } else { 1 }),
            "{}",
            outcome.stderr
        );
        if action == "unlisted" {
            assert!(!self.artifact.exists());
            assert_eq!(requests, 2);
            assert_eq!(outcome.error_code(), "artifact_missing");
            self.check_refusal(outcome);
            return;
        }
        assert_eq!(requests, 1);
        if action == "claim_failure" {
            assert!(!self.artifact.exists());
            assert_eq!(outcome.error_code(), "model_run_failed");
            return;
        }
        assert_eq!(std::fs::read_to_string(&self.artifact).unwrap(), "WRITTEN");
        self.check_receipt_stdout(outcome);
    }

    fn check_refusal(&self, outcome: &Outcome) {
        let notice = "工具 write_output 不在 allowed_tools";
        assert!(outcome.stderr.contains(notice), "{}", outcome.stderr);
        let (_, events) = stored_result(&self.case, &self.task_id);
        assert_eq!(events[2]["event_type"], "approval_denied");
        assert_eq!(events[2]["tool_name"], "write_output");
        let reply = self.server.requests()[1].to_string();
        assert!(reply.contains("not in allowed_tools"), "{reply}");
    }

    fn check_receipt_stdout(&self, outcome: &Outcome) {
        if self.action == "receipt_busy_timeout" {
            assert_eq!(outcome.error_code(), "finish_unconfirmed");
            return;
        }
        if self.action != "receipt_busy_cancel" {
            assert_eq!(outcome.error_code(), "model_run_failed");
            return;
        }
        assert_eq!(outcome.json()["state"], "outcome_unknown");
    }

    fn check_saved_record(&self) {
        let (uses, status, intent): (i64, String, String) = open_database(&self.case.database())
            .query_row(
                "SELECT a.uses_remaining,a.status,i.status FROM approvals a JOIN tool_intents i ON i.intent_id=a.intent_id",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("tool record");
        match self.action {
            "unlisted" => assert_eq!(status, "denied"),
            "claim_failure" => assert_eq!((uses, status.as_str()), (1, "revoked")),
            _ => assert_eq!(uses, 0),
        }
        if matches!(self.action, "receipt_failure" | "receipt_busy_cancel") {
            assert_eq!(intent, "outcome_unknown");
            let (status, events) = stored_result(&self.case, &self.task_id);
            assert_eq!(status["recorded_state"], "outcome_unknown");
            assert_eq!(events.last().unwrap()["event_type"], "tool_outcome_unknown");
        }
    }

    pub fn finish(mut self) {
        let running = self.running.take().expect("process still owned");
        let outcome = running.finish();
        self.check_outcome(&outcome);
        self.check_saved_record();
    }
}
