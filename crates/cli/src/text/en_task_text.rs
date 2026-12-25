use crate::prelude::*;

pub fn en_task_text(error: &TaskError) -> String {
    let text = match error {
        TaskError::Cancelled { .. } => {
            "The task was stopped; if an artifact was created, check it before starting a new task"
        }
        TaskError::InvalidTask => {
            "The task text, the expected content, a run limit or the mix of files and tools is not allowed"
        }
        TaskError::InvalidInput => "The source must be a regular file within the size limit",
        TaskError::Input(_) => "Could not open the authorized source file",
        TaskError::Harness(error) => {
            return format!(
                "The model run failed; there may be a partial artifact, so check it before starting a new task (details: {error})"
            );
        }
        TaskError::OutOfQuota => {
            "The usage quota of the model service is used up; check the artifact and start a new task after the quota is restored"
        }
        TaskError::KeyRejected => {
            return format!(
                "The model service did not accept the key, or no key was set; put a valid key in {API_KEY_ENV}, check the artifact, and start a new task"
            );
        }
        TaskError::Timeout => {
            "The task timed out; there may be a partial artifact, so check it before starting a new task"
        }
        TaskError::State => "The tool state is invalid, so the artifact cannot be confirmed",
        TaskError::MissingArtifact => {
            "The model finished, but there is no artifact that can be verified"
        }
        TaskError::IncompleteArtifact => {
            "The artifact was not completely written or saved; check the existing file"
        }
        TaskError::Verification(_) => "The artifact failed verification",
    };
    text.into()
}
