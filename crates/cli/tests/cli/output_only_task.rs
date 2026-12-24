use crate::case::Case;
use crate::fake_server::FakeServer;
use serde_json::json;
use std::path::PathBuf;

pub fn output_only_task(case: &Case, server: &FakeServer) -> PathBuf {
    case.write_task(&json!({
        "endpoint": server.endpoint(),
        "model": "fixture-model",
        "task": {
            "prompt": "produce output",
            "input": "unused.txt",
            "output": "output.txt",
            "allowed_tools": ["write_output"]
        }
    }))
}
