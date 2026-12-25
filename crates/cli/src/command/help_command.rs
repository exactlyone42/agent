use crate::output::print_text;
use crate::prelude::*;

pub fn help_command(locale: Locale) -> Result<ExitCode, Message> {
    print_text(&Message::Help.text(locale))?;
    Ok(ExitCode::SUCCESS)
}
