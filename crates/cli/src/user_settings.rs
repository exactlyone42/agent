use crate::prelude::*;
use crate::{open_store::state_directory, settings::SETTINGS_FILE_LIMIT};
use agent_platform_agent::input::InputError;
use std::io::ErrorKind;
use url::Host;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct UserSettings {
    gateway_hosts: Vec<String>,
}

pub fn listed_gateways() -> Result<Vec<Host>, Message> {
    let path = state_directory()?.join(SETTINGS_FILE);
    let invalid = || Message::SettingsInvalid(path.clone());
    let file = match open_checked(&path, SETTINGS_FILE_LIMIT) {
        Ok(file) => file,
        Err(InputError::Io(error)) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(invalid()),
    };
    let settings: UserSettings =
        serde_json::from_reader(file.take(SETTINGS_FILE_LIMIT)).map_err(|_| invalid())?;
    settings
        .gateway_hosts
        .iter()
        .map(|host| Host::parse(host).map_err(|_| invalid()))
        .collect()
}
