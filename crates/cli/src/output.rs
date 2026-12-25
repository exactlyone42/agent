use crate::error_code::ErrorCode;
use crate::prelude::*;
use serde::Serialize;
use std::io::Write;

#[derive(Serialize)]
pub struct Started<'a> {
    pub state: &'a str,
    pub task_id: &'a str,
}

#[derive(Serialize)]
pub struct Cancelled<'a> {
    pub artifact_created: bool,
    pub state: &'a str,
    pub task_id: &'a str,
}

#[derive(Serialize)]
pub struct CancelRequest<'a> {
    pub cancel: &'a str,
    pub state: &'a str,
    pub task_id: &'a str,
}

#[derive(Serialize)]
pub struct Instruction<'a> {
    pub instruction: &'a str,
    pub task_id: &'a str,
}

#[derive(Serialize)]
pub struct Finished<'a> {
    pub artifact: &'a ArtifactState,
    pub assistant_message: &'a str,
    pub task_id: &'a str,
}

#[derive(Serialize)]
pub struct Failure<'a> {
    pub error_code: ErrorCode,
    pub message: &'a str,
}

#[derive(Serialize)]
pub struct Version<'a> {
    pub program_version: &'a str,
    pub contract_version: &'a str,
    pub commands: &'a [&'a str],
    pub event_types: &'a [&'a str],
    pub error_codes: &'a [ErrorCode],
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckName {
    Cpu,
    StateFolder,
    Gateway,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Passed,
    Failed,
    Skipped,
}

#[derive(Serialize)]
pub struct Check {
    pub name: CheckName,
    pub state: CheckState,
    pub error_code: Option<ErrorCode>,
    pub message: Option<String>,
}

impl Check {
    pub fn without_problem(name: CheckName, state: CheckState) -> Self {
        Self {
            name,
            state,
            error_code: None,
            message: None,
        }
    }
}

#[derive(Serialize)]
pub struct Diagnosis<'a> {
    pub checks: &'a [Check],
    pub settings_file: Option<String>,
    pub state_dir: Option<String>,
}

pub fn print_json(value: &impl Serialize) -> Result<(), Message> {
    let line = serde_json::to_string(value).map_err(|_| Message::OutputFailed)?;
    print_text(&line)
}

pub fn print_text(text: &str) -> Result<(), Message> {
    writeln!(io::stdout(), "{text}").map_err(|_| Message::OutputFailed)
}

pub fn show_text(text: &str) {
    writeln!(io::stderr(), "{text}").ok();
}
