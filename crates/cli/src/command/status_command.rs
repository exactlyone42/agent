use crate::prelude::*;

pub fn status_command(locale: Locale, task_id: &str) -> Result<ExitCode, Message> {
    let record = open_store(StoreAccess::Read)?.status(task_id)?;
    if record.state == INTERRUPTED {
        Notice::TaskInterrupted.show(locale);
    }
    print_json(&record)?;
    Ok(ExitCode::SUCCESS)
}
