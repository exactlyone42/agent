use agent_harness::{
    Hook, Message, ModelCall, ModelFailure, Outcome, OutcomeAction, ToolCall, ToolResult,
};
use agent_platform_agent::{
    TaskJournal,
    store::{Claim, INTERRUPTED, StoreError, TaskSpec, TaskStore},
    task::{CancellationToken, FileTask, TaskError},
};
use rusqlite::Connection;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::{sleep, spawn},
    time::{Duration, Instant},
};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BOTH: &[&str] = &["read_input", "write_output"];
const SOURCE_HASH: &str = "41cf6794ba4200b839c53531555f0f3998df4cbb01a4d5cb0b94e3ca5e23947d";
const CONTENT: &str = r#"{"content":"result"}"#;

struct Case {
    directory: TempDir,
}

impl Case {
    fn new() -> Result<Self, std::io::Error> {
        let case = Self {
            directory: tempfile::tempdir()?,
        };
        fs::create_dir(case.path("work"))?;
        fs::write(case.path("work/input"), "source")?;
        Ok(case)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn database(&self) -> PathBuf {
        self.path("tasks.sqlite3")
    }

    fn start(&self, tools: &[&str]) -> Result<(TaskStore, String), StoreError> {
        let task = FileTask {
            prompt: "work".into(),
            input: Some(self.path("work/input")),
            output: Some(self.path("work/output")),
            folder: None,
            expected: None,
            allowed_tools: tools.iter().map(|tool| (*tool).into()).collect(),
            limits: Default::default(),
        };
        let spec = TaskSpec {
            task_file: self.path("work/task.json"),
            workspace: self.path("work"),
            endpoint: "http://127.0.0.1:1/v1".into(),
            model: "fixture".into(),
            model_parameters: Default::default(),
            task,
        };
        let mut store = TaskStore::open(&self.database())?;
        let task_id = store.start_spec(&spec)?.0;
        Ok((store, task_id))
    }

    fn interrupt(&self, store: TaskStore) -> Result<TaskStore, StoreError> {
        drop(store);
        TaskStore::write(&self.database())
    }

    fn while_locked<T>(
        &self,
        save: impl FnOnce() -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let other = Connection::open(self.database())?;
        other.execute_batch("BEGIN IMMEDIATE")?;
        let writer = spawn(move || {
            sleep(Duration::from_secs(1));
            drop(other);
        });
        let saved = save();
        writer.join().expect("other writer");
        saved
    }
}

fn dispatch(store: &mut TaskStore, task_id: &str, tool: &str) -> TestResult {
    let args = if tool == "write_output" {
        CONTENT
    } else {
        "{}"
    };
    let prepared = store.prepare_intent(task_id, 0, tool, tool, args)?;
    assert_eq!(store.claim(&prepared)?, Claim::Granted);
    Ok(())
}

fn report(store: &mut TaskStore, task_id: &str, tool: &str, result: ToolResult) -> TestResult {
    let call = ToolCall {
        id: tool.into(),
        name: tool.into(),
        args: serde_json::Value::Null,
    };
    let was_read = tool == "read_input" && result == ToolResult::Succeeded;
    let outcome = Outcome {
        turn: 0,
        call: &call,
        result,
        content: "source",
        source_hash: was_read.then_some(SOURCE_HASH),
    };
    Ok(store.receipt(task_id, &outcome)?)
}

fn kinds(store: &TaskStore, task_id: &str) -> Result<Vec<(String, i64)>, StoreError> {
    let events = store.events(task_id, 0)?;
    let kinds = events.into_iter().map(|e| (e.event_type, e.generation));
    Ok(kinds.collect())
}

#[test]
fn the_conversation_is_read_back_in_order() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    let reply = Message::call("read_input", "read_input", serde_json::json!({}));
    store.save_message(&id, &reply)?;
    for (tool, result) in [
        ("read_input", ToolResult::Succeeded),
        ("write_output", ToolResult::Failed),
    ] {
        dispatch(&mut store, &id, tool)?;
        report(&mut store, &id, tool, result)?;
    }
    let tool = |id: &str, is_error| Message::Tool {
        call_id: id.into(),
        content: "source".into(),
        is_error,
    };
    let saved = [
        Message::User("work".into()),
        reply.clone(),
        tool("read_input", false),
        tool("write_output", true),
    ];
    assert_eq!(store.messages(&id)?, saved);
    let generation = store.status(&id)?.generation;
    store.finish(&id, generation, &Err(TaskError::MissingArtifact))?;
    assert!(matches!(
        store.save_message(&id, &reply),
        Err(StoreError::Conflict)
    ));
    assert_eq!(store.messages(&id)?, saved);
    Ok(())
}

