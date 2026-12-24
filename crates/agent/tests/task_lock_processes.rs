use agent_platform_agent::store::{INTERRUPTED, StoreError, TaskStore};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Child, Command, Stdio},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const DATABASE_ENV: &str = "AGENT_TEST_LOCK_DATABASE";
const TASK_ENV: &str = "AGENT_TEST_LOCK_TASK";
const HELD: &str = "the task is held";
const BUSY: &str = "the task is busy";
const CONTENDERS: usize = 8;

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
    let path = directory.path().join("tasks.sqlite3");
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
