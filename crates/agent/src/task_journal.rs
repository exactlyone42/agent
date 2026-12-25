use crate::prelude::*;
use crate::task_approval::{TaskGate, task_gate};
use agent_harness::{Dispatch, DispatchAction, Outcome, OutcomeAction};

const NOT_SAVED: &str = "the conversation could not be saved";
const NOT_READ: &str = "the added instructions could not be read";

pub struct TaskJournal {
    gate: TaskGate,
    store: Arc<Mutex<TaskStore>>,
    task_id: String,
}

impl TaskJournal {
    pub fn new(
        store: Arc<Mutex<TaskStore>>,
        task_id: String,
        cancellation: CancellationToken,
    ) -> Self {
        Self {
            gate: task_gate(store.clone(), task_id.clone(), cancellation),
            store,
            task_id,
        }
    }
}

impl Hook for TaskJournal {
    async fn on_dispatch(&self, event: Dispatch<'_>) -> DispatchAction {
        self.gate.on_dispatch(event).await
    }

    async fn on_outcome(&self, event: Outcome<'_>) -> OutcomeAction {
        self.gate.on_outcome(event).await
    }

    async fn on_message(&self, message: &Message) -> OutcomeAction {
        let saved = self
            .store
            .lock()
            .is_ok_and(|store| store.save_message(&self.task_id, message).is_ok());
        if saved {
            return OutcomeAction::Proceed;
        }
        OutcomeAction::Stop(NOT_SAVED.into())
    }

    async fn instructions(&self) -> Result<Vec<String>, String> {
        self.store
            .lock()
            .ok()
            .and_then(|mut store| store.take_instructions(&self.task_id).ok())
            .ok_or_else(|| NOT_READ.into())
    }
}