#[test]
fn progress_waits_for_another_writer_and_a_tool_record_reports_it_soon() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    let prepared = store.prepare_intent(&id, 0, "read_input", "read_input", "{}")?;
    let busy = case.while_locked(|| store.claim(&prepared));
    assert!(matches!(busy, Err(StoreError::Database(_))));
    let call = ModelCall {
        turn: 0,
        attempt: 1,
        duration: Duration::ZERO,
        result: Err(ModelFailure::Refused),
    };
    case.while_locked(|| store.save_message(&id, &Message::User("work".into())))?;
    case.while_locked(|| store.save_model_call(&id, call))?;
    store.queue_instruction(&id, "more")?;
    let added = case.while_locked(|| store.take_instructions(&id))?;
    assert_eq!(added, ["more"]);
    let generation = store.status(&id)?.generation;
    case.while_locked(|| store.finish(&id, generation, &Err(TaskError::MissingArtifact)))?;
    Ok(())
}

#[test]
fn only_an_interrupted_task_can_be_taken_over() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    let (ended, generation) = store.start()?;
    store.finish(&ended, generation, &Err(TaskError::MissingArtifact))?;
    let without_conversation = store.start()?.0;
    let mut other = TaskStore::write(&case.database())?;
    let before = Instant::now();
    assert!(matches!(other.take_over(&id), Err(StoreError::Busy)));
    assert!(before.elapsed() >= Duration::from_millis(500));
    drop(store);
    assert!(other.take_over(&id).is_ok());
    for (task_id, refused) in [
        ("missing", StoreError::NotFound),
        (&ended, StoreError::Finished),
        (&without_conversation, StoreError::NotResumable),
    ] {
        let result = other.take_over(task_id).map(|_| ()).unwrap_err();
        assert_eq!(result.to_string(), refused.to_string());
    }
    Ok(())
}

#[test]
fn a_short_status_check_does_not_block_taking_over() -> TestResult {
    let case = Case::new()?;
    let (store, id) = case.start(BOTH)?;
    let mut store = case.interrupt(store)?;
    let probe = fs::File::open(case.path(&format!("locks/{id}.lock")))?;
    probe.lock_shared()?;
    let checking = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        drop(probe);
    });
    assert!(store.take_over(&id).is_ok());
    checking.join().map_err(|_| "the checking thread failed")?;
    Ok(())
}

#[test]
fn changed_records_are_not_continued() -> TestResult {
    for (change, refused) in [
        (
            "UPDATE task_specs SET spec_json=replace(spec_json,'write_output','delete')",
            StoreError::InvalidSpec,
        ),
        (
            "UPDATE task_messages SET message_json='{}'",
            StoreError::NotResumable,
        ),
        ("DELETE FROM task_messages", StoreError::NotResumable),
    ] {
        let case = Case::new()?;
        let (store, id) = case.start(BOTH)?;
        let mut store = case.interrupt(store)?;
        Connection::open(case.database())?.execute(change, [])?;
        let result = store.take_over(&id).map(|_| ()).unwrap_err();
        assert_eq!(result.to_string(), refused.to_string(), "{change}");
        assert_eq!(kinds(&store, &id)?.len(), 1, "{change}");
    }
    Ok(())
}

