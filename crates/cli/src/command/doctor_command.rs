use crate::prelude::*;
use crate::{
    cpu::check_cpu,
    execute_task::open_service,
    open_store::{state_directory, state_folder},
    output::{Check, CheckName, CheckState, Diagnosis},
    request::check_endpoint,
    settings::SERVICE_CHECK_TIMEOUT,
};
use std::io::Write;

pub async fn doctor_command(locale: Locale, address: Option<&OsStr>) -> Result<ExitCode, Message> {
    let checks = [
        report(locale, CheckName::Cpu, check_cpu()),
        report(locale, CheckName::StateFolder, check_state_folder()),
        report_gateway(locale, address).await,
    ];
    let state_dir = state_directory().ok();
    let settings_file = state_dir.as_ref().map(|folder| folder.join(SETTINGS_FILE));
    print_json(&Diagnosis {
        checks: &checks,
        settings_file: settings_file.map(|path| path.display().to_string()),
        state_dir: state_dir.map(|path| path.display().to_string()),
    })?;
    if checks.iter().any(|check| check.error_code.is_some()) {
        return Err(Message::ChecksFailed);
    }
    Ok(ExitCode::SUCCESS)
}

fn report(locale: Locale, name: CheckName, result: Result<(), Message>) -> Check {
    let Err(problem) = result else {
        Notice::CheckPassed(name).show(locale);
        return Check::without_problem(name, CheckState::Passed);
    };
    let message = problem.text(locale);
    Notice::CheckFailed(name, &message).show(locale);
    Check {
        name,
        state: CheckState::Failed,
        error_code: Some(problem.code()),
        message: Some(message),
    }
}

async fn report_gateway(locale: Locale, address: Option<&OsStr>) -> Check {
    let Some(address) = address else {
        Notice::GatewaySkipped.show(locale);
        return Check::without_problem(CheckName::Gateway, CheckState::Skipped);
    };
    report(locale, CheckName::Gateway, check_gateway(address).await)
}

async fn check_gateway(address: &OsStr) -> Result<(), Message> {
    let endpoint = address
        .to_str()
        .and_then(|address| url::Url::parse(address).ok())
        .ok_or(Message::EndpointRejected)?;
    check_endpoint(&endpoint)?;
    open_service(&endpoint, "", SERVICE_CHECK_TIMEOUT)?
        .check_service()
        .await
        .map_err(Message::GatewayCheckFailed)
}

fn check_state_folder() -> Result<(), Message> {
    let folder = state_folder(StoreAccess::Create)?;
    tempfile::tempfile_in(folder)
        .and_then(|mut probe| probe.write_all(APP_NAME.as_bytes()))
        .map_err(|_| Message::StateDirNotWritable)
}
