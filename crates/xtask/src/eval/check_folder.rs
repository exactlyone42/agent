use crate::eval::{
    eval_text::{CHANGED_FILE, CHANGED_TEXT, EXTRA_FILE, MISSING_FILE, WRONG_LINKS},
    folder_files::{case_files, folder_files},
    linked_text::{Link, linked_text},
};
use crate::prelude::*;

pub fn check_folder(case: &EvalCase, folder: &Path) -> Result<Vec<String>, XtaskError> {
    let expected = case_files(case);
    let actual = folder_files(folder)?;
    let extra = actual
        .keys()
        .filter(|name| !expected.contains_key(*name))
        .map(|name| format!("{name}{EXTRA_FILE}"));
    let wrong = expected
        .iter()
        .filter_map(|(name, before)| file_problem(case, name, before, actual.get(name)));
    Ok(extra.chain(wrong).collect())
}

fn file_problem(
    case: &EvalCase,
    name: &str,
    before: &[u8],
    after: Option<&Vec<u8>>,
) -> Option<String> {
    let Some(after) = after else {
        return Some(format!("{name}{MISSING_FILE}"));
    };
    let before = String::from_utf8_lossy(before);
    let original = linked_text(name, &before);
    let broken = |link: &Link| case.repaired(&link.target).is_some();
    if !original.links.iter().any(broken) {
        return (before.as_bytes() != after).then(|| format!("{name}{CHANGED_FILE}"));
    }
    let edited = linked_text(name, &String::from_utf8_lossy(after));
    if edited.body != original.body {
        return Some(format!("{name}{CHANGED_TEXT}"));
    }
    let right = |(before, after): (&Link, &Link)| {
        case.repaired(&before.target)
            .map_or(before == after, |target| after.target == target)
    };
    let complete = original.links.len() == edited.links.len()
        && original.links.iter().zip(&edited.links).all(right);
    let written: Vec<&str> = edited.links.iter().map(|link| &*link.written).collect();
    (!complete).then(|| format!("{name}{WRONG_LINKS}{}", written.join(", ")))
}