#[test]
fn a_write_without_a_receipt_is_never_repeated() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    dispatch(&mut store, &id, "write_output")?;
    for _ in 0..2 {
        store = case.interrupt(store)?;
        let result = store.take_over(&id).map(|_| ());
        assert!(matches!(result, Err(StoreError::OutcomeUnknown)));
    }
    let record = store.status(&id)?;
    assert_eq!(record.recorded_state, "outcome_unknown");
    assert_eq!(record.artifact_created, None);
    let last = kinds(&store, &id)?.split_off(3);
    let expected = ["outcome_unknown", "tool_outcome_unknown"].map(|kind| (kind.into(), 1));
    assert_eq!(last, expected);
    Ok(())
}

#[test]
fn an_unfinished_read_is_done_again_in_the_next_generation() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    let unused = store.prepare_intent(&id, 0, "write_output", "write_output", CONTENT)?;
    dispatch(&mut store, &id, "read_input")?;
    let mut store = case.interrupt(store)?;
    let generation = store.take_over(&id)?.generation;
    assert!(matches!(
        store.begin_again(&id, generation + 1),
        Err(StoreError::Conflict)
    ));
    assert_eq!(store.begin_again(&id, generation)?, generation + 1);
    assert!(store.claim(&unused).is_err());
    dispatch(&mut store, &id, "read_input")?;
    report(&mut store, &id, "read_input", ToolResult::Succeeded)?;
    let events = [
        ("started", 1),
        ("approval_granted", 1),
        ("approval_granted", 1),
        ("tool_dispatched", 1),
        ("approval_revoked", 1),
        ("tool_outcome_unknown", 1),
        ("resumed", 2),
        ("approval_granted", 2),
        ("tool_dispatched", 2),
        ("tool_succeeded", 2),
    ];
    assert_eq!(
        kinds(&store, &id)?,
        events.map(|(kind, generation)| (kind.to_owned(), generation))
    );
    let record = store.status(&id)?;
    assert_eq!((record.state.as_str(), record.generation), ("running", 2));
    Ok(())
}

#[test]
fn instructions_are_used_once_in_order() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    let mut other = TaskStore::write(&case.database())?;
    assert!(store.take_instructions(&id)?.is_empty());
    for text in ["first", "second"] {
        other.queue_instruction(&id, text)?;
    }
    other.request_cancel(&id)?;
    assert_eq!(store.take_instructions(&id)?, ["first", "second"]);
    assert!(store.take_instructions(&id)?.is_empty());
    assert!(store.cancel_requested(&id)?);
    let added = ["work", "first", "second"].map(|text| Message::User(text.into()));
    assert_eq!(store.messages(&id)?, added);
    other.queue_instruction(&id, "late")?;
    let generation = store.status(&id)?.generation;
    store.finish(&id, generation, &Err(TaskError::MissingArtifact))?;
    assert!(store.take_instructions(&id)?.is_empty());
    assert_eq!(store.messages(&id)?, added);
    for (task_id, refused) in [
        (id.as_str(), StoreError::Finished),
        ("missing", StoreError::NotFound),
    ] {
        let result = other.queue_instruction(task_id, "later").unwrap_err();
        assert_eq!(result.to_string(), refused.to_string());
    }
    let kinds = kinds(&store, &id)?.into_iter().map(|(kind, _)| kind);
    let expected = [
        "started",
        "instruction_added",
        "instruction_added",
        "failed",
        "instruction_missed",
    ];
    assert!(kinds.eq(expected));
    Ok(())
}

