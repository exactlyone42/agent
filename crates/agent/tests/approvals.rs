use agent_harness::{Outcome, ToolCall, ToolResult};
use agent_platform_agent::{
    store::{Claim, StoreError, TaskSpec, TaskStore},
    task::{FILE_LIMIT, FileTask, TaskError},
};
use rusqlite::Connection;
use std::path::PathBuf;

fn spec(tools: &[&str]) -> TaskSpec {
    let workspace = std::env::temp_dir();
    TaskSpec {
        task_file: workspace.join("task.json"),
        task: FileTask {
            prompt: "work".into(),
            input: Some(workspace.join("input")),
            output: Some(workspace.join("output")),
            folder: None,
            expected: Some("result".into()),
            allowed_tools: tools.iter().map(|tool| tool.to_string()).collect(),
            limits: Default::default(),
        },
        workspace,
        endpoint: "http://127.0.0.1:1/v1".into(),
        model: "fixture-model".into(),
        model_parameters: Default::default(),
    }
}

const DATABASE: &str = "tasks.sqlite3";

const BOTH: &[&str] = &["read_input", "write_output"];

fn records(path: &PathBuf) -> Result<Vec<(String, String, i64)>, rusqlite::Error> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare(
        "SELECT a.status,i.status,a.uses_remaining FROM approvals a JOIN tool_intents i ON i.intent_id=a.intent_id",
    )?;
    statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect()
}

#[test]
fn only_listed_tools_can_be_claimed() -> Result<(), Box<dyn std::error::Error>> {
    for (tools, read, write) in [
        (&[][..], Claim::Denied, Claim::Denied),
        (&["read_input"][..], Claim::Granted, Claim::Denied),
        (&["write_output"][..], Claim::Denied, Claim::Granted),
        (
            &["Write_Output", "unknown"][..],
            Claim::Denied,
            Claim::Denied,
        ),
    ] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join(DATABASE);
        let mut store = TaskStore::open(&path)?;
        let (id, _) = store.start_spec(&spec(tools))?;
        let prepared = store.prepare_intent(&id, 0, "call-1", "read_input", "{}")?;
        assert_eq!(store.claim(&prepared)?, read, "{tools:?}");
        let prepared =
            store.prepare_intent(&id, 1, "call-2", "write_output", r#"{"content":"x"}"#)?;
        assert_eq!(store.claim(&prepared)?, write, "{tools:?}");
        let denied: Vec<_> = [("read_input", read), ("write_output", write)]
            .into_iter()
            .filter(|(_, claim)| *claim == Claim::Denied)
            .map(|(name, _)| name)
            .collect();
        assert_eq!(store.denied_tools(&id)?, denied, "{tools:?}");
    }
    Ok(())
}

