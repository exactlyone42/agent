use crate::prelude::*;
use crate::task::WriteArgs;

pub(crate) struct WrittenFile {
    pub(crate) path: String,
    pub(crate) confirmed_content: Option<String>,
}

impl TaskStore {
    pub(crate) fn written_file(&self, task_id: &str) -> Result<Option<WrittenFile>, StoreError> {
        if self.schema_version == FIRST_SCHEMA_VERSION {
            return Ok(None);
        }
        let found: Option<(String, String, bool)> = self
            .connection
            .query_row(
                "SELECT scope_path, args_json, status = ?3 AS confirmed FROM tool_intents
                 WHERE task_id = ?1 AND tool_name = ?2 AND status IN (?3, ?4, ?5, ?6)
                 ORDER BY confirmed DESC LIMIT 1",
                params![
                    task_id,
                    WRITE_OUTPUT_TOOL,
                    IntentStatus::Succeeded,
                    IntentStatus::Dispatched,
                    IntentStatus::OutcomeUnknown,
                    IntentStatus::Failed,
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((path, args_json, confirmed)) = found else {
            return Ok(None);
        };
        let args: WriteArgs =
            serde_json::from_str(&args_json).map_err(|_| StoreError::InvalidToolCall)?;
        Ok(Some(WrittenFile {
            path,
            confirmed_content: confirmed.then_some(args.content),
        }))
    }
}
