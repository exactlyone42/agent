use crate::prelude::*;
use crate::{
    error_code::ErrorCode,
    output::Version,
    settings::{COMMANDS, CONTRACT_VERSION},
};
use agent_platform_agent::store::EVENT_TYPES;

pub fn version_command() -> Result<ExitCode, Message> {
    print_json(&Version {
        program_version: env!("CARGO_PKG_VERSION"),
        contract_version: CONTRACT_VERSION,
        commands: &COMMANDS,
        event_types: &EVENT_TYPES,
        error_codes: &ErrorCode::ALL,
    })?;
    Ok(ExitCode::SUCCESS)
}
