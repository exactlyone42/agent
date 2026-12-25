use crate::{open_store::has_no_database, prelude::*};

pub fn list_command(after: Option<&str>) -> Result<ExitCode, Message> {
    if after.is_none() && has_no_database()? {
        return Ok(ExitCode::SUCCESS);
    }
    for task in open_store(StoreAccess::Read)?.list(after)? {
        print_json(&task)?;
    }
    Ok(ExitCode::SUCCESS)
}
