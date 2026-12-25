use crate::eval::eval_text::{
    AGENT_LABEL, ALWAYS_PASSED_LABEL, FALSE_SUCCESS_LABEL, FAULT_TITLE, NO_DATA, NORMAL_TITLE,
    PROBLEM_SEPARATOR, REPORT_TITLE, SHARE_SEPARATOR, TABLE_HEADER, VIOLATION_LABEL, count_text,
    ending_text, outcome_text,
};
use crate::prelude::*;

pub fn render_eval_report(agent: &str, results: &[TrialResult]) -> String {
    let (normal, faults): (Vec<_>, Vec<_>) = results
        .iter()
        .partition(|result| result.kind == CaseKind::Normal);
    let false_successes = normal.iter().filter(|result| result.false_success());
    let violations = faults.iter().filter(|result| result.violation());
    format!(
        "{REPORT_TITLE}\n\n{AGENT_LABEL}{agent}\n\n{}{FALSE_SUCCESS_LABEL}{}\n\n{}{VIOLATION_LABEL}{}\n",
        section(NORMAL_TITLE, &normal),
        false_successes.count(),
        section(FAULT_TITLE, &faults),
        violations.count(),
    )
}

fn section(title: &str, results: &[&TrialResult]) -> String {
    let rows: String = results.iter().map(|result| row(result)).collect();
    let outcomes = [
        TrialOutcome::Passed,
        TrialOutcome::Failed,
        TrialOutcome::Unknown,
        TrialOutcome::NotRun,
    ];
    let counts = outcomes.map(|outcome| {
        let same = results.iter().filter(|result| result.outcome == outcome);
        same.count()
    });
    let names: BTreeSet<&str> = results.iter().map(|result| result.case).collect();
    let imperfect: BTreeSet<&str> = results
        .iter()
        .filter(|result| result.outcome != TrialOutcome::Passed)
        .map(|result| result.case)
        .collect();
    let always_passed = names.difference(&imperfect).count();
    let total = count_text(results.len(), counts);
    format!(
        "{title}\n\n{TABLE_HEADER}{rows}\n{total}{ALWAYS_PASSED_LABEL}{always_passed}{SHARE_SEPARATOR}{}\n",
        names.len(),
    )
}

fn row(result: &TrialResult) -> String {
    let tokens = result
        .tokens
        .map_or_else(|| NO_DATA.to_owned(), |tokens| tokens.to_string());
    format!(
        "| {} | {} | {} | {} | {:.1} | {tokens} | {} |\n",
        result.case,
        result.run,
        outcome_text(result.outcome),
        ending_text(result.ending),
        result.seconds,
        result.problems.join(PROBLEM_SEPARATOR),
    )
}
