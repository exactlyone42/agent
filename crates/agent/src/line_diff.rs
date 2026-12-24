use similar::TextDiff;

const NO_FINAL_NEWLINE: &str = "\n\\ No newline at end of file\n";

pub(crate) fn line_diff(original: &str, edited: &str) -> String {
    let original: Vec<&str> = original.split_inclusive('\n').collect();
    let edited: Vec<&str> = edited.split_inclusive('\n').collect();
    let diff = TextDiff::from_slices(&original, &edited);
    let mut text = String::new();
    for hunk in diff.unified_diff().iter_hunks() {
        text.push_str(&format!("{}\n", hunk.header()));
        for change in hunk.iter_changes() {
            let line = change.value();
            text.push_str(&format!("{}{line}{}", change.tag(), missing_newline(line)));
        }
    }
    text
}

fn missing_newline(line: &str) -> &'static str {
    if line.ends_with('\n') {
        return "";
    }
    NO_FINAL_NEWLINE
}
