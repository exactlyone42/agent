use super::{en_store_text::en_store_text, en_task_text::en_task_text};
use crate::prelude::*;
use agent_harness_openai::ModelFailure;
use std::env::consts::ARCH;

pub fn en_text(message: &Message) -> String {
    match message {
        Message::Help => format!(
            "Usage: {APP_NAME} {COMMAND_RUN} <task.json>\n       {APP_NAME} {COMMAND_STATUS} <task-id>\n       {APP_NAME} {COMMAND_EVENTS} <task-id> [last-seq] [{OPTION_FOLLOW}]\n       {APP_NAME} {COMMAND_LIST} [last-task-id-of-the-previous-page]\n       {APP_NAME} {COMMAND_RESULT} <task-id>\n       {APP_NAME} {COMMAND_CANCEL} <task-id>\n       {APP_NAME} {COMMAND_RESUME} <task-id>\n       {APP_NAME} {COMMAND_INSTRUCT} <task-id> <text>\n       {APP_NAME} {COMMAND_DOCTOR} [model-service-url]\n       {APP_NAME} {COMMAND_VERSION}\n{COMMAND_EVENTS} returns at most {EVENT_PAGE_SIZE} items per call; use the seq of the last item as last-seq to read the next page, or add {OPTION_FOLLOW} to keep printing until the task ends.\n{COMMAND_LIST} returns at most {TASK_PAGE_SIZE} tasks per call, the latest update first.\n{COMMAND_RESULT} prints the content of the file that the task wrote.\n{COMMAND_CANCEL} stops a task from another terminal; a write that has already started is finished first.\n{COMMAND_RESUME} continues a task whose process ended before the task did; finished steps are not done again.\n{COMMAND_INSTRUCT} adds text to a task that has not ended; the model reads it at its next request.\n{COMMAND_DOCTOR} checks the CPU, the state folder and the model service; it sends no model request.\nThis is a development entry point that only connects to model services on this computer or on a host listed in {SETTINGS_FILE}; the agent runs without approval prompts and only tools listed in allowed_tools run. It is not an enterprise release."
        ),
        Message::StateDirEmpty => format!("{STATE_DIR_ENV} must not be empty"),
        Message::NoUserDataDir => {
            format!("Could not find the user data directory; set {STATE_DIR_ENV}")
        }
        Message::StateDirNotAbsolute => format!("{STATE_DIR_ENV} must be an absolute path"),
        Message::StateDirCreateFailed => "Could not create the task data directory".into(),
        Message::StateDirMissing => "Could not find the task data directory".into(),
        Message::StateDirNotPlain => {
            "The task data directory must be a regular directory, not a symbolic link".into()
        }
        Message::StateDirTooOpen => format!(
            "The task data directory must not be accessible to other users; set its permissions to {}",
            crate::state_dir::MODE_HINT
        ),
        Message::DatabaseNotPlain => {
            "The task database must be a regular file, not a symbolic link".into()
        }
        Message::DatabaseHardLink => "The task database must not be a hard link".into(),
        Message::DatabaseUnreadable => "Could not find or read the task database".into(),
        Message::InvalidTaskId => "The task ID is not valid text".into(),
        Message::InvalidEventPosition => "The event position must be an integer".into(),
        Message::OutputFailed => "Could not write the result".into(),
        Message::TaskFileOpenFailed => "Could not open the task file".into(),
        Message::TaskFileReadFailed => "Could not read the task file".into(),
        Message::TaskFileTooLarge => {
            format!("The task file is larger than {TASK_FILE_LIMIT_KIB} KiB")
        }
        Message::TaskFileInvalid => "The task JSON is malformed or contains unknown fields".into(),
        Message::EndpointRejected => format!(
            "This model endpoint cannot be used: a local endpoint needs an explicit IP; any other host needs https, and its name must first be listed under gateway_hosts in {SETTINGS_FILE} in the state folder; the model name must not be empty, and the URL must not carry credentials or query parameters"
        ),
        Message::SettingsInvalid(path) => format!(
            "The settings file cannot be used: {}. It must be a regular file of at most 64 KiB that holds only gateway_hosts, and each entry must be a host name alone",
            path.display()
        ),
        Message::ApiKeyInvalid => format!("{API_KEY_ENV} is not valid text"),
        Message::ModelClientFailed => "Could not create the model client. This computer probably has no system certificates; on Ubuntu, run sudo apt install ca-certificates and try again".into(),
        Message::InterruptHandlerFailed => {
            "Could not install the stop handler, so the task was not started".into()
        }
        Message::WorkingDirUnavailable => "Could not determine the working directory".into(),
        Message::TaskRecordPoisoned => "The task record state is invalid".into(),
        Message::TaskFilesChanged(path) => format!(
            "The task was not continued because this path does not match the task record: {}. Put it back (move away a file left by a failed write) and resume again, or start a new task",
            path.display()
        ),
        Message::FolderRejected(path) => format!(
            "The task folder cannot be used: {}. It must be an existing folder that you can read, not a link; it must not hold the task file, and neither it nor the state folder may be inside the other",
            path.display()
        ),
        Message::OutputRejected(path) => format!(
            "The artifact cannot be written here: {}. The state folder is only for task records and settings, so choose another place",
            path.display()
        ),
        Message::CpuMismatch(processor) => format!(
            "This program is for the {ARCH} CPU, but this computer has {processor}; use the installer for that CPU"
        ),
        Message::StateDirNotWritable => {
            "Could not write a file in the task data directory; check its permissions and the free disk space".into()
        }
        Message::GatewayCheckFailed(error) if error.failure == ModelFailure::KeyRejected => {
            format!("The model service did not accept the key; check {API_KEY_ENV}")
        }
        Message::GatewayCheckFailed(error) => format!(
            "The model service did not answer as expected; check that it is running and that the URL includes /v1 (original message: {error})"
        ),
        Message::ChecksFailed => {
            "A check did not pass; follow its explanation and run this again".into()
        }
        Message::Store(error) => en_store_text(error).into(),
        Message::Task(error) => en_task_text(error),
        Message::FinishUnconfirmed(error) => format!(
            "{}; the task result is unconfirmed, so do not simply rerun it",
            en_store_text(error)
        ),
    }
}
