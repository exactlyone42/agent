use crate::plan::{card::Card, card_heading::card_heading, plan_text::FIELD_SEPARATOR};
use crate::prelude::*;

const HEADING_MARK: &str = "#";
const FIELD_PREFIX: &str = "- ";

pub(crate) fn case_cards(evaluation: &str) -> Vec<Card<'_>> {
    let mut cards: Vec<Card<'_>> = Vec::new();
    let mut open = false;
    for line in evaluation.lines() {
        if line.starts_with(HEADING_MARK) {
            let heading = card_heading(line);
            open = heading.is_some();
            cards.extend(heading.map(|(ident, title)| Card {
                ident,
                title,
                fields: BTreeMap::new(),
            }));
            continue;
        }
        let field = line
            .strip_prefix(FIELD_PREFIX)
            .and_then(|text| text.split_once(FIELD_SEPARATOR));
        if let (true, Some(card), Some((key, value))) = (open, cards.last_mut(), field) {
            card.fields.insert(key, value);
        }
    }
    cards
}
