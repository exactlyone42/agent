use crate::prelude::*;
use crate::store::backup::create_backup;

const FIRST_SCHEMA: &str = include_str!("../../../../sql/store_v1.sql");
const UPGRADES: [&str; (SCHEMA_VERSION - FIRST_SCHEMA_VERSION) as usize] = [
    include_str!("../../../../sql/store_v2.sql"),
    include_str!("../../../../sql/store_v3.sql"),
    include_str!("../../../../sql/store_v4.sql"),
];

pub(crate) fn migrate(connection: &mut Connection, path: &Path) -> Result<(), StoreError> {
    connection.pragma_update(None, PRAGMA_FOREIGN_KEYS, false)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version = match stored_versions(&transaction)? {
        (UNSET_APPLICATION_ID, UNSET_USER_VERSION) => return install(transaction),
        (APPLICATION_ID, SCHEMA_VERSION) => return Ok(()),
        (APPLICATION_ID, version @ FIRST_SCHEMA_VERSION..SCHEMA_VERSION) => version,
        _ => return Err(StoreError::Incompatible),
    };
    let backup = create_backup(&transaction, path, version)?;
    let upgraded = upgrade(transaction, version);
    if upgraded.is_err() {
        std::fs::remove_file(backup).map_err(BackupError::from)?;
    }
    upgraded
}

fn install(transaction: Transaction<'_>) -> Result<(), StoreError> {
    let tables: i64 = transaction.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
        [],
        |r| r.get(0),
    )?;
    if tables != 0 {
        return Err(StoreError::Incompatible);
    }
    transaction.execute_batch(FIRST_SCHEMA)?;
    transaction.pragma_update(None, PRAGMA_APPLICATION_ID, APPLICATION_ID)?;
    upgrade(transaction, FIRST_SCHEMA_VERSION)
}

fn upgrade(transaction: Transaction<'_>, version: i64) -> Result<(), StoreError> {
    for script in UPGRADES
        .iter()
        .skip((version - FIRST_SCHEMA_VERSION) as usize)
    {
        transaction.execute_batch(script)?;
    }
    transaction.pragma_update(None, PRAGMA_USER_VERSION, SCHEMA_VERSION)?;
    transaction.commit()?;
    Ok(())
}
