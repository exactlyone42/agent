use crate::prelude::*;
use crate::settings::EVENT_POLL_INTERVAL;
use agent_platform_agent::store::TaskStore;
use std::thread::sleep;

fn position(after: Option<&OsStr>) -> Result<i64, Message> {
    let Some(value) = after else {
        return Ok(0);
    };
    value
        .to_str()
        .and_then(|value| value.parse().ok())
        .ok_or(Message::InvalidEventPosition)
}

pub fn events_command(task_id: &str, after: Option<&OsStr>) -> Result<ExitCode, Message> {
    let after_seq = position(after)?;
    for event in open_store(StoreAccess::Read)?.events(task_id, after_seq)? {
        print_json(&event)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn print_new_events(store: &TaskStore, task_id: &str, mut last_seq: i64) -> Result<i64, Message> {
    loop {
        let events = store.events(task_id, last_seq)?;
        let Some(last) = events.last() else {
            return Ok(last_seq);
        };
        last_seq = last.seq;
        for event in &events {
            print_json(event)?;
        }
    }
}

pub fn follow_command(
    locale: Locale,
    task_id: &str,
    after: Option<&OsStr>,
) -> Result<ExitCode, Message> {
    let mut last_seq = position(after)?;
    let store = open_store(StoreAccess::Read)?;
    let mut state = store.status(task_id)?.state;
    while state == TaskState::Running.as_str() {
        last_seq = print_new_events(&store, task_id, last_seq)?;
        sleep(EVENT_POLL_INTERVAL);
        state = store.status(task_id)?.state;
    }
    print_new_events(&store, task_id, last_seq)?;
    if state == INTERRUPTED {
        Notice::TaskInterrupted.show(locale);
    }
    Ok(ExitCode::SUCCESS)
}
