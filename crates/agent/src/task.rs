use crate::edit_file::EditFile;
use crate::file_check::{
    input::{InputError, open_checked},
    verification::{VerificationError, verify_file},
};
use crate::list_files::ListFiles;
use crate::prelude::*;
use crate::read_file::ReadFile;
use crate::read_input::ReadInput;
use crate::runtime::agent_runtime::AgentRuntime;
use crate::task_folder::TaskFolder;
use crate::task_limits::TaskLimits;
use crate::task_settings::FOLDER_TOOLS;
use crate::write_output::{Artifact, WriteOutput};
use agent_harness::{AgentId, AgentIdentity};
use agent_harness_capabilities::{Loop, TextToolCalls, ToolCalling};

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileTask {
    pub prompt: String,
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub folder: Option<PathBuf>,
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

    fn is_acceptable(&self) -> bool {
        let fits = |text: &str| text.len() as u64 <= FILE_LIMIT;
        let has_result = self.output.is_some() || self.folder.is_some();
        let has_paths = (self.input.is_some() || !self.allows(READ_INPUT_TOOL))
            && (self.output.is_some() || !self.allows(WRITE_OUTPUT_TOOL))
            && (self.folder.is_some() || !FOLDER_TOOLS.iter().any(|tool| self.allows(tool)));
        let source_in_folder = self
            .input
            .as_ref()
            .zip(self.folder.as_ref())
            .is_some_and(|(input, folder)| input.starts_with(folder));
        let edits_alone =
            !self.allows(EDIT_FILE_TOOL) || (self.output.is_none() && !source_in_folder);
        let can_verify = self.expected.is_none() || self.output.is_some();
        self.limits.in_range()
            && !self.prompt.trim().is_empty()
            && fits(&self.prompt)
            && self.expected.as_deref().is_none_or(fits)
            && has_result
            && has_paths
            && edits_alone
            && can_verify
    }

    fn open_input(&self) -> Result<Option<File>, TaskError> {
        if !self.allows(READ_INPUT_TOOL) {
            return Ok(None);
        }
        let path = self.input.as_ref().ok_or(TaskError::InvalidTask)?;
        let file = open_checked(path, FILE_LIMIT).map_err(|error| match error {
            InputError::InvalidFile => TaskError::InvalidInput,
            InputError::Io(error) => TaskError::Input(error),
        })?;
        Ok(Some(file))
    }

    fn check_artifact(&self, artifact: Option<&mut Artifact>) -> Result<ArtifactState, TaskError> {
        if self.output.is_none() {
            return Ok(ArtifactState::AwaitingReview);
        }
        let artifact = artifact.ok_or(TaskError::MissingArtifact)?;
        if !artifact.complete {
            return Err(TaskError::IncompleteArtifact);
        }
        let Some(expected) = &self.expected else {
            return Ok(ArtifactState::AwaitingReview);
        };
        verify_file(&mut artifact.file, expected.as_bytes()).map_err(TaskError::Verification)?;
        Ok(ArtifactState::Verified)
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
    pub artifact_created: bool,
    pub assistant_message: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    #[error("the task was stopped")]
    Cancelled { artifact_created: bool },
    #[error(
        "the task text, the expected content, a run limit or the mix of files and tools is not allowed"
    )]
    InvalidTask,
    #[error("the source must be a regular file within the size limit")]
    InvalidInput,
    #[error("could not open the authorized source file")]
    Input(#[source] std::io::Error),
    #[error("the model run failed")]
    Harness(#[source] RunError),
    #[error("the model service has no quota left")]
    OutOfQuota,
    #[error("the model service did not accept the key")]
    KeyRejected,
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

pub struct Progress {
    pub(crate) messages: Vec<Message>,
    pub(crate) artifact: Option<File>,
    pub(crate) folder: Option<TaskFolder>,
}

impl Progress {
    pub fn new(task: &FileTask, folder: Option<TaskFolder>) -> Self {
        Self {
            messages: vec![Message::User(task.prompt.clone())],
            artifact: None,
            folder,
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
    if !task.is_acceptable() {
        return Err(TaskError::InvalidTask);
    }
    let input = task.open_input()?;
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
    .hook(hook);
    if task.input.is_some() {
        agent = agent.tool(ReadInput {
            source: Mutex::new(input),
            page_bytes: task.limits.page_bytes(),
            cancellation: cancellation.clone(),
        });
    }
    if let Some(path) = &task.output {
        agent = agent.tool(WriteOutput {
            path: path.clone(),
            allowed: task.allows(WRITE_OUTPUT_TOOL),
            artifact: artifact.clone(),
            cancellation: cancellation.clone(),
        });
    }
    if let Some(folder) = progress.folder {
        agent = with_folder_tools(agent, folder.into(), &task, &cancellation);
    }
    let mut agent = agent
        .capability(Loop::new().max_turns(task.limits.turns))
        .capability(ToolCalling::new())
        .capability(TextToolCalls::default())
        .time_limit(task.limits.time());
    let response = agent.run(progress.messages, &cancellation).await;
    let mut guard = artifact.lock().map_err(|_| TaskError::State)?;
    let artifact_created = guard.is_some();
    let assistant_message = response
        .result
        .map_err(|error| failed_run(error, artifact_created))?;
    let state = task.check_artifact(guard.as_mut())?;
    if cancellation.is_cancelled() {
        return Err(TaskError::Cancelled { artifact_created });
    }
    Ok(TaskReport {
        artifact: state,
        artifact_created,
        assistant_message,
    })
}

fn with_folder_tools<M: Model, H: Hook>(
    agent: AgentRuntime<M, H>,
    folder: Arc<TaskFolder>,
    task: &FileTask,
    cancellation: &CancellationToken,
) -> AgentRuntime<M, H> {
    agent
        .tool(ListFiles {
            folder: folder.clone(),
            page_bytes: task.limits.page_bytes(),
            cancellation: cancellation.clone(),
        })
        .tool(ReadFile {
            folder: folder.clone(),
            page_bytes: task.limits.page_bytes(),
            cancellation: cancellation.clone(),
        })
        .tool(EditFile {
            folder,
            cancellation: cancellation.clone(),
        })
}

fn failed_run(error: RunError, artifact_created: bool) -> TaskError {
    match error {
        RunError::Cancelled => TaskError::Cancelled { artifact_created },
        RunError::TimedOut => TaskError::Timeout,
        RunError::Model(error) if error.failure == ModelFailure::OutOfQuota => {
            TaskError::OutOfQuota
        }
        RunError::Model(error) if error.failure == ModelFailure::KeyRejected => {
            TaskError::KeyRejected
        }
        error => TaskError::Harness(error),
    }
}
