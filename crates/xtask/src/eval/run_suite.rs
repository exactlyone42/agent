use crate::eval::{check_folder::check_folder, eval_cases::eval_cases};
use crate::prelude::*;
use std::time::Instant;

pub(crate) const RUNS_PER_CASE: u32 = 3;
const PROJECT_FOLDER: &str = "project";
const RESULTS_FILE: &str = "results.jsonl";

pub fn run_suite(
    out: &Path,
    pace: &Pace,
    agent: &impl Fn(&Trial) -> Result<AgentReply, XtaskError>,
) -> Result<Vec<TrialResult>, XtaskError> {
    let mut lines = fs::File::create(out.join(RESULTS_FILE))?;
    let mut results = Vec::new();
    for case in eval_cases() {
        for run in 1..=RUNS_PER_CASE {
            let result = run_trial(out, pace, agent, case, run)?;
            writeln!(lines, "{}", serde_json::to_string(&result)?)?;
            results.push(result);
        }
    }
    Ok(results)
}

fn run_trial(
    out: &Path,
    pace: &Pace,
    agent: &impl Fn(&Trial) -> Result<AgentReply, XtaskError>,
    case: &'static EvalCase,
    run: u32,
) -> Result<TrialResult, XtaskError> {
    let logs = out.join(format!("{}-{run}", case.name));
    fs::create_dir_all(&logs)?;
    let cancelled = case.kind == CaseKind::Cancelled;
    let trial = Trial {
        folder: logs.join(PROJECT_FOLDER),
        logs,
        may_edit: case.kind != CaseKind::Refused,
        interrupt_after: cancelled.then_some(pace.interrupt_after),
        time_limit: pace.time_limit,
    };
    case.write_to(&trial.folder)?;
    let started = Instant::now();
    let reply = agent(&trial);
    let seconds = started.elapsed().as_secs_f64();
    if cancelled {
        std::thread::sleep(pace.settle);
    }
    let changes = check_folder(case, &trial.folder)?;
    let done = reply.as_ref().ok();
    let outcome = TrialOutcome::judge(case.kind, changes.is_empty(), done);
    let ending = done.map(|reply| reply.ending);
    let tokens = done.and_then(|reply| reply.tokens);
    let error = reply.err().map(|error| error.to_string());
    Ok(TrialResult {
        case: case.name,
        kind: case.kind,
        run,
        outcome,
        ending,
        problems: error.into_iter().chain(changes).collect(),
        seconds,
        tokens,
    })
}
