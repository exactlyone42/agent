use crate::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    Finished,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Copy)]
pub struct AgentReply {
    pub ending: Ending,
    pub refused: bool,
    pub tokens: Option<u64>,
}

pub struct Trial {
    pub folder: PathBuf,
    pub logs: PathBuf,
    pub may_edit: bool,
    pub interrupt_after: Option<Duration>,
    pub time_limit: Duration,
}

pub struct Pace {
    pub interrupt_after: Duration,
    pub settle: Duration,
    pub time_limit: Duration,
}

pub const REAL_PACE: Pace = Pace {
    interrupt_after: Duration::from_secs(3),
    settle: Duration::from_secs(10),
    time_limit: Duration::from_secs(300),
};