#[test]
fn approval_is_bound_to_revision_call_arguments_and_one_use()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    let mut prepared =
        store.prepare_intent(&id, 0, "call-1", "write_output", r#"{"content":"result"}"#)?;
    let original = prepared.args_hash.clone();
    prepared.args_hash = "other arguments".into();
    assert!(store.claim(&prepared).is_err());
    prepared.args_hash = original;
    prepared.task_id = "other task".into();
    assert!(store.claim(&prepared).is_err());
    prepared.task_id = id.clone();
    prepared.call_id = "other call".into();
    assert!(store.claim(&prepared).is_err());
    prepared.call_id = "call-1".into();
    assert_eq!(store.claim(&prepared)?, Claim::Granted);
    assert_eq!(store.claim(&prepared)?, Claim::Denied);
    assert_eq!(records(&path)?[0].2, 0);
    let call = ToolCall {
        id: "call-1".into(),
        name: "write_output".into(),
        args: serde_json::Value::Null,
    };
    let outcome = Outcome {
        turn: 0,
        call: &call,
        result: ToolResult::Succeeded,
        content: "written",
        source_hash: None,
    };
    store.receipt(&id, &outcome)?;
    assert!(store.receipt(&id, &outcome).is_err());
    assert!(
        store
            .prepare_intent(&id, 0, "call-1", "write_output", r#"{"content":"changed"}"#)
            .is_err()
    );
    let events = store.events(&id, 0)?;
    assert_eq!(
        events
            .iter()
            .map(|e| e.event_type.as_str())
            .collect::<Vec<_>>(),
        vec![
            "started",
            "approval_granted",
            "tool_dispatched",
            "tool_succeeded"
        ]
    );
    assert_eq!(
        events.iter().map(|e| e.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    Ok(())
}

#[test]
fn denial_expiry_policy_and_task_finish_prevent_claims() -> Result<(), Box<dyn std::error::Error>> {
    for case in [
        "expired",
        "revoked_status",
        "policy_denied",
        "cancelled",
        "spec_changed",
        "policy_changed",
        "generation_changed",
    ] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join(DATABASE);
        let mut store = TaskStore::open(&path)?;
        let tools = if case == "policy_denied" {
            &["read_input"][..]
        } else {
            BOTH
        };
        let (id, _) = store.start_spec(&spec(tools))?;
        let prepared =
            store.prepare_intent(&id, 0, "call-1", "write_output", r#"{"content":"result"}"#)?;
        let connection = Connection::open(&path)?;
        match case {
            "expired" => {
                connection.execute("UPDATE approvals SET expires_at=0", [])?;
            }
            "revoked_status" => {
                connection.execute("UPDATE approvals SET status='revoked'", [])?;
            }
            "cancelled" => {
                let generation = store.status(&id)?.generation;
                store.finish(
                    &id,
                    generation,
                    &Err(TaskError::Cancelled {
                        artifact_created: false,
                    }),
                )?;
            }
            "spec_changed" => {
                connection.execute("UPDATE task_specs SET spec_revision=2", [])?;
            }
            "policy_changed" => {
                connection.execute("UPDATE task_specs SET policy_revision=2", [])?;
            }
            "generation_changed" => {
                connection.execute("UPDATE tasks SET generation=2", [])?;
            }
            _ => {}
        }
        assert!(
            !matches!(store.claim(&prepared), Ok(Claim::Granted)),
            "{case}"
        );
        if matches!(case, "policy_denied" | "expired" | "revoked_status") {
            assert!(
                matches!(store.claim(&prepared), Ok(Claim::Denied)),
                "{case}"
            );
        }
        let dispatched: i64 = connection.query_row(
            "SELECT count(*) FROM tool_intents WHERE status='dispatched'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(dispatched, 0);
        drop(connection);
    }
    Ok(())
}

#[test]
fn intent_and_approval_claim_roll_back_together() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    let prepared = store.prepare_intent(&id, 0, "call-1", "read_input", "{}")?;
    let connection = Connection::open(&path)?;
    connection.execute_batch("CREATE TRIGGER reject_dispatch BEFORE INSERT ON events WHEN NEW.event_type='tool_dispatched' BEGIN SELECT RAISE(ABORT,'injected failure'); END;")?;
    assert!(matches!(
        store.claim(&prepared),
        Err(StoreError::Database(_))
    ));
    assert_eq!(records(&path)?[0].2, 1);
    let state: String =
        connection.query_row("SELECT status FROM tool_intents", [], |r| r.get(0))?;
    assert_eq!(state, "prepared");
    assert_eq!(store.status(&id)?.last_seq, 2);
    connection.execute_batch("DROP TRIGGER reject_dispatch")?;
    assert_eq!(store.claim(&prepared)?, Claim::Granted);
    Ok(())
}

#[test]
fn migration_preserves_v1_tasks_events_and_read_only_access()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("tasks.sqlite3");
    let connection = Connection::open(&path)?;
    connection.execute_batch(include_str!("../../../sql/store_v1.sql"))?;
    connection.execute_batch("PRAGMA application_id=1095780180; PRAGMA user_version=1; INSERT INTO tasks(task_id,recorded_state,last_seq) VALUES ('old','running',1); INSERT INTO events(event_id,task_id,seq,event_type) VALUES ('old-event','old',1,'started');")?;
    drop(connection);
    let reader = TaskStore::read(&path)?;
    assert_eq!(reader.events("old", 0)?[0].event_id, "old-event");
    assert_eq!(reader.status("old")?.schema_version, 1);
    let listed = reader.list(None)?;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].record.task_id, "old");
    assert_eq!(listed[0].workspace, None);
    assert!(reader.result("old")?.files.is_empty());
    drop(reader);
    let store = TaskStore::open(&path)?;
    assert_eq!(store.events("old", 0)?[0].event_id, "old-event");
    assert_eq!(store.events("old", 0)?[0].schema_version, 1);
    assert_eq!(store.status("old")?.schema_version, 2);
    let connection = Connection::open(&path)?;
    let violations: i64 =
        connection.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    assert_eq!(violations, 0);
    drop(connection);
    drop(store);
    directory.close()?;
    Ok(())
}

