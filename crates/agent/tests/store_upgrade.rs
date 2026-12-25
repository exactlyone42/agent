use agent_platform_agent::store::{BackupError, Claim, PreparedIntent, StoreError, TaskStore};
use rusqlite::{Connection, params};
use std::{
    collections::BTreeMap,
    io::ErrorKind,
    path::{Path, PathBuf},
    thread::{sleep, spawn},
    time::{Duration, Instant},
};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const DATABASE: &str = "tasks.sqlite3";
const APPLICATION_ID: i64 = 0x41504754;
const LATEST_VERSION: i64 = 4;
const SCHEMAS: [&str; 3] = [
    include_str!("../../../sql/store_v1.sql"),
    include_str!("../../../sql/store_v2.sql"),
    include_str!("../../../sql/store_v3.sql"),
];
const LATEST_SCHEMA: &str = include_str!("../../../sql/store_v4.sql");
const APPROVALS: [(&str, &str, i64, i64); 5] = [
    ("valid", "approved", 600, 1),
    ("expired", "approved", -60, 1),
    ("denied", "denied", 600, 1),
    ("revoked", "revoked", 600, 1),
    ("spent", "approved", 600, 0),
];

struct OldStore {
    directory: TempDir,
    version: usize,
}

impl OldStore {
    fn new(version: usize) -> Result<Self, Box<dyn std::error::Error>> {
        let old = Self {
            directory: tempfile::tempdir()?,
            version,
        };
        let connection = Connection::open(old.path())?;
        connection.pragma_update(None, "foreign_keys", false)?;
        connection.execute_batch(&SCHEMAS[..version].concat())?;
        connection.execute_batch(
            "INSERT INTO tasks(task_id,recorded_state,last_seq) VALUES ('done','succeeded',2),('open','running',1);
             INSERT INTO events(event_id,task_id,seq,event_type) VALUES ('d1','done',1,'started'),('d2','done',2,'succeeded'),('o1','open',1,'started');",
        )?;
        if version > 1 {
            old.save_approvals(&connection)?;
        }
        connection.pragma_update(None, "application_id", APPLICATION_ID)?;
        connection.pragma_update(None, "user_version", version as i64)?;
        connection.execute_batch("PRAGMA journal_mode=WAL")?;
        Ok(old)
    }

