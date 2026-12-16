use crate::plan::{page::page, plan_text, section_between::section_between, table::table};
use crate::prelude::*;

const ROWS_PER_PAGE: usize = 7;
const CELL_BORDER: char = '|';

pub(crate) fn contract_pages(architecture: &str, first: usize) -> Result<Vec<String>, XtaskError> {
    let section = section_between(
        architecture,
        plan_text::CONTRACT_START,
        plan_text::CONTRACT_END,
    )?;
    let mut rows = section
        .lines()
        .filter_map(|line| line.strip_prefix(CELL_BORDER))
        .filter(|line| !line.trim_start().starts_with(['-', ':']))
        .map(|line| {
            line.trim_end_matches(CELL_BORDER)
                .split(CELL_BORDER)
                .map(str::trim)
                .collect::<Vec<&str>>()
        });
    let headers = rows
        .next()
        .ok_or(XtaskError::PlanSource(plan_text::CONTRACT_START))?;
    let rows: Vec<Vec<&str>> = rows.collect();
    let pages = rows
        .chunks(ROWS_PER_PAGE)
        .enumerate()
        .map(|(index, chunk)| {
            let number = index + 1;
            let title = format!(
                "{}{number}{}",
                plan_text::CONTRACT_TITLE_PREFIX,
                plan_text::CONTRACT_TITLE_SUFFIX
            );
            let body = format!(
                r#"{}<p class="note">{}</p>"#,
                table(&headers, chunk),
                plan_text::CONTRACT_NOTE
            );
            page(first + index, &format!("contracts-{number}"), &title, &body)
        })
        .collect();
    Ok(pages)
}
