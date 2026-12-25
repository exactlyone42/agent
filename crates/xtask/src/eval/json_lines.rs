use crate::prelude::*;
use serde_json::Value;

pub(crate) fn json_lines(path: &Path) -> Result<Vec<Value>, XtaskError> {
    let content = String::from_utf8_lossy(&fs::read(path)?).into_owned();
    Ok(content
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect())
}

pub(crate) fn token_total<'a>(usages: impl Iterator<Item = &'a Value>) -> Option<u64> {
    usages
        .map(|usage| Some(usage["input_tokens"].as_u64()? + usage["output_tokens"].as_u64()?))
        .sum::<Option<u64>>()
        .filter(|total| *total > 0)
}
