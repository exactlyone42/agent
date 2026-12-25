use crate::prelude::*;
use crate::store::sqlite_settings::USES_SPENT;
use rusqlite::types::ValueRef;

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("could not write or read the backup database")]
    Database(#[from] rusqlite::Error),
    #[error("could not create, rename or remove the backup file")]
    File(#[from] io::Error),
    #[error("the backup does not match the task database")]
    Mismatch,
}

pub(crate) fn create_backup(
    source: &Connection,
    path: &Path,
    version: i64,
) -> Result<PathBuf, BackupError> {
    let partial = beside(path, &format!(".v{version}.partial"));
    let backup = beside(path, &format!(".v{version}-{}.backup", Uuid::new_v4()));
    remove_if_present(&partial)?;
    let checked = copy_and_check(source, path, &partial, version)
        .and_then(|()| Ok(std::fs::rename(&partial, &backup)?));
    if checked.is_err() {
        remove_if_present(&partial)?;
    }
    checked.map(|()| backup)
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn copy_and_check(
    source: &Connection,
    path: &Path,
    partial: &Path,
    version: i64,
) -> Result<(), BackupError> {
    let permissions = std::fs::metadata(path)?.permissions();
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(partial)?
        .set_permissions(permissions)?;
    let target = ValueRef::Text(partial.as_os_str().as_encoded_bytes());
    open_connection(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?
        .execute("VACUUM INTO ?1", [ToSqlOutput::Borrowed(target)])?;
    if version > FIRST_SCHEMA_VERSION {
        open_connection(partial, OpenFlags::SQLITE_OPEN_READ_WRITE)?
            .execute("UPDATE approvals SET uses_remaining=?1", [USES_SPENT])?;
    }
    let copy = open_connection(partial, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let health: String = copy.pragma_query_value(None, "integrity_check", |r| r.get(0))?;
    if health != "ok"
        || stored_versions(&copy)? != stored_versions(source)?
        || row_counts(&copy)? != row_counts(source)?
    {
        return Err(BackupError::Mismatch);
    }
    Ok(())
}

fn row_counts(connection: &Connection) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut tables =
        connection.prepare("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")?;
    tables
        .query_map([], |r| r.get::<_, String>(0))?
        .map(|name| {
            let name = name?;
            let query = format!("SELECT count(*) FROM \"{}\"", name.replace('"', "\"\""));
            let rows = connection.query_row(&query, [], |r| r.get(0))?;
            Ok((name, rows))
        })
        .collect()
}
