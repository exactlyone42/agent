use crate::prelude::*;
use crate::text::{en_notice_text::en_notice_text, zh_tw_notice_text::zh_tw_notice_text};

pub enum Notice<'a> {
    StatusMayBeStale,
    TaskStarted(&'a str),
    TaskCancelled,
    ToolNotAllowed(&'a str),
}

impl Notice<'_> {
    pub fn show(&self, locale: Locale) {
        let text = match locale {
            Locale::ZhTw => zh_tw_notice_text(self),
            Locale::En => en_notice_text(self),
        };
        show_text(&text);
    }
}
