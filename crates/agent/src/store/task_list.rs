use crate::prelude::*;
use crate::store::{sqlite_settings::TASK_PAGE_SIZE, task_store::TaskRecord};

#[derive(Debug, Serialize)]
pub struct TaskSummary {
    #[serde(flatten)]
    pub record: TaskRecord,
    pub workspace: Option<String>,
}

impl TaskStore {
    pub fn list(&self, after: Option<&str>) -> Result<Vec<TaskSummary>, StoreError> {
        if let Some(task_id) = after {
            self.record(task_id)?;
        }
        let source = if self.schema_version == FIRST_SCHEMA_VERSION {
            "NULL AS workspace FROM tasks t"
        } else {
            "s.spec_json ->> '$.workspace' AS workspace FROM tasks t
             LEFT JOIN task_specs s ON s.task_id = t.task_id"
        };
        let mut query = self.connection.prepare(&format!(
            "SELECT t.task_id, {source}
             WHERE ?1 IS NULL OR (t.updated_at, t.task_id) <
             (SELECT updated_at, task_id FROM tasks WHERE task_id = ?1)
             ORDER BY t.updated_at DESC, t.task_id DESC LIMIT ?2"
        ))?;
        let page = query
            .query_map(params![after, TASK_PAGE_SIZE], |r| {
                Ok((r.get::<_, String>("task_id")?, r.get("workspace")?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        page.into_iter()
            .map(|(task_id, workspace)| {
                let record = self.status(&task_id)?;
                Ok(TaskSummary { record, workspace })
            })
            .collect()
    }
}
