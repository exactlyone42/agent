use agent_harness::{Message, Model, ModelError, ToolSpec};
use agent_platform_agent::task::{
    CancellationToken, FileTask, Progress, TASK_TIMEOUT, TaskError, TaskReport, run_file_task,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

#[derive(Clone)]
struct MockModel {
    reply: &'static str,
    asked: Arc<AtomicUsize>,
}

impl MockModel {
    fn text(reply: &'static str) -> Self {
        Self {
            reply,
            asked: Arc::default(),
        }
    }

    fn requests(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl Model for MockModel {
    async fn complete(&self, _: &[Message], _: &[ToolSpec]) -> Result<Message, ModelError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Message::text(self.reply))
    }
}

struct SilentModel;

impl Model for SilentModel {
    async fn complete(&self, _: &[Message], _: &[ToolSpec]) -> Result<Message, ModelError> {
        std::future::pending().await
    }
}

async fn run(model: MockModel, task: FileTask) -> Result<TaskReport, TaskError> {
    let progress = Progress::new(&task);
    run_file_task(
        model,
        task,
        progress,
        CancellationToken::new(),
        (),
        TASK_TIMEOUT,
    )
    .await
}

fn task(prompt: String, expected: Option<String>) -> FileTask {
    FileTask {
        prompt,
        expected,
        input: PathBuf::from("not-authorized-input"),
        output: PathBuf::from("not-authorized-output"),
        allowed_tools: Vec::new(),
    }
}

#[test]
fn allow_list_defaults_to_empty_and_rejects_old_switches() {
    let task = r#"{"prompt":"work","input":"in","output":"out"}"#;
    let parsed: FileTask = serde_json::from_str(task).expect("task");
    assert!(parsed.allowed_tools.is_empty());
    for old in ["allow_read", "allow_write"] {
        let task = format!(r#"{{"prompt":"work","input":"in","output":"out","{old}":true}}"#);
        assert!(serde_json::from_str::<FileTask>(&task).is_err(), "{old}");
    }
}

#[tokio::test]
async fn cancelled_task_never_opens_input_or_requests_model() {
    let model = MockModel::text("done");
    let cancellation = CancellationToken::new();
    cancellation.cancel();
    let mut request = task("work".into(), None);
    request.allowed_tools.push("read_input".into());
    let progress = Progress::new(&request);
    let result = run_file_task(
        model.clone(),
        request,
        progress,
        cancellation,
        (),
        TASK_TIMEOUT,
    )
    .await;
    assert!(matches!(
        result,
        Err(TaskError::Cancelled {
            artifact_created: false
        })
    ));
    assert!(model.requests() == 0);
}

#[tokio::test]
async fn a_task_whose_model_never_answers_ends_as_a_timeout() {
    let request = task("work".into(), None);
    let progress = Progress::new(&request);
    let result = run_file_task(
        SilentModel,
        request,
        progress,
        CancellationToken::new(),
        (),
        Duration::from_millis(20),
    )
    .await;
    assert!(matches!(result, Err(TaskError::Timeout)), "{result:?}");
}

#[tokio::test]
async fn prompt_and_expected_limits_are_checked_before_model_requests() {
    for (prompt, expected, valid) in [
        (String::new(), None, false),
        (" \n\t".into(), None, false),
        ("x".repeat(1_048_575), None, true),
        ("x".repeat(1_048_576), None, true),
        ("x".repeat(1_048_577), None, false),
        ("work".into(), Some("x".repeat(1_048_575)), true),
        ("work".into(), Some("x".repeat(1_048_576)), true),
        ("work".into(), Some("x".repeat(1_048_577)), false),
    ] {
        let model = MockModel::text("done");
        let result = run(model.clone(), task(prompt, expected)).await;
        if valid {
            assert!(
                matches!(result, Err(TaskError::MissingArtifact)),
                "{result:?}"
            );
            assert_eq!(model.requests(), 1);
        } else {
            assert!(matches!(result, Err(TaskError::InvalidTask)), "{result:?}");
            assert!(model.requests() == 0);
        }
    }
}

#[tokio::test]
async fn input_type_and_size_are_checked_before_model_requests()
-> Result<(), Box<dyn std::error::Error>> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!("agent-input-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&root)?;
    let path = root.join("input");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    drop(file);
    for size in [0, 1_048_575, 1_048_576, 1_048_577] {
        std::fs::OpenOptions::new()
            .write(true)
            .open(&path)?
            .set_len(size)?;
        let model = MockModel::text("done");
        let mut request = task("work".into(), None);
        request.input = path.clone();
        request.allowed_tools.push("read_input".into());
        let result = run(model.clone(), request).await;
        if size <= 1_048_576 {
            assert!(
                matches!(result, Err(TaskError::MissingArtifact)),
                "{result:?}"
            );
            assert_eq!(model.requests(), 1);
        } else {
            assert!(matches!(result, Err(TaskError::InvalidInput)), "{result:?}");
            assert!(model.requests() == 0);
        }
    }
    for (input, exists) in [(root.clone(), true), (root.join("missing"), false)] {
        let model = MockModel::text("done");
        let mut request = task("work".into(), None);
        request.input = input;
        request.allowed_tools.push("read_input".into());
        let result = run(model.clone(), request).await;
        if exists {
            assert!(matches!(result, Err(TaskError::InvalidInput)), "{result:?}");
        } else {
            assert!(matches!(result, Err(TaskError::Input(_))), "{result:?}");
        }
        assert!(model.requests() == 0);
    }
    std::fs::remove_file(path)?;
    std::fs::remove_dir(root)?;
    Ok(())
}

#[test]
fn refusals_tell_the_model_why() {
    let refusal = agent_platform_agent::tool_refusal::ToolRefusal::ArtifactExists;
    assert_eq!(
        refusal.to_string(),
        "the artifact was already written and is not written again"
    );
}
