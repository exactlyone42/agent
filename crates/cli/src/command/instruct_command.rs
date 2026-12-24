use crate::output::Instruction;
use crate::prelude::*;

const QUEUED: &str = "queued";

pub fn instruct_command(task_id: &str, text: &OsStr) -> Result<ExitCode, Message> {
    let text = text
        .to_str()
        .filter(|text| !text.trim().is_empty())
        .ok_or(TaskError::InvalidTask)?;
    open_store(StoreAccess::Write)?.queue_instruction(task_id, text)?;
    print_json(&Instruction {
        instruction: QUEUED,
        task_id,
    })?;
    Ok(ExitCode::SUCCESS)
}
