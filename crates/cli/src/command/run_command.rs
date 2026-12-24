use crate::prelude::*;
use crate::{
    output::{Cancelled, Finished, Started},
    request::Request,
    settings::{INTERRUPTED_EXIT_CODE, MODEL_REQUEST_TIMEOUT, REVIEW_NEEDED_EXIT_CODE},
    watch_cancel::watch_cancel,
};
use agent_harness_openai::OpenAi;
use agent_platform_agent::{
    store::TaskSpec,
    task::{CancellationToken, TASK_TIMEOUT, run_file_task},
    task_approval::task_gate,
};
use std::sync::{Arc, Mutex};

pub async fn run_command(locale: Locale, path: &Path) -> Result<ExitCode, Message> {
    let mut request = Request::load(path)?;
    let key = match std::env::var(API_KEY_ENV) {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => String::new(),
        Err(_) => return Err(Message::ApiKeyInvalid),
    };
    let model = OpenAi::new(
        &request.endpoint,
        request.model.clone(),
        key,
        MODEL_REQUEST_TIMEOUT,
    )
    .map_err(|_| Message::ModelClientFailed)?;
    let cancellation = CancellationToken::new();
    let signal_cancellation = cancellation.clone();
    let mut interrupted = false;
    ctrlc::try_set_handler(move || {
        if interrupted {
            std::process::exit(i32::from(INTERRUPTED_EXIT_CODE));
        }
        interrupted = true;
        signal_cancellation.cancel();
    })
    .map_err(|_| Message::InterruptHandlerFailed)?;
    let workspace = std::env::current_dir().map_err(|_| Message::WorkingDirUnavailable)?;
    request.task.input = workspace.join(&request.task.input);
    request.task.output = workspace.join(&request.task.output);
    let spec = TaskSpec {
        workspace,
        endpoint: request.endpoint.to_string(),
        model: request.model.clone(),
        task: request.task.clone(),
    };
    let mut store = open_store(StoreAccess::Create)?;
    let (task_id, generation) = store.start_spec(&spec)?;
    let store = Arc::new(Mutex::new(store));
    let gate = task_gate(store.clone(), task_id.clone(), cancellation.clone());
    let announced = print_json(&Started {
        state: TaskState::Running.as_str(),
        task_id: &task_id,
    });
    let watched = watch_cancel(store.clone(), task_id.clone(), cancellation.clone());
    if announced.is_err() || watched.is_err() {
        cancellation.cancel();
    }
    Notice::TaskStarted(&task_id).show(locale);
    let result = run_file_task(model, request.task, cancellation, gate, TASK_TIMEOUT).await;
    let mut store = store.lock().map_err(|_| Message::TaskRecordPoisoned)?;
    store
        .finish(&task_id, generation, &result)
        .map_err(Message::FinishUnconfirmed)?;
    announced?;
    watched?;
    for name in store.denied_tools(&task_id)? {
        Notice::ToolNotAllowed(&name).show(locale);
    }
    let recorded_state = store.status(&task_id)?.recorded_state;
    let report = match result {
        Err(TaskError::Cancelled { artifact_created }) => {
            print_json(&Cancelled {
                artifact_created,
                state: &recorded_state,
                task_id: &task_id,
            })?;
            Notice::TaskCancelled.show(locale);
            return Ok(ExitCode::from(INTERRUPTED_EXIT_CODE));
        }
        other => other?,
    };
    if recorded_state == TaskState::OutcomeUnknown.as_str() {
        return Err(Message::OutcomeUnknown);
    }
    print_json(&Finished {
        artifact: &report.artifact,
        assistant_message: &report.assistant_message,
        task_id: &task_id,
    })?;
    Ok(if report.artifact == ArtifactState::Verified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(REVIEW_NEEDED_EXIT_CODE)
    })
}
