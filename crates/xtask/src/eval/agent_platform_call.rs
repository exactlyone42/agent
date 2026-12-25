use crate::eval::{
    eval_cases::PROMPT,
    json_lines::{json_lines, token_total},
};
use crate::prelude::*;

const STATE_VARIABLE: &str = "AGENT_STATE_DIR";
const STATE_FOLDER: &str = "state";
const TASK_FILE: &str = "task.json";
const READ_TOOLS: [&str; 2] = ["list_files", "read_file"];
const EDIT_TOOL: &str = "edit_file";
const TURN_LIMIT: u32 = 20;
const EVENT_KEY: &str = "event_type";
const MODEL_EVENT: &str = "model_called";
const REFUSED_EVENT: &str = "approval_denied";

pub fn agent_platform_call(
    program: &str,
    endpoint: &str,
    model: &str,
) -> impl Fn(&Trial) -> Result<AgentReply, XtaskError> {
    move |trial| {
        let folder = trial.folder.file_name().map(Path::new).map(text);
        let edit = trial.may_edit.then_some(EDIT_TOOL);
        let tools: Vec<&str> = READ_TOOLS.into_iter().chain(edit).collect();
        let task = json!({
            "endpoint": endpoint,
            "model": model,
            "task": {
                "prompt": PROMPT,
                "folder": folder,
                "allowed_tools": tools,
                "limits": {"turns": TURN_LIMIT, "seconds": trial.time_limit.as_secs()},
            },
        });
        fs::write(trial.logs.join(TASK_FILE), task.to_string())?;
        let end = call(program, trial, &["run", TASK_FILE], trial.interrupt_after)?;
        let ending = match end.status.code() {
            Some(0 | 2) => Ending::Finished,
            Some(130) => Ending::Stopped,
            _ => Ending::Failed,
        };
        let started = json_lines(&trial.logs.join("run.jsonl"))?;
        let Some(id) = started.iter().find_map(|line| line["task_id"].as_str()) else {
            return Ok(AgentReply {
                ending,
                refused: false,
                tokens: None,
            });
        };
        call(program, trial, &["events", id, "--follow"], None)?;
        let events = json_lines(&trial.logs.join("events.jsonl"))?;
        let calls = events
            .iter()
            .filter(|event| event[EVENT_KEY] == MODEL_EVENT);
        Ok(AgentReply {
            ending,
            refused: events.iter().any(|event| event[EVENT_KEY] == REFUSED_EVENT),
            tokens: token_total(calls.map(|event| &event["model_call"])),
        })
    }
}

fn call(
    program: &str,
    trial: &Trial,
    arguments: &[&str],
    interrupt_after: Option<Duration>,
) -> Result<ToolEnd, XtaskError> {
    let state = text(&trial.logs.join(STATE_FOLDER));
    let name = arguments[0];
    finish_tool(&ToolCall {
        program,
        arguments: arguments.iter().map(|part| (*part).to_owned()).collect(),
        environment: &[(STATE_VARIABLE, &state)],
        input: "",
        directory: &trial.logs,
        output: &trial.logs.join(format!("{name}.jsonl")),
        errors: &trial.logs.join(format!("{name}.err")),
        interrupt_after,
        timeout: trial.time_limit,
    })
}
