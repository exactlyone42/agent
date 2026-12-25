use crate::prelude::*;
use crate::settings::CANCEL_CHECK_INTERVAL;
use agent_platform_agent::{store::TaskStore, task::CancellationToken};
use std::sync::{
    Arc, Mutex,
    mpsc::{Receiver, RecvTimeoutError, Sender, channel},
};
use std::thread::Builder;

fn watch(
    store: &Mutex<TaskStore>,
    task_id: &str,
    cancellation: &CancellationToken,
    ended: &Receiver<()>,
) {
    while ended.recv_timeout(CANCEL_CHECK_INTERVAL) == Err(RecvTimeoutError::Timeout) {
        let requested = store
            .lock()
            .is_ok_and(|store| store.cancel_requested(task_id).unwrap_or(false));
        if requested {
            cancellation.cancel();
            return;
        }
    }
}

pub fn watch_cancel(
    store: Arc<Mutex<TaskStore>>,
    task_id: String,
    cancellation: CancellationToken,
) -> Result<Sender<()>, Message> {
    let (running, ended) = channel();
    Builder::new()
        .spawn(move || watch(&store, &task_id, &cancellation, &ended))
        .map_err(|_| Message::InterruptHandlerFailed)?;
    Ok(running)
}
