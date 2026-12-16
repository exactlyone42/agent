use crate::plan::{
    absolute_link::absolute_link,
    case_cards::case_cards,
    case_pages::case_pages,
    contract_pages::contract_pages,
    markdown_html::markdown_html,
    page::page,
    plan_text::{FAULT_END, FAULT_START, FAULT_TITLE},
    section_between::section_between,
};
use crate::prelude::*;

const TEMPLATE_FILE: &str = "scripts/diagrams/PLAN.html";
const OUTPUT_FILE: &str = "docs/diagrams/PLAN.html";
const PLAN_FILE: &str = "PLAN.md";
const ARCHITECTURE_FILE: &str = "docs/design/architecture.md";
const EVALUATION_FILE: &str = "docs/research/evaluation.md";
const STATIC_PAGE_MARK: &str = r#"class="page""#;
const GENERATED_SLOT: &str = "{{generated}}";
const CANONICAL_SLOT: &str = "{{canonical}}";
const CARD_COUNT: usize = 36;

pub(crate) fn render_plan(root: &Path) -> Result<Outcome, XtaskError> {
    let root = fs::canonicalize(root)?;
    let read = |name: &str| fs::read_to_string(root.join(name));
    let template = read(TEMPLATE_FILE)?;
    let evaluation = read(EVALUATION_FILE)?;
    let first = template.matches(STATIC_PAGE_MARK).count() + 1;

    let mut pages = contract_pages(&read(ARCHITECTURE_FILE)?, first)?;
    let cards = case_cards(&evaluation);
    if cards.len() != CARD_COUNT {
        return Err(XtaskError::PlanSource(EVALUATION_FILE));
    }
    pages.extend(case_pages(&cards, first + pages.len())?);
    let faults = section_between(&evaluation, FAULT_START, FAULT_END)?;
    pages.push(page(
        first + pages.len(),
        "faults",
        FAULT_TITLE,
        &markdown_html(faults, str::to_string),
    ));

    let canonical = markdown_html(&read(PLAN_FILE)?, |target| absolute_link(&root, target));
    let document = template
        .replace(GENERATED_SLOT, &pages.concat())
        .replace(CANONICAL_SLOT, &canonical);
    fs::write(root.join(OUTPUT_FILE), document)?;
    println!(
        "{OUTPUT_FILE}: {} designed pages, {} acceptance cards",
        first - 1 + pages.len(),
        cards.len()
    );
    Ok(Outcome::Passed)
}
