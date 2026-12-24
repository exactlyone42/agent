use crate::prelude::*;
use crate::store::append::record_event;

const REVOKE_APPROVALS: &str = "UPDATE approvals SET status=?2 WHERE uses_remaining=?3 AND status=?4 AND intent_id IN (SELECT intent_id FROM tool_intents WHERE task_id=?1) RETURNING approval_id";
const MARK_OUTCOME_UNKNOWN: &str =
    "UPDATE tool_intents SET status=?2 WHERE task_id=?1 AND status=?3 RETURNING intent_id";

pub(crate) fn close_intents(
    transaction: &Transaction<'_>,
    task_id: &str,
) -> Result<(), StoreError> {
    let revoke_values: &[&dyn ToSql] = &[
        &task_id,
        &ApprovalStatus::Revoked,
        &USES_AVAILABLE,
        &ApprovalStatus::Approved,
    ];
    let unknown_values: &[&dyn ToSql] = &[
        &task_id,
        &IntentStatus::OutcomeUnknown,
        &IntentStatus::Dispatched,
    ];
    for (sql, kind, values) in [
        (REVOKE_APPROVALS, EventKind::ApprovalRevoked, revoke_values),
        (
            MARK_OUTCOME_UNKNOWN,
            EventKind::ToolOutcomeUnknown,
            unknown_values,
        ),
    ] {
        let identifiers = {
            let mut statement = transaction.prepare(sql)?;
            statement
                .query_map(values, |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        for id in identifiers {
            record_event(transaction, task_id, kind, Some(&id))?;
        }
    }
    transaction.execute(
        "UPDATE tool_intents SET status=?2 WHERE task_id=?1 AND status=?3",
        params![task_id, IntentStatus::Cancelled, IntentStatus::Prepared],
    )?;
    Ok(())
}
