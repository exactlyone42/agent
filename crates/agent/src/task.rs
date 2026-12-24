use crate::file_check::verification::{VerificationError, verify_file};
use crate::prelude::*;
use crate::read_input::ReadInput;
use crate::runtime::agent_runtime::AgentRuntime;
use crate::task_limits::TaskLimits;
use crate::write_output::{Artifact, WriteOutput};
use agent_harness::{AgentId, AgentIdentity};
use agent_harness_capabilities::{Loop, TextToolCalls, ToolCalling};
use schemars::JsonSchema;

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileTask {
    pub prompt: String,
    pub input: PathBuf,
    pub output: PathBuf,
    pub expected: Option<String>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub limits: TaskLimits,
}

impl FileTask {
    pub(crate) fn allows(&self, tool: &str) -> bool {
        self.allowed_tools.iter().any(|allowed| allowed == tool)
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactState {
    Verified,
    AwaitingReview,
}

#[derive(Debug, Serialize)]
pub struct TaskReport {
    pub artifact: ArtifactState,
    pub assistant_message: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    #[error("the task was stopped")]
    Cancelled { artifact_created: bool },
    #[error("the task text, the expected content or a run limit is outside the allowed range")]
    InvalidTask,
    #[error("the source must be a regular file within the size limit")]
    InvalidInput,
    #[error("could not open the authorized source file")]
    Input(#[source] std::io::Error),
    #[error("the model run failed")]
    Harness(#[source] RunError),
    #[error("the model service has no quota left")]
    OutOfQuota,
    #[error("the task timed out")]
    Timeout,
    #[error("the tool state is invalid, so the artifact cannot be confirmed")]
    State,
    #[error("the model finished but there is no artifact to verify")]
    MissingArtifact,
    #[error("the artifact was not completely written or saved")]
    IncompleteArtifact,
    #[error("the artifact failed verification")]
    Verification(#[source] VerificationError),
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReadArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) offset: Option<usize>,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct WriteArgs {
    pub(crate) content: String,
}

pub struct Progress {
    pub(crate) messages: Vec<Message>,
    pub(crate) artifact: Option<File>,
}

impl Progress {
    pub fn new(task: &FileTask) -> Self {
        Self {
            messages: vec![Message::User(task.prompt.clone())],
            artifact: None,
        }
    }
}

pub async fn run_file_task(
    model: impl Model,
    task: FileTask,
    progress: Progress,
    cancellation: CancellationToken,
    hook: impl Hook,
) -> Result<TaskReport, TaskError> {
    if cancellation.is_cancelled() {
        return Err(TaskError::Cancelled {
            artifact_created: progress.artifact.is_some(),
        });
    }
    if !task.limits.in_range()
        || task.prompt.trim().is_empty()
        || task.prompt.len() as u64 > FILE_LIMIT
        || task
            .expected
            .as_ref()
            .is_some_and(|s| s.len() as u64 > FILE_LIMIT)
    {
        return Err(TaskError::InvalidTask);
    }
    let input = if task.allows(READ_INPUT_TOOL) {
        let file =
            crate::file_check::input::open_checked(&task.input, FILE_LIMIT).map_err(|error| {
                match error {
                    crate::file_check::input::InputError::InvalidFile => TaskError::InvalidInput,
                    crate::file_check::input::InputError::Io(error) => TaskError::Input(error),
                }
            })?;
        Some(file)
    } else {
        None
    };
    let allow_write = task.allows(WRITE_OUTPUT_TOOL);
    let finished = progress.artifact.map(|file| Artifact {
        file,
        complete: true,
    });
    let artifact = Arc::new(Mutex::new(finished));
    let identity = AgentIdentity {
        name: "file-task".to_owned(),
    };
    let mut agent = AgentRuntime::new(
        MortalAgent::new(AgentId(uuid::Uuid::new_v4().to_string()), identity),
        model,
    )
    .hook(hook)
    .tool(ReadInput {
        source: Mutex::new(input),
        page_bytes: task.limits.page_bytes(),
        cancellation: cancellation.clone(),
    })
    .tool(WriteOutput {
        path: task.output,
        allowed: allow_write,
        artifact: artifact.clone(),
        cancellation: cancellation.clone(),
    })
    .capability(Loop::new().max_turns(task.limits.turns))
    .capability(ToolCalling::new())
    .capability(TextToolCalls::default())
    .time_limit(task.limits.time());
    let response = agent.run(progress.messages, &cancellation).await;
    let mut guard = artifact.lock().map_err(|_| TaskError::State)?;
    let assistant_message = response.result.map_err(|error| match error {
        RunError::Cancelled => TaskError::Cancelled {
            artifact_created: guard.is_some(),
        },
        RunError::TimedOut => TaskError::Timeout,
        RunError::Model(error) if error.failure == ModelFailure::OutOfQuota => {
            TaskError::OutOfQuota
        }
        error => TaskError::Harness(error),
    })?;
    let artifact = guard.as_mut().ok_or(TaskError::MissingArtifact)?;
    if !artifact.complete {
        return Err(TaskError::IncompleteArtifact);
    }
    let state = if let Some(expected) = task.expected {
        verify_file(&mut artifact.file, expected.as_bytes()).map_err(TaskError::Verification)?;
        ArtifactState::Verified
    } else {
        ArtifactState::AwaitingReview
    };
    if cancellation.is_cancelled() {
        return Err(TaskError::Cancelled {
            artifact_created: true,
        });
    }
    Ok(TaskReport {
        artifact: state,
        assistant_message,
    })
}
