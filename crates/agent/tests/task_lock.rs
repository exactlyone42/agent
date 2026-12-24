use agent_platform_agent::{
    store::{INTERRUPTED, StoreError, TaskStore},
    task::TaskError,
};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const DATABASE_ENV: &str = "AGENT_TEST_LOCK_DATABASE";
const TASK_ENV: &str = "AGENT_TEST_LOCK_TASK";
const HELD: &str = "the task is held";
const BUSY: &str = "the task is busy";
const CONTENDERS: usize = 8;
const ENDING_TASKS: usize = 40;

fn database(directory: &TempDir) -> PathBuf {
    directory.path().join("tasks.sqlite3")
}

fn state_of(path: &Path, task_id: &str) -> Result<String, StoreError> {
    Ok(TaskStore::read(path)?.status(task_id)?.state)
}

fn contend(path: OsString) -> TestResult {
    let mut store = TaskStore::write(Path::new(&path))?;
    let answer = match store.lock_task(&std::env::var(TASK_ENV)?) {
        Ok(()) => HELD,
        Err(StoreError::Busy) => BUSY,
        Err(error) => return Err(error.into()),
    };
    println!("\n{answer}");
    std::io::stdin().read_to_end(&mut Vec::new())?;
    Ok(())
}

struct Contender {
    child: Child,
    holds: bool,
}

impl Contender {
    fn ask(path: &Path, task_id: &str) -> std::io::Result<Child> {
        Command::new(std::env::current_exe()?)
            .args(["--exact", "one_process_at_a_time_holds_a_task"])
            .arg("--nocapture")
            .env(DATABASE_ENV, path)
            .env(TASK_ENV, task_id)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
    }

    fn answer(mut child: Child) -> Result<Self, Box<dyn std::error::Error>> {
        let output = child.stdout.as_mut().ok_or("no output")?;
        let answer = BufReader::new(output)
            .lines()
            .map_while(Result::ok)
            .find(|line| line == HELD || line == BUSY)
            .ok_or("no answer")?;
        Ok(Self {
            child,
            holds: answer == HELD,
        })
    }

    fn kill(mut self) -> std::io::Result<()> {
        self.child.kill()?;
        self.child.wait().map(drop)
    }
}

#[test]
fn one_process_at_a_time_holds_a_task() -> TestResult {
    if let Some(path) = std::env::var_os(DATABASE_ENV) {
        return contend(path);
    }
    let directory = tempfile::tempdir()?;
    let path = database(&directory);
    let task_id = TaskStore::open(&path)?.start()?.0;
    let children: Vec<_> = (0..CONTENDERS)
        .map(|_| Contender::ask(&path, &task_id))
        .collect::<Result<_, _>>()?;
    let contenders: Vec<_> = children
        .into_iter()
        .map(Contender::answer)
        .collect::<Result<_, _>>()?;
    let (mut holders, others): (Vec<_>, Vec<_>) = contenders
        .into_iter()
        .partition(|contender| contender.holds);
    let count = holders.len();
    let while_held = state_of(&path, &task_id)?;
    for other in others {
        other.kill()?;
    }
    let after_others = state_of(&path, &task_id)?;
    let holder = holders.pop().ok_or("nobody holds the task")?;
    holder.kill()?;
    let after_holder = state_of(&path, &task_id)?;
    let next = Contender::answer(Contender::ask(&path, &task_id)?)?;
    let next_holds = next.holds;
    next.kill()?;
    assert_eq!(count, 1);
    assert_eq!([while_held, after_others], ["running", "running"]);
    assert_eq!(after_holder, INTERRUPTED);
    assert!(next_holds);
    Ok(())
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
fn a_task_that_ends_during_a_listing_is_not_interrupted() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = database(&directory);
    let mut running = Vec::new();
    for _ in 0..ENDING_TASKS {
        let mut store = TaskStore::open(&path)?;
        let (task_id, generation) = store.start()?;
        running.push((store, task_id, generation));
    }
    let reader = TaskStore::read(&path)?;
    let before = reader.list(None)?;
    let ending = std::thread::spawn(move || {
        running
            .into_iter()
            .try_for_each(|(mut store, task_id, generation)| {
                store.finish(&task_id, generation, &Err(TaskError::MissingArtifact))
            })
    });
    let mut during = Vec::new();
    while !ending.is_finished() {
        during.extend(reader.list(None)?);
    }
    ending.join().map_err(|_| "the ending thread failed")??;
    let after = reader.list(None)?;
    assert!(before.iter().all(|task| task.record.state == "running"));
    assert!(during.iter().all(|task| task.record.state != INTERRUPTED));
    assert!(after.iter().all(|task| task.record.state == "failed"));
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
