use crate::prelude::*;

pub(crate) fn section_between<'a>(
    text: &'a str,
    start: &'static str,
    end: &str,
) -> Result<&'a str, XtaskError> {
    let (_, rest) = text
        .split_once(start)
        .ok_or(XtaskError::PlanSource(start))?;
    Ok(rest.split_once(end).map_or(rest, |(section, _)| section))
}
