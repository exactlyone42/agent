use crate::prelude::*;
use crate::{
    file_check::verification::open_unchanged,
    store::{task_store::TaskRecord, written_file::WrittenFile},
};

const NO_FINAL_NEWLINE: &str = "\n\\ No newline at end of file\n";

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationOutcome {
    Verified,
    AwaitingReview,
    Failed,
    NotRun,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Created,
    Unconfirmed,
}

#[derive(Debug, Serialize)]
pub struct FileResult {
    pub path: String,
    pub change: Change,
    pub diff: Option<String>,
    pub changed_after_task: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct TaskResult {
    pub task_id: String,
    pub state: String,
    pub recorded_state: String,
    pub verification: VerificationOutcome,
    pub assistant_message: Option<String>,
    pub files: Vec<FileResult>,
}

impl TaskStore {
    pub fn result(&self, task_id: &str) -> Result<TaskResult, StoreError> {
        let record = self.status(task_id)?;
        let written = self
            .written_file(task_id)?
            .filter(|_| record.artifact_created != Some(false));
        Ok(TaskResult {
            verification: verification_of(&record, written.as_ref()),
            assistant_message: self.last_answer(task_id)?,
            files: written.map(file_result).into_iter().collect(),
            task_id: record.task_id,
            state: record.state,
            recorded_state: record.recorded_state,
        })
    }
}

fn verification_of(record: &TaskRecord, written: Option<&WrittenFile>) -> VerificationOutcome {
    let ended_as = |state: TaskState| record.recorded_state == state.as_str();
    if ended_as(TaskState::Succeeded) {
        return VerificationOutcome::Verified;
    }
    if ended_as(TaskState::NeedsReview) {
        return VerificationOutcome::AwaitingReview;
    }
    if ended_as(TaskState::Failed) && written.is_some_and(|file| file.confirmed_content.is_some()) {
        return VerificationOutcome::Failed;
    }
    VerificationOutcome::NotRun
}

fn file_result(file: WrittenFile) -> FileResult {
    let Some(content) = file.confirmed_content else {
        return FileResult {
            path: file.path,
            change: Change::Unconfirmed,
            diff: None,
            changed_after_task: None,
        };
    };
    FileResult {
        change: Change::Created,
        diff: Some(new_file_diff(&content)),
        changed_after_task: Some(open_unchanged(Path::new(&file.path), &content).is_none()),
        path: file.path,
    }
}

fn new_file_diff(content: &str) -> String {
    if content.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = content.split_inclusive('\n').collect();
    let ending = if content.ends_with('\n') {
        ""
    } else {
        NO_FINAL_NEWLINE
    };
    format!(
        "@@ -0,0 +1,{} @@\n+{}{ending}",
        lines.len(),
        lines.join("+")
    )
}
