use crate::prelude::*;
use crate::{
    execute_task::{Execution, cancel_on_interrupt, connect, execute_task},
    open_store::{check_output, open_task_folder},
    request::Request,
};
use agent_platform_agent::task::Progress;

pub async fn run_command(locale: Locale, path: &Path) -> Result<ExitCode, Message> {
    let request = Request::load(path)?;
    let model = connect(&request)?;
    let cancellation = cancel_on_interrupt()?;
    let workspace = std::env::current_dir().map_err(|_| Message::WorkingDirUnavailable)?;
    let spec = request.spec(&workspace, path);
    let mut store = open_store(StoreAccess::Create)?;
    check_output(&spec)?;
    let folder = open_task_folder(&spec)?;
    let (task_id, generation) = store.start_spec(&spec)?;
    let execution = Execution {
        store,
        task_id,
        generation,
        progress: Progress::new(&spec.task, folder),
        task: spec.task,
    };
    execute_task(locale, model, cancellation, execution).await
}
