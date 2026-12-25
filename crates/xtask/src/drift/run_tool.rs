use crate::drift::{exit_result::exit_result, tool_call::ToolCall, tool_failure::tool_failure};
use crate::prelude::*;
use std::process::Stdio;
use std::time::Instant;

const POLL_INTERVAL: Duration = Duration::from_millis(100);
const KILL: &str = "kill";
const INTERRUPT_FLAG: &str = "-INT";

pub(crate) struct ToolEnd {
    pub(crate) status: ExitStatus,
    pub(crate) interrupted: bool,
}

pub fn run_tool(call: &ToolCall) -> Result<(), XtaskError> {
    exit_result(call.program, finish_tool(call)?.status)
}

pub(crate) fn finish_tool(call: &ToolCall) -> Result<ToolEnd, XtaskError> {
    let program = call.program;
    let mut child = Command::new(program)
        .args(&call.arguments)
        .envs(call.environment.iter().copied())
        .current_dir(call.directory)
        .stdin(Stdio::piped())
        .stdout(fs::File::create(call.output)?)
        .stderr(fs::File::create(call.errors)?)
        .spawn()
        .map_err(|error| tool_failure(program, error))?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(call.input.as_bytes())
            .map_err(|error| tool_failure(program, error))?;
    }
    let started = Instant::now();
    let mut interrupt_after = call.interrupt_after;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(ToolEnd {
                status,
                interrupted: interrupt_after != call.interrupt_after,
            });
        }
        let elapsed = started.elapsed();
        if call.timeout.checked_sub(elapsed).is_none() {
            child.kill()?;
            child.wait()?;
            return Err(tool_failure(program, "timed out"));
        }
        let due = interrupt_after.take_if(|after| after.checked_sub(elapsed).is_none());
        if due.is_some() {
            interrupt(child.id())?;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

fn interrupt(process: u32) -> Result<(), XtaskError> {
    let status = Command::new(KILL)
        .args([INTERRUPT_FLAG, &process.to_string()])
        .status()?;
    exit_result(KILL, status)
}