#[test]
fn a_file_left_by_a_failed_write_is_moved_before_resuming() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    dispatch(&mut store, &id, "write_output")?;
    report(&mut store, &id, "write_output", ToolResult::Failed)?;
    let output = case.path("work/output");
    fs::write(&output, "res")?;
    let mut store = case.interrupt(store)?;
    let refused = store.take_over(&id)?.into_progress(None).err();
    assert_eq!(refused.as_ref(), Some(&output));
    assert_eq!(store.status(&id)?.generation, 1);
    fs::remove_file(&output)?;
    let mut store = case.interrupt(store)?;
    assert!(store.take_over(&id)?.into_progress(None).is_ok());
    Ok(())
}

#[test]
fn files_that_changed_are_named() -> TestResult {
    type Change = fn(&Case) -> std::io::Result<()>;
    let changes: [(Change, Option<&str>); 7] = [
        (|_| Ok(()), None),
        (
            |case| fs::write(case.path("work/input"), "changed"),
            Some("work/input"),
        ),
        (
            |case| fs::remove_file(case.path("work/input")),
            Some("work/input"),
        ),
        (
            |case| fs::write(case.path("work/output"), "changed"),
            Some("work/output"),
        ),
        (
            |case| fs::remove_file(case.path("work/output")),
            Some("work/output"),
        ),
        (|case| fs::remove_dir_all(case.path("work")), Some("work")),
        (
            |case| {
                fs::remove_dir_all(case.path("work"))?;
                fs::write(case.path("work"), "")
            },
            Some("work"),
        ),
    ];
    for (change, named) in changes {
        let case = Case::new()?;
        let (mut store, id) = case.start(BOTH)?;
        fs::write(case.path("work/output"), "result")?;
        for tool in BOTH {
            dispatch(&mut store, &id, tool)?;
            report(&mut store, &id, tool, ToolResult::Succeeded)?;
        }
        let mut store = case.interrupt(store)?;
        change(&case)?;
        let progress = store.take_over(&id)?.into_progress(None);
        assert_eq!(progress.err(), named.map(|name| case.path(name)));
        assert_eq!(store.status(&id)?.generation, 1);
    }
    Ok(())
}

#[test]
fn a_source_that_was_not_read_may_change() -> TestResult {
    let case = Case::new()?;
    let (mut store, id) = case.start(BOTH)?;
    dispatch(&mut store, &id, "read_input")?;
    report(&mut store, &id, "read_input", ToolResult::Failed)?;
    let mut store = case.interrupt(store)?;
    fs::write(case.path("work/input"), "changed")?;
    assert!(store.take_over(&id)?.into_progress(None).is_ok());
    Ok(())
}

#[tokio::test]
async fn the_journal_stops_a_run_it_cannot_record() -> TestResult {
    let case = Case::new()?;
    let (store, id) = case.start(BOTH)?;
    let store = Arc::new(Mutex::new(store));
    let journal = TaskJournal::new(store.clone(), id.clone(), CancellationToken::new());
    let message = Message::text("reply");
    assert_eq!(journal.on_message(&message).await, OutcomeAction::Proceed);
    TaskStore::write(&case.database())?.queue_instruction(&id, "more")?;
    assert_eq!(journal.instructions().await?, ["more"]);
    let connection = Connection::open(case.database())?;
    connection.execute("DROP TABLE task_requests", [])?;
    assert!(journal.instructions().await.is_err());
    connection.execute("UPDATE tasks SET recorded_state='failed'", [])?;
    assert!(matches!(
        journal.on_message(&message).await,
        OutcomeAction::Stop(_)
    ));
    Ok(())
}

#[test]
fn a_taken_task_is_running_until_its_store_closes() -> TestResult {
    let case = Case::new()?;
    let (store, id) = case.start(BOTH)?;
    let mut store = case.interrupt(store)?;
    let reader = TaskStore::read(&case.database())?;
    assert_eq!(reader.status(&id)?.state, INTERRUPTED);
    store.take_over(&id)?;
    assert_eq!(reader.status(&id)?.state, "running");
    drop(store);
    assert_eq!(reader.status(&id)?.state, INTERRUPTED);
    Ok(())
}
