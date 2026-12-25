use crate::prelude::*;
use crate::store::{
    model_calls::ModelCallRecord,
    sqlite_settings::{EVENT_PAGE_SIZE, RUN_RECORDS_SCHEMA_VERSION},
};

const NO_TOOLS: &str = "NULL AS related_id, NULL AS tool_name";
const NO_MODEL_CALLS: &str = "NULL AS outcome, NULL AS attempt, NULL AS duration_ms, NULL AS input_tokens, NULL AS output_tokens";
const TOOLS: &str = "e.related_id, i.tool_name";
const MODEL_CALLS: &str = "m.outcome, m.attempt, m.duration_ms, m.input_tokens, m.output_tokens";
const WITH_TOOLS: &str = "events e
    LEFT JOIN approvals a ON a.approval_id = e.related_id
    LEFT JOIN tool_intents i ON i.intent_id = coalesce(a.intent_id, e.related_id)";

#[derive(Debug, Serialize)]
pub struct TaskEvent {
    pub event_id: String,
    pub task_id: String,
    pub schema_version: i64,
    pub generation: i64,
    pub seq: i64,
    pub event_type: String,
    pub created_at: String,
    pub related_id: Option<String>,
    pub tool_name: Option<String>,
    pub model_call: Option<ModelCallRecord>,
}

impl TaskStore {
    pub fn events(&self, task_id: &str, after_seq: i64) -> Result<Vec<TaskEvent>, StoreError> {
        if after_seq < 0 {
            return Err(StoreError::InvalidCursor);
        }
        self.record(task_id)?;
        let source = match self.schema_version {
            FIRST_SCHEMA_VERSION => format!("{NO_TOOLS}, {NO_MODEL_CALLS} FROM events e"),
            version if version < RUN_RECORDS_SCHEMA_VERSION => {
                format!("{TOOLS}, {NO_MODEL_CALLS} FROM {WITH_TOOLS}")
            }
            _ => format!(
                "{TOOLS}, {MODEL_CALLS} FROM {WITH_TOOLS} LEFT JOIN model_calls m ON m.call_id = e.related_id"
            ),
        };
        let mut query = self.connection.prepare(&format!(
            "SELECT e.event_id, e.task_id, e.schema_version, e.generation, e.seq, e.event_type, e.created_at, {source}
             WHERE e.task_id = ?1 AND e.seq > ?2 ORDER BY e.seq LIMIT ?3"
        ))?;
        let rows = query.query_map(params![task_id, after_seq, EVENT_PAGE_SIZE], |r| {
            Ok(TaskEvent {
                event_id: r.get("event_id")?,
                task_id: r.get("task_id")?,
                schema_version: r.get("schema_version")?,
                generation: r.get("generation")?,
                seq: r.get("seq")?,
                event_type: r.get("event_type")?,
                created_at: r.get("created_at")?,
                related_id: r.get("related_id")?,
                tool_name: r.get("tool_name")?,
                model_call: ModelCallRecord::from_row(r)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}
