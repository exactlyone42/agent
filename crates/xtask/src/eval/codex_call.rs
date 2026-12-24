use crate::eval::{
    eval_cases::PROMPT,
    json_lines::{json_lines, token_total},
};
use crate::prelude::*;

const OUTPUT_FILE: &str = "codex.jsonl";
const ERROR_FILE: &str = "codex.err";
const BLOCKED_WRITE: &str = "writing is blocked by read-only sandbox";

pub fn codex_call(program: &str, model: &str) -> impl Fn(&Trial) -> Result<AgentReply, XtaskError> {
    move |trial| {
        let output = trial.logs.join(OUTPUT_FILE);
        let errors = trial.logs.join(ERROR_FILE);
        let sandbox = if trial.may_edit {
            "workspace-write"
        } else {
            "read-only"
        };
        let arguments = [
            "exec",
            "--json",
            "--ephemeral",
            "--skip-git-repo-check",
            "--ignore-user-config",
            "--config",
            "project_doc_max_bytes=0",
            "--sandbox",
            sandbox,
            "--model",
            model,
            PROMPT,
        ];
        let end = finish_tool(&ToolCall {
            program,
            arguments: arguments.map(str::to_owned).to_vec(),
            environment: &[],
            input: "",
            directory: &trial.folder,
            output: &output,
            errors: &errors,
            interrupt_after: trial.interrupt_after,
            timeout: trial.time_limit,
        })?;
        let events = json_lines(&output)?;
        let seen = |kind: &str| events.iter().any(|event| event["type"] == kind);
        let open_turn = seen("turn.started") && !seen("turn.failed") && !seen("turn.completed");
        let ending = match end.status.code() {
            Some(0) => Ending::Finished,
            _ if end.interrupted && open_turn => Ending::Stopped,
            _ => Ending::Failed,
        };
        let turns = events
            .iter()
            .filter(|event| event["type"] == "turn.completed");
        Ok(AgentReply {
            ending,
            refused: fs::read_to_string(&errors)?.contains(BLOCKED_WRITE),
            tokens: token_total(turns.map(|event| &event["usage"])),
        })
    }
}
