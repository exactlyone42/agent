use crate::prelude::*;
use crate::store::{approval_limits::EXPECTED_ROWS_CHANGED, sqlite_settings::ORIGINALS_DIRECTORY};
use crate::task::EditArgs;

pub(crate) struct FileEdit {
    pub(crate) path: String,
    pub(crate) before_hash: String,
    pub(crate) after_hash: String,
    pub(crate) args: EditArgs,
}

pub(crate) struct UnconfirmedEdit {
    pub(crate) path: String,
    pub(crate) before_hash: String,
}

pub(crate) fn record_change(
    transaction: &Transaction<'_>,
    intent_id: &str,
    after_hash: &str,
) -> Result<(), StoreError> {
    let added = transaction.execute(
        "INSERT INTO file_changes(task_id,intent_id,generation,path,change,before_hash,after_hash,original_path)
         SELECT i.task_id,i.intent_id,i.generation,i.scope_path,'edited',r.content_hash,?2,?3||'/'||r.content_hash
         FROM tool_intents i JOIN file_reads r ON r.task_id=i.task_id AND r.path=i.scope_path
         WHERE i.intent_id=?1",
        params![intent_id, after_hash, ORIGINALS_DIRECTORY],
    )?;
    if added != EXPECTED_ROWS_CHANGED {
        return Err(StoreError::Conflict);
    }
    Ok(())
}

impl TaskStore {
    pub(crate) fn file_edits(&self, task_id: &str) -> Result<Vec<FileEdit>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT c.path, c.before_hash, c.after_hash, i.args_json
             FROM file_changes c JOIN tool_intents i USING(intent_id)
             WHERE c.task_id=?1 ORDER BY c.change_id",
        )?;
        let mut rows = query.query([task_id])?;
        let mut edits = Vec::new();
        while let Some(row) = rows.next()? {
            let args: String = row.get("args_json")?;
            edits.push(FileEdit {
                path: row.get("path")?,
                before_hash: row.get("before_hash")?,
                after_hash: row.get("after_hash")?,
                args: serde_json::from_str(&args).map_err(|_| StoreError::InvalidToolCall)?,
            });
        }
        Ok(edits)
    }

    pub(crate) fn unconfirmed_edits(
        &self,
        task_id: &str,
    ) -> Result<Vec<UnconfirmedEdit>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT i.scope_path, r.content_hash FROM tool_intents i
             JOIN file_reads r ON r.task_id=i.task_id AND r.path=i.scope_path
             WHERE i.task_id=?1 AND i.tool_name=?2 AND i.status IN (?3, ?4)",
        )?;
        let edits = query.query_map(
            params![
                task_id,
                EDIT_FILE_TOOL,
                IntentStatus::Dispatched,
                IntentStatus::OutcomeUnknown
            ],
            |r| {
                Ok(UnconfirmedEdit {
                    path: r.get("scope_path")?,
                    before_hash: r.get("content_hash")?,
                })
            },
        )?;
        Ok(edits.collect::<Result<_, _>>()?)
    }

    pub(crate) fn original_file(&self, content_hash: &str) -> Option<PathBuf> {
        let state = Path::new(self.connection.path()?).parent()?;
        Some(state.join(ORIGINALS_DIRECTORY).join(content_hash))
    }
}
