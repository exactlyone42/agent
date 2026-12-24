use crate::drift::resolve_link::resolve_link;
use pulldown_cmark::{Event, Parser, Tag};

#[derive(PartialEq)]
pub struct Link {
    pub target: String,
    pub(crate) written: String,
}

pub struct LinkedText {
    pub links: Vec<Link>,
    pub body: String,
}

pub fn linked_text(name: &str, content: &str) -> LinkedText {
    let mut linked = LinkedText {
        links: Vec::new(),
        body: String::new(),
    };
    let mut copied = 0;
    for (event, range) in Parser::new(content).into_offset_iter() {
        let Event::Start(Tag::Link { dest_url, .. }) = event else {
            continue;
        };
        linked.links.push(Link {
            target: full_target(name, &dest_url),
            written: dest_url.to_string(),
        });
        if let Some(found) = content[range.clone()].rfind(&*dest_url) {
            let start = range.start + found;
            linked.body.push_str(&content[copied..start]);
            copied = start + dest_url.len();
        }
    }
    linked.body.push_str(&content[copied..]);
    linked
}

fn full_target(name: &str, target: &str) -> String {
    let anchor = target.find('#').map_or("", |start| &target[start..]);
    resolve_link(name, target).map_or_else(|| target.to_owned(), |path| path + anchor)
}
