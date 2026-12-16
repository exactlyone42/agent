use crate::plan::plan_text::CASE_SEPARATOR;

const CARD_PREFIX: &str = "### ";
const CARD_LETTER: char = 'A';

pub(crate) fn card_heading(line: &str) -> Option<(&str, &str)> {
    let (ident, title) = line.strip_prefix(CARD_PREFIX)?.split_once(CASE_SEPARATOR)?;
    let number = ident.strip_prefix(CARD_LETTER)?;
    let numbered = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    numbered.then_some((ident, title))
}
