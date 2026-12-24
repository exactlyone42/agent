use crate::prelude::*;

pub fn en_notice_text(notice: &Notice<'_>) -> String {
    match notice {
        Notice::TaskInterrupted => "The task was interrupted: the process that ran it has ended without saving a result; check the artifact first and do not simply rerun.".into(),
        Notice::TaskStarted(task_id) => format!("Task ID: {task_id}"),
        Notice::TaskCancelled => "The local task was stopped; any artifact already created is kept, so check it before continuing.".into(),
        Notice::CancelUnconfirmed => "The stop request was sent, but it is not confirmed that the task stopped; check it with status later.".into(),
        Notice::ToolNotAllowed(name) => {
            format!("The tool {name} is not in allowed_tools, so it did not run.")
        }
    }
}
