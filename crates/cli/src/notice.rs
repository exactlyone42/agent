use crate::output::CheckName;
use crate::prelude::*;
use crate::text::{en_notice_text::en_notice_text, zh_tw_notice_text::zh_tw_notice_text};

pub enum Notice<'a> {
    TaskInterrupted,
    TaskStarted(&'a str),
    TaskCancelled,
    CancelUnconfirmed,
    ToolNotAllowed(&'a str),
    CheckPassed(CheckName),
    CheckFailed(CheckName, &'a str),
    GatewaySkipped,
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
