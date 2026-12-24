use agent_platform_agent::{
    store::{INTERRUPTED, StoreError, TaskStore},
    task::TaskError,
};
use std::fs::File;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn a_request_reaches_only_its_own_running_task() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("tasks.sqlite3");
    let mut store = TaskStore::open(&path)?;
    let running = store.start()?.0;
    let (ended, generation) = store.start()?;
    store.finish(&ended, generation, &Err(TaskError::MissingArtifact))?;
    let mut other = TaskStore::write(&path)?;
    assert!(!store.cancel_requested(&running)?);
    other.request_cancel(&ended)?;
    other.request_cancel(&running)?;
    assert!(store.cancel_requested(&running)?);
    assert!(!store.cancel_requested(&ended)?);
    assert!(matches!(
        other.request_cancel("missing"),
        Err(StoreError::NotFound)
    ));
    Ok(())
}

#[test]
fn only_a_task_without_a_running_process_is_closed_from_outside() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("tasks.sqlite3");
    let mut store = TaskStore::open(&path)?;
    let running = store.start()?.0;
    let (ended, generation) = store.start()?;
    store.finish(&ended, generation, &Err(TaskError::MissingArtifact))?;
    let mut other = TaskStore::write(&path)?;
    assert_eq!(other.cancel_interrupted(&running)?.state, "running");
    assert_eq!(other.cancel_interrupted(&ended)?.state, "failed");
    drop(store);
    let probe = File::open(directory.path().join(format!("locks/{running}.lock")))?;
    probe.lock_shared()?;
    assert_eq!(other.cancel_interrupted(&running)?.state, INTERRUPTED);
    drop(probe);
    let record = other.cancel_interrupted(&running)?;
    assert_eq!(record.recorded_state, "cancelled");
    assert_eq!(record.state, "cancelled");
    assert_eq!(record.artifact_created, None);
    assert_eq!(record.last_seq, 2);
    Ok(())
}
