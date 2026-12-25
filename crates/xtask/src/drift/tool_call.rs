use std::path::Path;
use std::time::Duration;

pub struct ToolCall<'a> {
    pub program: &'a str,
    pub arguments: Vec<String>,
    pub environment: &'a [(&'a str, &'a str)],
    pub input: &'a str,
    pub directory: &'a Path,
    pub output: &'a Path,
    pub errors: &'a Path,
    pub interrupt_after: Option<Duration>,
    pub timeout: Duration,
}
