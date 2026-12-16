use pulldown_cmark::{Event, Options, Parser, Tag, html};

pub(crate) fn markdown_html(text: &str, rewrite: impl Fn(&str) -> String) -> String {
    let events = Parser::new_ext(text, Options::ENABLE_TABLES).map(|mut event| {
        if let Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) = &mut event {
            *dest_url = rewrite(dest_url).into();
        }
        event
    });
    let mut rendered = String::new();
    html::push_html(&mut rendered, events);
    rendered
}
