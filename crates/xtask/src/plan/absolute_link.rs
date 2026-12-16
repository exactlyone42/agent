use crate::prelude::*;

const SCHEME_MARK: &str = "://";
const ANCHOR_MARK: char = '#';

pub(crate) fn absolute_link(root: &Path, target: &str) -> String {
    if target.contains(SCHEME_MARK) || target.starts_with(ANCHOR_MARK) {
        return target.to_string();
    }
    let (path, anchor) = target
        .find(ANCHOR_MARK)
        .map_or((target, ""), |index| target.split_at(index));
    format!("{}{anchor}", root.join(path).display())
}
