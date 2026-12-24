use agent_platform_xtask::{REAL_PACE, Task, eval_task, exit_status, repo_root};
use std::process::ExitCode;

const EVAL_TASK: &str = "eval";
const USAGE_STATUS: u8 = 2;

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let name = arguments.next();
    if name.as_deref() == Some(EVAL_TASK) {
        let arguments: Vec<String> = arguments.collect();
        return exit_status(eval_task(&repo_root(), &arguments, &REAL_PACE));
    }
    let Some(task) = Task::parse(name.as_deref()) else {
        eprintln!("usage: cargo xtask gate|all|drift|drift-scan|plan|eval");
        return ExitCode::from(USAGE_STATUS);
    };
    exit_status(task.run(&repo_root()))
}
