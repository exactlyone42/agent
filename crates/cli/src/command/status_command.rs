use crate::prelude::*;

pub fn status_command(locale: Locale, task_id: &OsStr) -> Result<ExitCode, Message> {
    let task_id = task_id.to_str().ok_or(Message::InvalidTaskId)?;
    let record = open_store(StoreAccess::Read)?.status(task_id)?;
    if record.recorded_state == TaskState::Running.as_str() {
        Notice::StatusMayBeStale.show(locale);
    }
    print_json(&record)?;
    Ok(ExitCode::SUCCESS)
}
