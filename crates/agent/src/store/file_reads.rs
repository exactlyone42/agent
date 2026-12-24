use crate::prelude::*;

pub(crate) struct FileRead {
    pub(crate) path: String,
    pub(crate) content_hash: String,
}

pub(crate) fn record_read(
    transaction: &Transaction<'_>,
    intent_id: &str,
    content_hash: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT OR REPLACE INTO file_reads(task_id,path,generation,content_hash)
         SELECT task_id,scope_path,generation,?2 FROM tool_intents WHERE intent_id=?1 AND tool_name=?3",
        params![intent_id, content_hash, READ_INPUT_TOOL],
    )?;
    Ok(())
}

impl TaskStore {
    pub(crate) fn file_reads(&self, task_id: &str) -> Result<Vec<FileRead>, StoreError> {
        let mut query = self
            .connection
            .prepare("SELECT path, content_hash FROM file_reads WHERE task_id=?1 ORDER BY path")?;
        let reads = query.query_map([task_id], |r| {
            Ok(FileRead {
                path: r.get("path")?,
                content_hash: r.get("content_hash")?,
            })
        })?;
        Ok(reads.collect::<Result<_, _>>()?)
    }
}
