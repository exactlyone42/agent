use crate::case::Case;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::outcome::Outcome;
use crate::text_message::text_message;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;

pub type Call = (&'static str, Value);

pub struct FolderTask {
    pub case: Case,
    pub folder: PathBuf,
}

pub struct FolderRun {
    pub outcome: Outcome,
    pub replies: Vec<String>,
}

impl FolderTask {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let case = Case::new();
        let folder = case.root().join("project");
        std::fs::create_dir(&folder).expect("task folder");
        let task = Self { case, folder };
        for (name, content) in files {
            task.write(name, content);
        }
        task
    }

    pub fn write(&self, name: &str, content: &str) {
        let path = self.folder.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("parent folder");
        std::fs::write(path, content).expect("folder file");
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder.join(name)).expect("folder file")
    }

    pub fn command(&self, server: &FakeServer, limits: &Value) -> Command {
        let task = self.case.write_task(&json!({
            "endpoint": server.endpoint(),
            "model": "fixture-model",
            "task": {
                "prompt": "work in the folder",
                "folder": "project",
                "allowed_tools": ["list_files", "read_file", "edit_file"],
                "limits": limits
            }
        }));
        self.case.cli(&["run", task.to_str().expect("task path")])
    }

    pub fn run(&self, calls: Vec<Call>) -> FolderRun {
        self.run_between(calls, |_| {})
    }

    pub fn run_between(
        &self,
        calls: Vec<Call>,
        between: impl Fn(usize) + Send + Sync + 'static,
    ) -> FolderRun {
        let server = serve(calls, between);
        let outcome = self
            .case
            .execute(self.command(&server, &json!({"turns": 20})));
        FolderRun {
            outcome,
            replies: replies(&server),
        }
    }
}

pub fn serve(calls: Vec<Call>, between: impl Fn(usize) + Send + Sync + 'static) -> FakeServer {
    FakeServer::start(move |_, request, stream| {
        let answered = tool_replies(request).len();
        between(answered);
        let reply = match calls.get(answered) {
            Some((name, arguments)) => {
                let id = format!("call-{answered}");
                completion(tool_call_message(&id, name, arguments), "tool_calls")
            }
            None => completion(text_message("done"), "stop"),
        };
        write_json(stream, &reply);
    })
}

pub fn replies(server: &FakeServer) -> Vec<String> {
    server
        .requests()
        .last()
        .map(tool_replies)
        .unwrap_or_default()
}

pub fn edit(path: &str, old_text: &str, new_text: &str) -> Call {
    let arguments = json!({"path": path, "old_text": old_text, "new_text": new_text});
    ("edit_file", arguments)
}

pub fn read(path: &str) -> Call {
    ("read_file", json!({"path": path}))
}

fn tool_replies(request: &Value) -> Vec<String> {
    let messages = request["messages"].as_array().expect("messages");
    messages
        .iter()
        .filter(|message| message["role"] == "tool")
        .map(|message| message["content"].as_str().expect("reply").to_owned())
        .collect()
}
