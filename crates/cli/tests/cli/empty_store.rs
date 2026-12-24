use crate::case::Case;
use crate::open_database::open_database;
use crate::set_mode::set_mode;
use agent_platform_agent::store::TaskStore;
use rusqlite::Connection;

pub fn empty_store() -> (Case, Connection) {
    let case = Case::new();
    std::fs::create_dir(case.state()).expect("state directory");
    set_mode(&case.state(), 0o700);
    TaskStore::open(&case.database()).expect("empty task database");
    let database = open_database(&case.database());
    (case, database)
}
