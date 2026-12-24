#[derive(Debug, thiserror::Error)]
pub enum XtaskError {
    #[error("file operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the secret scan refused a link that leaves the project: {0}")]
    OutsideLink(String),
    #[error("the secret scan found no files, so it cannot be judged as passed")]
    EmptySnapshot,
    #[error("could not list the files tracked by Git, so the structure cannot be judged as passed")]
    TrackedFilesUnavailable,
    #[error(
        "the full check is already running; continue the running process instead of starting another"
    )]
    AlreadyRunning,
    #[error("a report field is missing or has the wrong type: {0}")]
    Report(&'static str),
    #[error("could not read the Git history, so the age of files cannot be judged")]
    GitHistoryUnavailable,
    #[error("the plan sources are missing an expected part: {0}")]
    PlanSource(&'static str),
    #[error("the review tool failed: {0}")]
    ReviewTool(String),
    #[error(
        "usage: cargo xtask eval own <program> <endpoint> <model> | codex <program> <model> | prepare <case> <folder> | check <case> <folder>"
    )]
    EvalUsage,
    #[error("another drift review is already running; remove {0} only if no run is active")]
    DriftAlreadyRunning(String),
}
