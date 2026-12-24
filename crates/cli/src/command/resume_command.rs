use crate::prelude::*;
use crate::{
    execute_task::{Execution, cancel_on_interrupt, connect, execute_task},
    request::Request,
};

pub async fn resume_command(locale: Locale, task_id: &str) -> Result<ExitCode, Message> {
    let mut store = open_store(StoreAccess::Write)?;
    let interrupted = store.take_over(task_id)?;
    let request = Request::from_spec(&interrupted.spec)?;
    let generation = interrupted.generation;
    let progress = interrupted
        .into_progress()
        .map_err(Message::TaskFilesChanged)?;
    let model = connect(&request)?;
    let cancellation = cancel_on_interrupt()?;
    let generation = store.begin_again(task_id, generation)?;
    let execution = Execution {
        store,
        task_id: task_id.into(),
        generation,
        task: request.task,
        progress,
    };
    execute_task(locale, model, cancellation, execution).await
}
