use crate::prelude::*;

pub fn list_command(after: Option<&str>) -> Result<ExitCode, Message> {
    for task in open_store(StoreAccess::Read)?.list(after)? {
        print_json(&task)?;
    }
    Ok(ExitCode::SUCCESS)
}
