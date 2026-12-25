pub(crate) fn text_page(text: &str, offset: usize, page_bytes: usize) -> Option<String> {
    let rest = text.get(offset..)?;
    if rest.len() <= page_bytes {
        return Some(rest.to_owned());
    }
    let page = &rest[..rest.floor_char_boundary(page_bytes)];
    Some(format!(
        "{page}\n[cut here: the whole text has {} bytes; call this tool again with offset {} to read the next part]",
        text.len(),
        offset + page.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_fits_is_returned_unchanged() {
        assert_eq!(text_page("abcd", 0, 4).as_deref(), Some("abcd"));
        assert_eq!(text_page("", 0, 4).as_deref(), Some(""));
        assert_eq!(text_page("abcd", 4, 4).as_deref(), Some(""));
    }

    #[test]
    fn a_longer_text_is_cut_at_a_whole_character_and_names_the_next_offset() {
        let page = text_page("ab\u{4f86}\u{6e90}", 0, 4);
        let note = "[cut here: the whole text has 8 bytes; call this tool again with offset 2 to read the next part]";
        assert_eq!(page, Some(format!("ab\n{note}")));
        let rest = text_page("ab\u{4f86}\u{6e90}", 2, 6);
        assert_eq!(rest.as_deref(), Some("\u{4f86}\u{6e90}"));
        let next = text_page("ab\u{4f86}\u{6e90}", 2, 4);
        assert!(next.is_some_and(|page| page.contains("offset 5 to")));
    }

    #[test]
    fn an_offset_past_the_end_or_inside_a_character_has_no_page() {
        assert_eq!(text_page("abcd", 5, 4), None);
        assert_eq!(text_page("\u{4f86}", 1, 4), None);
    }
}
