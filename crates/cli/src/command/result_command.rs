use crate::prelude::*;

pub fn result_command(task_id: &str) -> Result<ExitCode, Message> {
    print_json(&open_store(StoreAccess::Read)?.result(task_id)?)?;
    Ok(ExitCode::SUCCESS)
}
