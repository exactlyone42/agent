use crate::eval::{
    agent_platform_call::agent_platform_call,
    check_folder::check_folder,
    codex_call::codex_call,
    eval_cases::find_case,
    eval_text::{FOLDER_PASSED, REPORT_LABEL},
    render_eval_report::render_eval_report,
    run_suite::run_suite,
};
use crate::prelude::*;

const EVAL_DIRECTORY: &str = ".runtime/eval";
const REPORT_FILE: &str = "report.md";

pub fn eval_task(root: &Path, arguments: &[String], pace: &Pace) -> Result<Outcome, XtaskError> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        ["own", program, endpoint, model] => {
            let agent = agent_platform_call(program, endpoint, model);
            suite(root, pace, &format!("{program} {model}"), "own", &agent)
        }
        ["codex", program, model] => {
            let agent = codex_call(program, model);
            suite(root, pace, &format!("{program} {model}"), "codex", &agent)
        }
        ["prepare", name, folder] => {
            known_case(name)?.write_to(Path::new(folder))?;
            Ok(Outcome::Passed)
        }
        ["check", name, folder] => check(known_case(name)?, Path::new(folder)),
        _ => Err(XtaskError::EvalUsage),
    }
}

fn known_case(name: &str) -> Result<&'static EvalCase, XtaskError> {
    find_case(name).ok_or(XtaskError::EvalUsage)
}

fn check(case: &EvalCase, folder: &Path) -> Result<Outcome, XtaskError> {
    let problems = check_folder(case, folder)?;
    if problems.is_empty() {
        println!("{FOLDER_PASSED}");
    }
    for problem in &problems {
        println!("{problem}");
    }
    Ok(Outcome::judge(problems.is_empty()))
}

fn suite(
    root: &Path,
    pace: &Pace,
    title: &str,
    name: &str,
    agent: &impl Fn(&Trial) -> Result<AgentReply, XtaskError>,
) -> Result<Outcome, XtaskError> {
    let folder = format!("{EVAL_DIRECTORY}/{name}-{}", now_seconds() as u64);
    let out = root.join(&folder);
    fs::create_dir_all(&out)?;
    let results = run_suite(&out, pace, agent)?;
    let report = render_eval_report(title, &results);
    fs::write(out.join(REPORT_FILE), &report)?;
    println!("{report}\n{REPORT_LABEL}{folder}/{REPORT_FILE}");
    let passed = results
        .iter()
        .all(|result| result.outcome == TrialOutcome::Passed);
    Ok(Outcome::judge(passed))
}
