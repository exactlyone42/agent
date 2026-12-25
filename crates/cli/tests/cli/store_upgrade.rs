use crate::compile_fixture::compile_fixture;
use crate::old_store::{OldStore, SAVED_TASK, shorten};
use crate::run_each::run_each;
use crate::sync_pipes::SyncPipes;

const DATABASE: &str = "tasks.sqlite3";

#[test]
fn a_killed_upgrade_keeps_old_tasks_and_can_run_again() {
    run_each(
        [
            ("tasks.sqlite3.v3.partial", 0),
            ("tasks.sqlite3.v3.partial", 1),
            ("tasks.sqlite3-wal", 0),
        ],
        |(stop_at, earlier_writes)| {
            let old = OldStore::new();
            let library = compile_fixture(old.case.root());
            let mut command = old.run_task();
            let mut sync =
                SyncPipes::attach(&mut command, &library, &old.case.state().join(stop_at));
            let mut running = old.case.spawn(command);
            for _ in 0..earlier_writes {
                assert!(sync.reached(&mut running), "{stop_at} was not written");
                sync.release();
            }
            assert!(sync.reached(&mut running), "{stop_at} was not written");
            running.signal(libc::SIGKILL);
            assert_eq!(running.finish().signal(), Some(libc::SIGKILL));
            old.check_saved_task();
            old.case.execute(old.run_task());
            assert_eq!(old.version(), 4);
            old.check_saved_task();
            let files = old.files();
            assert!(
                files.iter().all(|name| !name.contains("partial")),
                "{files:?}"
            );
            let backups = files
                .iter()
                .filter(|name| name.ends_with(".backup"))
                .count();
            assert!(backups >= 1, "{files:?}");
        },
    );
}

#[test]
fn a_damaged_backup_stops_the_upgrade() {
    let lost_event = format!("DELETE FROM events WHERE task_id='{SAVED_TASK}' AND seq=2");
    run_each(
        [
            ("intact", ""),
            ("shortened", ""),
            ("lost_event", &lost_event),
            ("other_version", "PRAGMA user_version=2"),
            ("other_program", "PRAGMA application_id=1"),
            (
                "broken_value",
                "PRAGMA ignore_check_constraints=1; UPDATE tasks SET recorded_state='unknown'",
            ),
        ],
        |(damage, statements)| {
            let old = OldStore::new();
            let changed = old.copy_changed_by(statements);
            if damage == "shortened" {
                shorten(&changed);
            }
            let library = compile_fixture(old.case.root());
            let mut command = old.run_task();
            let mut sync = SyncPipes::attach(&mut command, &library, &old.partial());
            let mut running = old.case.spawn(command);
            assert!(sync.reached(&mut running), "backup was not written");
            std::fs::copy(&changed, old.partial()).expect("damage the backup");
            sync.release();
            sync.release();
            let outcome = running.finish();
            old.check_saved_task();
            if damage == "intact" {
                assert_eq!(old.version(), 4);
                return;
            }
            assert_eq!(outcome.code(), Some(1), "{}", outcome.stderr);
            assert_eq!(outcome.error_code(), "database_backup_failed");
            assert!(outcome.stderr.contains("備份"), "{}", outcome.stderr);
            assert_eq!(old.version(), 3);
            assert_eq!(old.files(), [DATABASE]);
        },
    );
}

#[test]
fn a_full_disk_stops_the_upgrade_and_keeps_old_tasks() {
    run_each(
        [
            ("tasks.sqlite3.v3.partial", "database_backup_failed"),
            ("tasks.sqlite3-wal", "database_failed"),
        ],
        |(full, code)| {
            let old = OldStore::new();
            let mut command = old.run_task();
            command
                .env("LD_PRELOAD", compile_fixture(old.case.root()))
                .env("AGENT_TEST_DISK_FULL", old.case.state().join(full));
            let outcome = old.case.execute(command);
            assert_eq!(outcome.code(), Some(1), "{}", outcome.stderr);
            assert_eq!(outcome.error_code(), code);
            old.check_saved_task();
            assert_eq!(old.version(), 3);
            assert_eq!(old.files(), [DATABASE]);
        },
    );
}
