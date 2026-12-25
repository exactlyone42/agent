use crate::prelude::*;
mod command;
mod cpu;
mod error_code;
mod execute_task;
mod locale;
mod message;
mod notice;
mod open_store;
mod output;
mod prelude;
mod request;
mod settings;
mod state_dir;
mod text;
mod user_settings;
mod watch_cancel;

use command::{
    cancel_command::cancel_command,
    doctor_command::doctor_command,
    events_command::{events_command, follow_command},
    help_command::help_command,
    instruct_command::instruct_command,
    list_command::list_command,
    result_command::result_command,
    resume_command::resume_command,
    run_command::run_command,
    status_command::status_command,
    version_command::version_command,
};
use output::Failure;
use settings::COMMAND_HELP;

fn id(value: &OsStr) -> Result<&str, Message> {
    value.to_str().ok_or(Message::InvalidTaskId)
}

async fn run(locale: Locale) -> Result<ExitCode, Message> {
    let mut arguments = std::env::args_os();
    arguments.next();
    let args: Vec<_> = arguments.collect();
    let Some((command, rest)) = args.split_first() else {
        return Err(Message::Help);
    };
    match (command.to_str(), rest) {
        (Some(COMMAND_HELP), []) => help_command(locale),
        (Some(COMMAND_VERSION), []) => version_command(),
        (Some(COMMAND_DOCTOR), []) => doctor_command(locale, None).await,
        (Some(COMMAND_DOCTOR), [address]) => doctor_command(locale, Some(address)).await,
        (Some(COMMAND_STATUS), [task_id]) => status_command(locale, id(task_id)?),
        (Some(COMMAND_LIST), []) => list_command(None),
        (Some(COMMAND_LIST), [after]) => list_command(Some(id(after)?)),
        (Some(COMMAND_RESULT), [task_id]) => result_command(id(task_id)?),
        (Some(COMMAND_CANCEL), [task_id]) => cancel_command(locale, id(task_id)?),
        (Some(COMMAND_EVENTS), [task_id]) => events_command(id(task_id)?, None),
        (Some(COMMAND_EVENTS), [task_id, follow]) if follow == OPTION_FOLLOW => {
            follow_command(locale, id(task_id)?, None)
        }
        (Some(COMMAND_EVENTS), [task_id, after]) => events_command(id(task_id)?, Some(after)),
        (Some(COMMAND_EVENTS), [task_id, after, follow]) if follow == OPTION_FOLLOW => {
            follow_command(locale, id(task_id)?, Some(after))
        }
        (Some(COMMAND_RUN), [path]) => run_command(locale, Path::new(path)).await,
        (Some(COMMAND_RESUME), [task_id]) => resume_command(locale, id(task_id)?).await,
        (Some(COMMAND_INSTRUCT), [task_id, text]) => instruct_command(id(task_id)?, text),
        _ => Err(Message::Help),
    }
}

fn report_failure(error: &Message, locale: Locale) -> ExitCode {
    let message = error.text(locale);
    show_text(&message);
    let failure = Failure {
        error_code: error.code(),
        message: &message,
    };
    if let Err(unprinted) = print_json(&failure) {
        show_text(&unprinted.text(locale));
    }
    ExitCode::FAILURE
}

pub async fn execute() -> ExitCode {
    let locale = Locale::from_env();
    match run(locale).await {
        Ok(code) => code,
        Err(error) => report_failure(&error, locale),
    }
}
