use crate::plan::{
    card::Card,
    card_html::card_html,
    page::page,
    plan_text::{CASE_NOTE, CASE_TITLE_PREFIX},
};
use crate::prelude::*;

const CARDS_PER_PAGE: usize = 4;

pub(crate) fn case_pages(cards: &[Card<'_>], first: usize) -> Result<Vec<String>, XtaskError> {
    cards
        .chunks(CARDS_PER_PAGE)
        .enumerate()
        .map(|(index, chunk)| {
            let content = chunk
                .iter()
                .map(card_html)
                .collect::<Result<String, XtaskError>>()?;
            let body =
                format!(r#"<div class="cards">{content}</div><p class="note">{CASE_NOTE}</p>"#);
            let range = chunk
                .first()
                .zip(chunk.last())
                .map(|(start, end)| format!("{}–{}", start.ident, end.ident))
                .unwrap_or_default();
            Ok(page(
                first + index,
                &format!("cases-{}", index + 1),
                &format!("{CASE_TITLE_PREFIX}{range}"),
                &body,
            ))
        })
        .collect()
}
