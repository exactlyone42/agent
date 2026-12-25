use crate::output::CheckName;
use crate::prelude::*;

pub fn en_notice_text(notice: &Notice<'_>) -> String {
    match notice {
        Notice::TaskInterrupted => format!("The task was interrupted: the process that ran it has ended without saving a result; continue it with {COMMAND_RESUME} and do not simply rerun."),
        Notice::TaskStarted(task_id) => format!("Task ID: {task_id}"),
        Notice::TaskCancelled => "The local task was stopped; any artifact already created is kept, so check it before starting a new task.".into(),
        Notice::CancelUnconfirmed => "The stop request was sent, but it is not confirmed that the task stopped; check it with status later.".into(),
        Notice::ToolNotAllowed(name) => {
            format!("The tool {name} is not in allowed_tools, so it did not run.")
        }
        Notice::CheckPassed(name) => format!("{}: passed", label(*name)),
        Notice::CheckFailed(name, reason) => format!("{}: failed. {reason}", label(*name)),
        Notice::GatewaySkipped => format!("Model service: not checked; to check it, add its URL, for example {APP_NAME} {COMMAND_DOCTOR} http://127.0.0.1:8080/v1"),
    }
}

fn label(name: CheckName) -> &'static str {
    match name {
        CheckName::Cpu => "CPU",
        CheckName::StateFolder => "State folder",
        CheckName::Gateway => "Model service",
    }
}
