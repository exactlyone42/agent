use crate::case::Case;
use crate::compile_fixture::compile_fixture;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::hold_until_disconnect::hold_until_disconnect;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::AtomicBool;

pub const CONTENT: &str = "written once";

pub struct WriteOnce {
    pub case: Case,
    pub server: FakeServer,
    pub library: PathBuf,
    pub output: PathBuf,
}

impl WriteOnce {
    pub fn new() -> Self {
        let case = Case::new();
        let server = FakeServer::start(|index, _, stream| {
            if index > 1 {
                hold_until_disconnect(stream, &AtomicBool::default(), &AtomicBool::default());
                return;
            }
            let call =
                tool_call_message("write-once", "write_output", &json!({"content": CONTENT}));
            write_json(stream, &completion(call, "tool_calls"));
        });
        Self {
            library: compile_fixture(case.root()),
            output: case.root().join("output.txt"),
            case,
            server,
        }
    }

    pub fn command(&self) -> Command {
        let task = self.case.write_task(&json!({
            "endpoint": self.server.endpoint(),
            "model": "fixture-model",
            "task": {
                "prompt": "produce output",
                "input": "unused.txt",
                "output": self.output,
                "allowed_tools": ["write_output"]
            }
        }));
        self.case.cli(&["run", task.to_str().unwrap()])
    }

    pub fn written(&self) -> Option<String> {
        std::fs::read_to_string(&self.output).ok()
    }
}
