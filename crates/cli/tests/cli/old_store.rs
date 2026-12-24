use crate::case::Case;
use crate::open_database::open_database;
use crate::set_mode::set_mode;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const SAVED_TASK: &str = "saved-task";

pub struct OldStore {
    pub case: Case,
}

impl OldStore {
    pub fn new() -> Self {
        let case = Case::new();
        std::fs::create_dir(case.state()).expect("state directory");
        set_mode(&case.state(), 0o700);
        let schemas = [
            include_str!("../../../../sql/store_v1.sql"),
            include_str!("../../../../sql/store_v2.sql"),
            include_str!("../../../../sql/store_v3.sql"),
        ];
        let database = open_database(&case.database());
        database
            .execute_batch(&format!(
                "PRAGMA foreign_keys=OFF; {}
                 PRAGMA application_id=1095780180; PRAGMA user_version=3; PRAGMA journal_mode=WAL;
                 INSERT INTO tasks(task_id,recorded_state,last_seq) VALUES ('{SAVED_TASK}','succeeded',2);
                 INSERT INTO events(event_id,task_id,seq,event_type) VALUES ('s1','{SAVED_TASK}',1,'started'),('s2','{SAVED_TASK}',2,'succeeded');
                 INSERT INTO tool_intents(intent_id,task_id,generation,call_id,tool_name,tool_version,args_json,args_hash,scope_path,status,step_id) VALUES ('i1','{SAVED_TASK}',1,'c1','read_input',1,'{{}}','h','/input','prepared',0);
                 INSERT INTO approvals(approval_id,intent_id,spec_revision,policy_revision,spec_hash,args_hash,tool_version,status,decision_source,expires_at,uses_remaining) VALUES ('a1','i1',1,1,'h','h',1,'approved','task_policy',0,1);",
                schemas.concat()
            ))
            .expect("version 3 database");
        Self { case }
    }

    pub fn partial(&self) -> PathBuf {
        self.case.state().join("tasks.sqlite3.v3.partial")
    }

    pub fn run_task(&self) -> Command {
        let task = self.case.write_task(&json!({
            "endpoint": "http://127.0.0.1:1/v1",
            "model": "fixture-model",
            "task": {"prompt": "work", "input": "input.txt", "output": "output.txt", "limits": {"seconds": 1}}
        }));
        std::fs::write(self.case.root().join("input.txt"), "source").expect("source file");
        self.case.cli(&["run", task.to_str().expect("task path")])
    }

    pub fn version(&self) -> i64 {
        open_database(&self.case.database())
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("database version")
    }

    pub fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.case.state())
            .expect("state directory")
            .map(|entry| entry.expect("entry").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    pub fn copy_changed_by(&self, statements: &str) -> PathBuf {
        let copy = self.case.root().join("changed.sqlite3");
        open_database(&self.case.database())
            .execute("VACUUM INTO ?1", [copy.to_str().expect("copy path")])
            .expect("copy database");
        open_database(&copy)
            .execute_batch(statements)
            .expect("change copy");
        copy
    }

    pub fn check_saved_task(&self) {
        let status = self.case.run(&["status", SAVED_TASK]);
        assert_eq!(status.code(), Some(0), "{}", status.stderr);
        assert_eq!(status.json()["recorded_state"], "succeeded");
        let events = self.case.run(&["events", SAVED_TASK]);
        assert_eq!(events.stdout.lines().count(), 2, "{}", events.stderr);
    }
}

pub fn shorten(path: &Path) {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("file to shorten");
    let length = file.metadata().expect("file size").len();
    file.set_len(length / 2).expect("shorten file");
}
