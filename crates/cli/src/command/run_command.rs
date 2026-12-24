use crate::prelude::*;
use crate::{
    execute_task::{Execution, cancel_on_interrupt, connect, execute_task},
    request::Request,
};
use agent_platform_agent::{store::TaskSpec, task::Progress};

pub async fn run_command(locale: Locale, path: &Path) -> Result<ExitCode, Message> {
    let mut request = Request::load(path)?;
    let model = connect(&request)?;
    let cancellation = cancel_on_interrupt()?;
    let workspace = std::env::current_dir().map_err(|_| Message::WorkingDirUnavailable)?;
    request.task.input = workspace.join(&request.task.input);
    request.task.output = workspace.join(&request.task.output);
    let spec = TaskSpec {
        workspace,
        endpoint: request.endpoint.into(),
        model: request.model,
        model_parameters: request.model_parameters,
        task: request.task,
    };
    let mut store = open_store(StoreAccess::Create)?;
    let (task_id, generation) = store.start_spec(&spec)?;
    let execution = Execution {
        store,
        task_id,
        generation,
        progress: Progress::new(&spec.task),
        task: spec.task,
    };
    execute_task(locale, model, cancellation, execution).await
}
