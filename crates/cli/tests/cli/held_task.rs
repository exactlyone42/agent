use crate::await_flag::await_flag;
use crate::case::Case;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::output_only_task::output_only_task;
use crate::running::Running;
use crate::text_message::text_message;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const WAIT: Duration = Duration::from_secs(10);

pub struct HeldTask {
    pub case: Case,
    pub server: FakeServer,
    pub waiting: Arc<AtomicBool>,
    pub answer: Arc<AtomicBool>,
}

impl HeldTask {
    pub fn new() -> Self {
        let waiting = Arc::new(AtomicBool::default());
        let answer = Arc::new(AtomicBool::default());
        let reached = waiting.clone();
        let held = answer.clone();
        let server = FakeServer::start(move |index, _, stream| {
            if index == 1 {
                let call = tool_call_message("write", "write_output", &json!({"content": "kept"}));
                write_json(stream, &completion(call, "tool_calls"));
                return;
            }
            reached.store(true, Ordering::SeqCst);
            assert!(await_flag(&held, WAIT));
            write_json(stream, &completion(text_message("done"), "stop"));
        });
        Self {
            case: Case::new(),
            server,
            waiting,
            answer,
        }
    }

    pub fn start(&self) -> (Running, String) {
        let task = output_only_task(&self.case, &self.server);
        let command = self.case.cli(&["run", task.to_str().expect("task path")]);
        let running = self.case.spawn(command);
        let line = running.stdout_line(WAIT).expect("started line");
        let started: Value = serde_json::from_str(&line).expect("started json");
        let task_id = started["task_id"].as_str().expect("task id").to_string();
        (running, task_id)
    }
}
