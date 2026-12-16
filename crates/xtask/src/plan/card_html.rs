use crate::plan::{
    card::Card,
    escape::escape,
    plan_text::{CARD_FIELDS, CASE_SEPARATOR, FIELD_SEPARATOR, STAGE_FIELD},
};
use crate::prelude::*;

pub(crate) fn card_html(card: &Card<'_>) -> Result<String, XtaskError> {
    let field = |key: &'static str| {
        card.fields
            .get(key)
            .map(|value| escape(value))
            .ok_or(XtaskError::PlanSource(key))
    };
    let ident = card.ident;
    let mut html = format!(
        r#"<article class="card"><h3 id="{ident}">{ident}{CASE_SEPARATOR}{}</h3><div class="state">{}</div>"#,
        escape(card.title),
        field(STAGE_FIELD)?
    );
    for key in CARD_FIELDS {
        html.push_str(&format!(
            "<p><b>{key}{FIELD_SEPARATOR}</b>{}</p>",
            field(key)?
        ));
    }
    html.push_str("</article>");
    Ok(html)
}