#[test]
fn v2_migration_preserves_approvals_and_rolls_back_on_failure()
-> Result<(), Box<dyn std::error::Error>> {
    for fail in [false, true] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("tasks.sqlite3");
        let connection = Connection::open(&path)?;
        connection.pragma_update(None, "foreign_keys", false)?;
        connection.execute_batch(include_str!("../../../sql/store_v1.sql"))?;
        connection.execute_batch(include_str!("../../../sql/store_v2.sql"))?;
        connection.execute_batch("PRAGMA application_id=1095780180; PRAGMA user_version=2;
            INSERT INTO tasks(task_id,recorded_state,last_seq) VALUES ('legacy','running',1);
            INSERT INTO events(event_id,task_id,seq,event_type) VALUES ('legacy-event','legacy',1,'started');
            INSERT INTO task_specs(task_id,spec_json,spec_hash) VALUES ('legacy','{}','saved-spec-hash');
            INSERT INTO tool_intents(intent_id,task_id,generation,call_id,tool_name,tool_version,args_json,args_hash,scope_path,status)
            VALUES ('legacy-intent','legacy',1,'call-1','read_input',1,'{}','saved-args-hash','/test/input','prepared');
            INSERT INTO approvals(approval_id,intent_id,spec_revision,policy_revision,spec_hash,args_hash,tool_version,status,decision_source,expires_at,uses_remaining)
            VALUES ('legacy-approval','legacy-intent',1,1,'saved-spec-hash','saved-args-hash',1,'approved','task_policy',unixepoch()+120,1);")?;
        assert!(TaskStore::write(&path).is_err());
        let version: i64 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        assert_eq!(version, 2);
        if fail {
            connection.execute_batch("CREATE TABLE tool_intents_v3 (value TEXT)")?;
        }
        let result = TaskStore::open(&path);
        assert_eq!(result.is_err(), fail);
        let version: i64 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        assert_eq!(version, if fail { 2 } else { 4 });
        let saved: (String, String, i64) = connection.query_row(
            "SELECT approval_id,args_hash,uses_remaining FROM approvals",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert_eq!(
            saved,
            ("legacy-approval".into(), "saved-args-hash".into(), 1)
        );
        let event: String =
            connection.query_row("SELECT event_id FROM events", [], |r| r.get(0))?;
        assert_eq!(event, "legacy-event");
        if !fail {
            let count: i64 =
                connection.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                    r.get(0)
                })?;
            assert_eq!(count, 0);
            let step: i64 =
                connection.query_row("SELECT step_id FROM tool_intents", [], |r| r.get(0))?;
            assert_eq!(step, 0);
        }
        drop(result);
        drop(connection);
        directory.close()?;
    }
    Ok(())
}

