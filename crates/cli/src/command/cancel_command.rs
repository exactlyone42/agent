use crate::output::CancelRequest;
use crate::prelude::*;
use crate::settings::{CANCEL_WAIT, EVENT_POLL_INTERVAL};
use std::thread::sleep;
use std::time::Instant;

const STOPPED: &str = "stopped";
const REQUESTED: &str = "requested";

pub fn cancel_command(locale: Locale, task_id: &str) -> Result<ExitCode, Message> {
    let deadline = Instant::now() + CANCEL_WAIT;
    let mut store = open_store(StoreAccess::Write)?;
    store.request_cancel(task_id)?;
    let unfinished = [TaskState::Running.as_str(), INTERRUPTED];
    let mut state = store.cancel_interrupted(task_id)?.state;
    while unfinished.contains(&state.as_str()) {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            break;
        };
        sleep(EVENT_POLL_INTERVAL.min(left));
        state = store.cancel_interrupted(task_id)?.state;
    }
    let confirmed = !unfinished.contains(&state.as_str());
    if !confirmed {
        Notice::CancelUnconfirmed.show(locale);
    }
    print_json(&CancelRequest {
        cancel: if confirmed { STOPPED } else { REQUESTED },
        state: &state,
        task_id,
    })?;
    Ok(ExitCode::SUCCESS)
}
