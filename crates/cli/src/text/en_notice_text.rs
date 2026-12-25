use crate::prelude::*;

pub fn en_notice_text(notice: &Notice<'_>) -> String {
    match notice {
        Notice::StatusMayBeStale => "This is the last saved state and does not prove the process is still running; check the artifact first and do not simply rerun.".into(),
        Notice::TaskStarted(task_id) => format!("Task ID: {task_id}"),
        Notice::TaskCancelled => "The local task was stopped; any artifact already created is kept, so check it before continuing.".into(),
        Notice::ToolNotAllowed(name) => {
            format!("The tool {name} is not in allowed_tools, so it did not run.")
        }
    }
}
