use crate::prelude::*;
use crate::task_approval::task_approvals::TaskApprovals;
use agent_harness_approval::{Messages, Policy};

const NOT_AUTHORIZED: &str =
    "the tool did not run: it is not in allowed_tools, or its approval is no longer valid";

pub type TaskGate = agent_harness_approval::ApprovalGate<TaskApprovals>;

pub fn task_gate(
    store: Arc<Mutex<TaskStore>>,
    task_id: String,
    cancellation: CancellationToken,
) -> TaskGate {
    TaskGate::new(
        Arc::new(TaskApprovals::new(store, task_id)),
        cancellation,
        Policy::default(),
        Messages {
            not_authorized: NOT_AUTHORIZED.into(),
            ..Messages::default()
        },
    )
}
