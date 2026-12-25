use crate::case::Case;
use crate::compile_fixture::compile_fixture;
use crate::completion::completion;
use crate::count_events::count_events;
use crate::fake_server::FakeServer;
use crate::held_task::WAIT;
use crate::hold_until_disconnect::hold_until_disconnect;
use crate::output_only_task::output_only_task;
use crate::running::Running;
use crate::stored_result::stored_result;
use crate::task_id_of::task_id_of;
use crate::text_message::text_message;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use crate::write_once::CONTENT;
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub struct CrashTask {
    pub case: Case,
    pub waiting: Arc<AtomicBool>,
    pub library: PathBuf,
    pub output: PathBuf,
    server: FakeServer,
}

impl CrashTask {
    pub fn holding(held_request: usize) -> Self {
        let case = Case::new();
        let waiting = Arc::new(AtomicBool::default());
        let reached = waiting.clone();
        let server = FakeServer::start(move |index, request, stream| {
            if index == held_request {
                hold_until_disconnect(stream, &reached, &AtomicBool::default());
                return;
            }
            let messages = request["messages"].as_array().expect("messages");
            let written = messages.iter().any(|message| message["role"] == "tool");
            let write = tool_call_message("write", "write_output", &json!({"content": CONTENT}));
            let (message, reason) = match written {
                true => (text_message("done"), "stop"),
                false => (write, "tool_calls"),
            };
            write_json(stream, &completion(message, reason));
        });
        Self {
            library: compile_fixture(case.root()),
            output: case.root().join("output.txt"),
            case,
            waiting,
            server,
        }
    }

    pub fn command(&self) -> Command {
        let task = output_only_task(&self.case, &self.server);
        self.case.cli(&["run", task.to_str().expect("task path")])
    }

    pub fn kill(&self, running: Running) -> String {
        let task_id = task_id_of(&running.stderr_line(WAIT).expect("task identifier"));
        running.kill();
        task_id
    }

    pub fn check_resumed(&self, task_id: &str, requests: usize) {
        let outcome = self.case.run(&["resume", task_id]);
        assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
        let content = std::fs::read_to_string(&self.output).expect("output");
        assert_eq!(content, CONTENT);
        assert_eq!(count_events(&self.case, task_id, "tool_dispatched"), 1);
        assert_eq!(count_events(&self.case, task_id, "resumed"), 1);
        let (status, _) = stored_result(&self.case, task_id);
        assert_eq!(status["generation"], 2);
        assert_eq!(status["state"], "needs_review");
        assert_eq!(self.server.requests().len(), requests);
    }
}
