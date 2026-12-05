use crate::prelude::*;

pub(crate) fn append(
    transaction: &Transaction<'_>,
    task_id: &str,
    kind: EventKind,
    related_id: &str,
) -> Result<(), StoreError> {
    let seq = transaction
        .query_row(
            &format!(
                "UPDATE tasks SET last_seq=last_seq+1, updated_at={TIMESTAMP_NOW}
                 WHERE task_id=?1 AND recorded_state=?2 RETURNING last_seq"
            ),
            params![task_id, TaskState::Running],
            |r| r.get::<_, i64>("last_seq"),
        )
        .optional()?
        .ok_or(StoreError::Conflict)?;
    transaction.execute(
        "INSERT INTO events(event_id,task_id,seq,event_type,related_id) VALUES (?1,?2,?3,?4,?5)",
        params![Uuid::new_v4().to_string(), task_id, seq, kind, related_id],
    )?;
    Ok(())
}
