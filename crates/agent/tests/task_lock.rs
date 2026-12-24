use agent_platform_agent::{
    store::{INTERRUPTED, StoreError, TaskStore},
    task::TaskError,
};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn database(directory: &TempDir) -> PathBuf {
    directory.path().join("tasks.sqlite3")
}

fn state_of(path: &Path, task_id: &str) -> Result<String, StoreError> {
    Ok(TaskStore::read(path)?.status(task_id)?.state)
}

#[test]
fn a_new_task_is_held_until_its_store_closes() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = database(&directory);
    let mut store = TaskStore::open(&path)?;
    let (first, generation) = store.start()?;
    let second = store.start()?.0;
    let mut other = TaskStore::write(&path)?;
    for task_id in [&first, &second] {
        assert_eq!(state_of(&path, task_id)?, "running");
        assert!(matches!(other.lock_task(task_id), Err(StoreError::Busy)));
    }
    store.finish(&first, generation, &Err(TaskError::MissingArtifact))?;
    drop(store);
    assert_eq!(state_of(&path, &first)?, "failed");
    let record = TaskStore::read(&path)?.status(&second)?;
    assert_eq!(record.state, INTERRUPTED);
    assert_eq!(record.recorded_state, "running");
    other.lock_task(&second)?;
    assert_eq!(state_of(&path, &second)?, "running");
    Ok(())
}

#[test]
fn an_unknown_task_leaves_no_lock_file() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut store = TaskStore::open(&database(&directory))?;
    assert!(matches!(
        store.lock_task("../outside"),
        Err(StoreError::NotFound)
    ));
    assert!(!directory.path().join("locks").exists());
    Ok(())
}

#[test]
fn a_task_that_cannot_be_locked_is_not_saved() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = database(&directory);
    let locks = directory.path().join("locks");
    let mut store = TaskStore::open(&path)?;
    std::fs::write(&locks, "")?;
    assert!(matches!(store.start(), Err(StoreError::Lock(_))));
    let count: i64 =
        rusqlite::Connection::open(&path)?
            .query_row("SELECT count(*) FROM tasks", [], |row| row.get(0))?;
    assert_eq!(count, 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linked_lock_directory_is_refused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let elsewhere = tempfile::tempdir()?;
    let mut store = TaskStore::open(&database(&directory))?;
    std::os::unix::fs::symlink(elsewhere.path(), directory.path().join("locks"))?;
    assert!(matches!(store.start(), Err(StoreError::Lock(_))));
    assert_eq!(std::fs::read_dir(elsewhere.path())?.count(), 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_lock_that_cannot_be_checked_is_an_error() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = database(&directory);
    let task_id = TaskStore::open(&path)?.start()?.0;
    let locks = directory.path().join("locks");
    std::fs::remove_dir_all(&locks)?;
    assert_eq!(state_of(&path, &task_id)?, INTERRUPTED);
    std::fs::write(&locks, "")?;
    assert!(matches!(
        state_of(&path, &task_id),
        Err(StoreError::Lock(_))
    ));
    Ok(())
}
