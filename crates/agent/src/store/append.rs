use crate::prelude::*;

pub(crate) fn append(
    transaction: &Transaction<'_>,
    task_id: &str,
    kind: EventKind,
    related_id: &str,
) -> Result<(), StoreError> {
    let running: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM tasks WHERE task_id=?1 AND recorded_state=?2)",
        params![task_id, TaskState::Running],
        |r| r.get(0),
    )?;
    if !running {
        return Err(StoreError::Conflict);
    }
    record_event(transaction, task_id, kind, Some(related_id))
}

pub(crate) fn record_event(
    transaction: &Transaction<'_>,
    task_id: &str,
    kind: impl ToSql,
    related_id: Option<&str>,
) -> Result<(), StoreError> {
    let (generation, seq): (i64, i64) = transaction.query_row(
        &format!(
            "UPDATE tasks SET last_seq=last_seq+1, updated_at={TIMESTAMP_NOW}
             WHERE task_id=?1 RETURNING generation, last_seq"
        ),
        [task_id],
        |r| Ok((r.get("generation")?, r.get("last_seq")?)),
    )?;
    transaction.execute(
        "INSERT INTO events(event_id,task_id,generation,seq,event_type,related_id) VALUES (?1,?2,?3,?4,?5,?6)",
        params![Uuid::new_v4().to_string(), task_id, generation, seq, kind, related_id],
    )?;
    Ok(())
}
