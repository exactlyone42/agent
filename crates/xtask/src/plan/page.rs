use crate::plan::plan_text::{PAGE_FOOTER, PAGE_SUBTITLE};

pub(crate) fn page(number: usize, ident: &str, title: &str, body: &str) -> String {
    format!(
        r#"<section class="page" id="{ident}"><h1>{title}</h1><p class="sub">{PAGE_SUBTITLE}</p>{body}<div class="foot">{number}{PAGE_FOOTER}</div></section>"#
    )
}
