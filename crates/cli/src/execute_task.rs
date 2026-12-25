use crate::prelude::*;
use crate::{
    output::{Cancelled, Finished, Started},
    request::Request,
    settings::{INTERRUPTED_EXIT_CODE, MODEL_REQUEST_TIMEOUT, REVIEW_NEEDED_EXIT_CODE},
    watch_cancel::watch_cancel,
};
use agent_harness_openai::OpenAi;
use agent_platform_agent::{
    TaskJournal,
    store::TaskStore,
    task::{CancellationToken, FileTask, Progress, TaskReport, run_file_task},
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

pub struct Execution {
    pub store: TaskStore,
    pub task_id: String,
    pub generation: i64,
    pub task: FileTask,
    pub progress: Progress,
}

pub fn connect(request: &Request) -> Result<OpenAi, Message> {
    open_service(&request.endpoint, &request.model, MODEL_REQUEST_TIMEOUT)
        .map(|model| model.parameters(request.model_parameters.clone()))
}

pub fn open_service(
    endpoint: &url::Url,
    model: &str,
    timeout: Duration,
) -> Result<OpenAi, Message> {
    let key = match std::env::var(API_KEY_ENV) {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => String::new(),
        Err(_) => return Err(Message::ApiKeyInvalid),
    };
    OpenAi::new(endpoint, model, key, timeout).map_err(|_| Message::ModelClientFailed)
}

pub fn cancel_on_interrupt() -> Result<CancellationToken, Message> {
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
    Ok(cancellation)
}

pub async fn execute_task(
    locale: Locale,
    model: OpenAi,
    cancellation: CancellationToken,
    execution: Execution,
) -> Result<ExitCode, Message> {
    let Execution {
        store,
        task_id,
        generation,
        task,
        progress,
    } = execution;
    let store = Arc::new(Mutex::new(store));
    let journal = TaskJournal::new(store.clone(), task_id.clone(), cancellation.clone());
    let announced = print_json(&Started {
        state: TaskState::Running.as_str(),
        task_id: &task_id,
    });
    let watched = watch_cancel(store.clone(), task_id.clone(), cancellation.clone());
    if announced.is_err() || watched.is_err() {
        cancellation.cancel();
    }
    Notice::TaskStarted(&task_id).show(locale);
    let result = run_file_task(model, task, progress, cancellation, journal).await;
    let mut store = store.lock().map_err(|_| Message::TaskRecordPoisoned)?;
    store
        .finish(&task_id, generation, &result)
        .map_err(Message::FinishUnconfirmed)?;
    announced?;
    watched?;
    report_result(locale, &store, &task_id, result)
}

fn report_result(
    locale: Locale,
    store: &TaskStore,
    task_id: &str,
    result: Result<TaskReport, TaskError>,
) -> Result<ExitCode, Message> {
    for name in store.denied_tools(task_id)? {
        Notice::ToolNotAllowed(&name).show(locale);
    }
    let record = store.status(task_id)?;
    let report = match result {
        Err(TaskError::Cancelled { .. }) => {
            print_json(&Cancelled {
                artifact_created: record.artifact_created == Some(true),
                state: &record.recorded_state,
                task_id,
            })?;
            Notice::TaskCancelled.show(locale);
            return Ok(ExitCode::from(INTERRUPTED_EXIT_CODE));
        }
        other => other?,
    };
    if record.recorded_state == TaskState::OutcomeUnknown.as_str() {
        return Err(StoreError::OutcomeUnknown.into());
    }
    print_json(&Finished {
        artifact: &report.artifact,
        assistant_message: &report.assistant_message,
        task_id,
    })?;
    Ok(if report.artifact == ArtifactState::Verified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(REVIEW_NEEDED_EXIT_CODE)
    })
}