#[test]
fn finalization_survives_approval_events_and_preserves_unknown_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    for dispatched in [false, true] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join(DATABASE);
        let mut store = TaskStore::open(&path)?;
        let (id, generation) = store.start_spec(&spec(BOTH))?;
        let prepared =
            store.prepare_intent(&id, 0, "call", "write_output", r#"{"content":"result"}"#)?;
        if dispatched {
            assert_eq!(store.claim(&prepared)?, Claim::Granted);
        }
        assert!(matches!(
            store.finish(&id, generation + 1, &Err(TaskError::MissingArtifact)),
            Err(StoreError::Conflict)
        ));
        store.finish(
            &id,
            generation,
            &Err(TaskError::Cancelled {
                artifact_created: dispatched,
            }),
        )?;
        assert_eq!(
            store.status(&id)?.recorded_state,
            if dispatched {
                "outcome_unknown"
            } else {
                "cancelled"
            }
        );
        let (status, intent, _) = records(&path)?.remove(0);
        assert_eq!(
            intent,
            if dispatched {
                "outcome_unknown"
            } else {
                "cancelled"
            }
        );
        if !dispatched {
            assert_eq!(status, "revoked");
        }
        assert!(store.claim(&prepared).is_err());
        assert!(matches!(
            store.finish(&id, generation, &Err(TaskError::MissingArtifact)),
            Err(StoreError::Conflict)
        ));
    }
    Ok(())
}

#[test]
fn corrupted_spec_is_fatal_but_malformed_tool_arguments_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    for (tool, args) in [
        ("read_input", "invalid"),
        ("write_output", "{}"),
        ("unknown", "{}"),
    ] {
        assert!(matches!(
            store.prepare_intent(&id, 0, "call", tool, args),
            Err(StoreError::InvalidToolCall)
        ));
    }
    let connection = Connection::open(&path)?;
    connection.execute(
        "UPDATE task_specs SET spec_hash='corrupted' WHERE task_id=?1",
        [&id],
    )?;
    assert!(matches!(
        store.prepare_intent(&id, 0, "call", "read_input", "{}"),
        Err(StoreError::InvalidSpec)
    ));
    assert!(records(&path)?.is_empty());
    assert_eq!(store.events(&id, 0)?.len(), 1);
    Ok(())
}

#[test]
fn argument_hash_is_sha256_hex_and_call_id_length_is_bounded()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    let prepared = store.prepare_intent(&id, 0, "call", "read_input", "{}")?;
    assert_eq!(
        prepared.args_hash,
        "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
    );
    store.prepare_intent(&id, 1, &"c".repeat(256), "read_input", "{}")?;
    for call_id in [String::new(), "c".repeat(257), "c".repeat(300)] {
        assert!(matches!(
            store.prepare_intent(&id, 2, &call_id, "read_input", "{}"),
            Err(StoreError::InvalidToolCall)
        ));
    }
    Ok(())
}

#[test]
fn escaped_content_at_the_file_limit_is_accepted() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    let content = "\"".repeat(FILE_LIMIT as usize);
    let args = serde_json::json!({ "content": content }).to_string();
    store.prepare_intent(&id, 0, "call", "write_output", &args)?;
    Ok(())
}

#[test]
fn rejection_is_recorded_as_an_event() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    let before = store.events(&id, 0)?.len();
    store.record_rejection(&id, "call-1")?;
    let events = store.events(&id, 0)?;
    assert_eq!(events.len(), before + 1);
    assert_eq!(
        events
            .last()
            .map(|e| (e.event_type.as_str(), e.related_id.as_deref())),
        Some(("tool_rejected", Some("call-1")))
    );
    Ok(())
}

#[test]
fn saved_spec_size_limit_is_exact() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let mut sized = spec(BOTH);
    let base = serde_json::to_string(&sized)?.len();
    sized.task.prompt = "x".repeat(131072 - base + sized.task.prompt.len());
    assert_eq!(serde_json::to_string(&sized)?.len(), 131072);
    store.start_spec(&sized)?;
    sized.task.prompt.push('x');
    assert!(matches!(
        store.start_spec(&sized),
        Err(StoreError::InvalidSpec)
    ));
    Ok(())
}

#[test]
fn argument_length_limit_is_exact() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    let mut store = TaskStore::open(&path)?;
    let (id, _) = store.start_spec(&spec(BOTH))?;
    let limit = 6 * FILE_LIMIT as usize + 1024;
    let padded = |length: usize| format!("{{{}}}", " ".repeat(length - 2));
    store.prepare_intent(&id, 0, "call-1", "read_input", &padded(limit))?;
    assert!(matches!(
        store.prepare_intent(&id, 1, "call-2", "read_input", &padded(limit + 1)),
        Err(StoreError::InvalidToolCall)
    ));
    Ok(())
}
