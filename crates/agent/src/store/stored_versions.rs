use crate::prelude::*;

pub(crate) fn stored_versions(connection: &Connection) -> rusqlite::Result<(i64, i64)> {
    let application = connection.pragma_query_value(None, PRAGMA_APPLICATION_ID, |r| r.get(0))?;
    let version = connection.pragma_query_value(None, PRAGMA_USER_VERSION, |r| r.get(0))?;
    Ok((application, version))
}