    fn save_approvals(&self, connection: &Connection) -> rusqlite::Result<()> {
        let (column, value) = if self.version > 2 {
            (",step_id", ",0")
        } else {
            ("", "")
        };
        connection.execute_batch(
            "INSERT INTO task_specs(task_id,spec_json,spec_hash) VALUES ('open','{}','spec-hash')",
        )?;
        for (name, status, seconds, uses) in APPROVALS {
            connection.execute(
                &format!("INSERT INTO tool_intents(intent_id,task_id,generation,call_id,tool_name,tool_version,args_json,args_hash,scope_path,status{column})
                 VALUES (?1,'open',1,?1,'write_output',1,'{{}}','args-hash','/test/output','prepared'{value})"),
                [name],
            )?;
            connection.execute(
                "INSERT INTO approvals(approval_id,intent_id,spec_revision,policy_revision,spec_hash,args_hash,tool_version,status,decision_source,expires_at,uses_remaining)
                 VALUES (?1,?1,1,1,'spec-hash','args-hash',1,?2,'task_policy',unixepoch()+?3,?4)",
                params![name, status, seconds, uses],
            )?;
        }
        Ok(())
    }

    fn path(&self) -> PathBuf {
        self.directory.path().join(DATABASE)
    }

    fn partial(&self) -> PathBuf {
        self.directory
            .path()
            .join(format!("{DATABASE}.v{}.partial", self.version))
    }

    fn files(&self) -> std::io::Result<Vec<String>> {
        let mut names = std::fs::read_dir(self.directory.path())?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<std::io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }

    fn backups(&self) -> std::io::Result<Vec<PathBuf>> {
        let prefix = format!("{DATABASE}.v{}-", self.version);
        Ok(self
            .files()?
            .iter()
            .filter(|name| name.starts_with(&prefix) && name.ends_with(".backup"))
            .map(|name| self.directory.path().join(name))
            .collect())
    }

    fn put_back(&self, backup: &Path) -> std::io::Result<()> {
        for name in self.files()? {
            let ending = name.strip_prefix(DATABASE);
            if let Some(ending @ ("" | "-wal" | "-shm")) = ending {
                let kept = self.directory.path().join(format!("kept-v4{ending}"));
                std::fs::rename(self.directory.path().join(&name), kept)?;
            }
        }
        std::fs::copy(backup, self.path()).map(drop)
    }
}

fn version_of(path: &Path) -> rusqlite::Result<i64> {
    Connection::open(path)?.pragma_query_value(None, "user_version", |r| r.get(0))
}

fn row_counts(path: &Path) -> rusqlite::Result<BTreeMap<String, i64>> {
    let connection = Connection::open(path)?;
    let mut tables = connection.prepare("SELECT name FROM sqlite_schema WHERE type='table'")?;
    let names = tables
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    names
        .into_iter()
        .map(|name| {
            let count =
                connection.query_row(&format!("SELECT count(*) FROM {name}"), [], |r| r.get(0))?;
            Ok((name, count))
        })
        .collect()
}

fn approval_rows(path: &Path) -> rusqlite::Result<Vec<(String, String, i64, i64)>> {
    Connection::open(path)?
        .prepare("SELECT approval_id,status,expires_at,uses_remaining FROM approvals ORDER BY 1")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect()
}

fn claim(store: &mut TaskStore, name: &str) -> Result<Claim, StoreError> {
    store.claim(&PreparedIntent {
        intent_id: name.into(),
        approval_id: name.into(),
        task_id: "open".into(),
        call_id: name.into(),
        args_hash: "args-hash".into(),
        spec_revision: 1,
    })
}

#[test]
fn every_old_version_is_upgraded_after_a_checked_backup() -> TestResult {
    for version in 1..=SCHEMAS.len() {
        let old = OldStore::new(version)?;
        #[cfg(unix)]
        std::fs::set_permissions(
            old.path(),
            std::os::unix::fs::PermissionsExt::from_mode(0o600),
        )?;
        let before = row_counts(&old.path())?;
        let store = TaskStore::open(&old.path())?;
        assert_eq!(store.status("done")?.recorded_state, "succeeded");
        assert_eq!(store.events("done", 0)?.len(), 2);
        drop(store);
        assert_eq!(version_of(&old.path())?, LATEST_VERSION);
        let after = row_counts(&old.path())?;
        assert!(before.iter().all(|(table, rows)| after[table] == *rows));
        let violations: i64 = Connection::open(old.path())?.query_row(
            "SELECT count(*) FROM pragma_foreign_key_check",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(violations, 0);
        let backups = old.backups()?;
        assert_eq!(backups.len(), 1, "{:?}", old.files()?);
        assert_eq!(version_of(&backups[0])?, version as i64);
        assert_eq!(row_counts(&backups[0])?, before);
        assert_eq!(
            std::fs::metadata(&backups[0])?.permissions(),
            std::fs::metadata(old.path())?.permissions()
        );
        assert!(!old.partial().exists());
    }
    Ok(())
}

#[test]
fn a_program_that_only_reads_can_show_every_old_version() -> TestResult {
    for version in 1..=SCHEMAS.len() {
        let old = OldStore::new(version)?;
        let store = TaskStore::read(&old.path())?;
        let events = store.events("done", 0)?;
        assert_eq!(events.len(), 2, "version {version}");
        assert!(events.iter().all(|event| event.model_call.is_none()));
        assert_eq!(store.result("done")?.assistant_message, None);
        drop(store);
        assert_eq!(version_of(&old.path())?, version as i64);
    }
    Ok(())
}

#[test]
fn a_new_database_needs_no_backup() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join(DATABASE);
    drop(TaskStore::open(&path)?);
    assert_eq!(version_of(&path)?, LATEST_VERSION);
    assert_eq!(std::fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

#[test]
fn a_restored_backup_has_the_same_rows_and_revives_no_permission() -> TestResult {
    let old = OldStore::new(3)?;
    let before = row_counts(&old.path())?;
    let mut approvals = approval_rows(&old.path())?;
    for (_, _, _, uses) in &mut approvals {
        *uses = 0;
    }
    let mut upgraded = TaskStore::open(&old.path())?;
    assert_eq!(claim(&mut upgraded, "valid")?, Claim::Granted);
    upgraded.start()?;
    drop(upgraded);
    old.put_back(&old.backups()?[0])?;
    assert_eq!(version_of(&old.path())?, 3);
    assert_eq!(row_counts(&old.path())?, before);
    assert_eq!(approval_rows(&old.path())?, approvals);
    let mut reopened = TaskStore::open(&old.path())?;
    for (name, ..) in APPROVALS {
        assert_eq!(claim(&mut reopened, name)?, Claim::Denied, "{name}");
    }
    assert_eq!(old.backups()?.len(), 2);
    Ok(())
}

#[test]
fn a_locked_database_is_left_at_the_old_version() -> TestResult {
    let old = OldStore::new(3)?;
    let holder = Connection::open(old.path())?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let start = Instant::now();
    let refused = TaskStore::open(&old.path());
    assert!(matches!(refused, Err(StoreError::Database(_))));
    assert!(start.elapsed() >= Duration::from_millis(400));
    holder.execute_batch("ROLLBACK")?;
    drop(holder);
    assert_eq!(old.files()?, [DATABASE]);
    assert_eq!(version_of(&old.path())?, 3);
    assert_eq!(TaskStore::read(&old.path())?.events("done", 0)?.len(), 2);
    Ok(())
}

#[test]
fn a_failed_upgrade_keeps_the_old_data_and_no_backup() -> TestResult {
    let old = OldStore::new(3)?;
    Connection::open(old.path())?.execute_batch("CREATE TABLE events_v4 (value TEXT)")?;
    let before = row_counts(&old.path())?;
    let refused = TaskStore::open(&old.path());
    assert!(matches!(refused, Err(StoreError::Database(_))));
    assert_eq!(old.files()?, [DATABASE]);
    assert_eq!(version_of(&old.path())?, 3);
    assert_eq!(row_counts(&old.path())?, before);
    assert_eq!(TaskStore::read(&old.path())?.events("done", 0)?.len(), 2);
    Ok(())
}

#[test]
fn an_unfinished_copy_from_an_earlier_run_is_replaced() -> TestResult {
    let old = OldStore::new(3)?;
    std::fs::write(old.partial(), "half a copy")?;
    drop(TaskStore::open(&old.path())?);
    assert_eq!(version_of(&old.path())?, LATEST_VERSION);
    assert!(!old.partial().exists());
    assert_eq!(old.backups()?.len(), 1);
    Ok(())
}

#[test]
fn a_copy_that_cannot_be_started_stops_the_upgrade() -> TestResult {
    let old = OldStore::new(3)?;
    std::fs::create_dir(old.partial())?;
    assert!(matches!(
        TaskStore::open(&old.path()),
        Err(StoreError::Backup(BackupError::File(error))) if error.kind() != ErrorKind::AlreadyExists
    ));
    assert_eq!(version_of(&old.path())?, 3);
    assert!(old.backups()?.is_empty());
    Ok(())
}

#[test]
fn an_upgrade_finished_by_another_program_is_not_repeated() -> TestResult {
    let old = OldStore::new(3)?;
    let other = Connection::open(old.path())?;
    other.pragma_update(None, "foreign_keys", false)?;
    other.pragma_update(None, "synchronous", "OFF")?;
    other.execute_batch("BEGIN IMMEDIATE")?;
    other.execute_batch(LATEST_SCHEMA)?;
    other.pragma_update(None, "user_version", LATEST_VERSION)?;
    let path = old.path();
    let waiting = spawn(move || TaskStore::open(&path).map(drop));
    sleep(Duration::from_millis(100));
    other.execute_batch("COMMIT")?;
    waiting.join().expect("waiting program")?;
    drop(other);
    assert_eq!(old.files()?, [DATABASE]);
    assert_eq!(version_of(&old.path())?, LATEST_VERSION);
    Ok(())
}

#[test]
fn version_four_accepts_later_records_and_refuses_broken_ones() -> TestResult {
    let old = OldStore::new(3)?;
    drop(TaskStore::open(&old.path())?);
    let connection = Connection::open(old.path())?;
    connection.pragma_update(None, "foreign_keys", true)?;
    for accepted in [
        "UPDATE tasks SET stop_reason='completed' WHERE task_id='done'",
        "INSERT INTO events(event_id,task_id,seq,event_type) VALUES ('o2','open',2,'later_event')",
        "INSERT INTO tool_intents(intent_id,task_id,generation,call_id,tool_name,tool_version,args_json,args_hash,scope_path,status,step_id) VALUES ('later','open',1,'later','later_tool',2,'{}','h','/test','prepared',1)",
        "INSERT INTO approvals(approval_id,intent_id,spec_revision,policy_revision,spec_hash,args_hash,tool_version,status,decision_source,expires_at,uses_remaining) VALUES ('later','later',1,1,'h','h',2,'approved','task_policy',0,1)",
        "INSERT INTO task_messages(task_id,position,generation,message_json) VALUES ('open',1,1,'{}')",
        "INSERT INTO model_calls(call_id,task_id,generation,step_id,attempt,outcome,duration_ms) VALUES ('m1','open',1,0,1,'replied',5)",
        "INSERT INTO task_requests(task_id,kind) VALUES ('open','cancel')",
        "INSERT INTO task_requests(task_id,kind,body) VALUES ('open','instruct','more')",
        "INSERT INTO file_changes(task_id,intent_id,generation,path,change) VALUES ('open','later',1,'/test','created')",
        "INSERT INTO file_reads(task_id,path,generation,content_hash) VALUES ('open','/test',1,'h')",
    ] {
        assert_eq!(connection.execute(accepted, [])?, 1, "{accepted}");
    }
    let usage: (Option<i64>, Option<i64>) = connection.query_row(
        "SELECT input_tokens,output_tokens FROM model_calls",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    assert_eq!(usage, (None, None));
    let waiting: i64 = connection.query_row(
        "SELECT count(*) FROM task_requests WHERE handled_at IS NULL",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(waiting, 2);
    for refused in [
        "UPDATE tasks SET stop_reason=''",
        "UPDATE events SET event_type=''",
        "UPDATE tool_intents SET tool_name=''",
        "UPDATE tool_intents SET tool_version=0",
        "UPDATE approvals SET tool_version=0",
        "UPDATE task_messages SET message_json='{'",
        "UPDATE task_messages SET position=0",
        "UPDATE model_calls SET outcome=''",
        "UPDATE model_calls SET duration_ms=-1",
        "UPDATE model_calls SET attempt=0",
        "UPDATE model_calls SET input_tokens=-1",
        "UPDATE model_calls SET output_tokens=-1",
        "UPDATE task_requests SET kind=''",
        "UPDATE task_requests SET body=''",
        "UPDATE file_changes SET change=''",
        "UPDATE file_changes SET path=''",
        "UPDATE file_reads SET content_hash=''",
        "INSERT INTO task_messages(task_id,position,generation,message_json) VALUES ('open',1,2,'{}')",
        "INSERT INTO task_messages(task_id,position,generation,message_json) VALUES ('missing',1,1,'{}')",
        "INSERT INTO task_requests(task_id,kind) VALUES ('missing','cancel')",
    ] {
        assert!(connection.execute(refused, []).is_err(), "{refused}");
    }
    Ok(())
}
