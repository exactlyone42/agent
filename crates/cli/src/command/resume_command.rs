use crate::prelude::*;
use crate::{
    execute_task::{Execution, cancel_on_interrupt, connect, execute_task},
    open_store::{check_output, open_task_folder},
    request::Request,
};
use agent_platform_agent::store::TaskSpec;

pub async fn resume_command(locale: Locale, task_id: &str) -> Result<ExitCode, Message> {
    let mut store = open_store(StoreAccess::Write)?;
    let interrupted = store.take_over(task_id)?;
    let spec = interrupted.spec.clone();
    let request = unchanged_request(&spec)?;
    check_output(&spec)?;
    let folder = open_task_folder(&spec)?;
    let generation = interrupted.generation;
    let progress = interrupted
        .into_progress(folder)
        .map_err(Message::TaskFilesChanged)?;
    let model = connect(&request)?;
    let cancellation = cancel_on_interrupt()?;
    let generation = store.begin_again(task_id, generation)?;
    if store.cancel_requested(task_id)? {
        cancellation.cancel();
    }
    let execution = Execution {
        store,
        task_id: task_id.into(),
        generation,
        task: spec.task,
        progress,
    };
    execute_task(locale, model, cancellation, execution).await
}

fn unchanged_request(spec: &TaskSpec) -> Result<Request, Message> {
    let changed = || Message::TaskFilesChanged(spec.task_file.clone());
    let request = Request::load(&spec.task_file).map_err(|error| match error {
        Message::EndpointRejected | Message::SettingsInvalid(_) => error,
        _ => changed(),
    })?;
    if request.spec(&spec.workspace, &spec.task_file) != *spec {
        return Err(changed());
    }
    Ok(request)
}
