use crate::prelude::*;

const DEFAULT_SECONDS: u64 = 120;
const DEFAULT_TURNS: usize = 8;
const DEFAULT_READ_KIB: usize = 64;
const MAX_SECONDS: u64 = 3600;
const MAX_TURNS: usize = 64;
const MAX_READ_KIB: usize = 1024;
const KIB: usize = 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskLimits {
    pub seconds: u64,
    pub turns: usize,
    pub read_kib: usize,
}

impl Default for TaskLimits {
    fn default() -> Self {
        Self {
            seconds: DEFAULT_SECONDS,
            turns: DEFAULT_TURNS,
            read_kib: DEFAULT_READ_KIB,
        }
    }
}

impl TaskLimits {
    pub(crate) fn in_range(self) -> bool {
        (1..=MAX_SECONDS).contains(&self.seconds)
            && (1..=MAX_TURNS).contains(&self.turns)
            && (1..=MAX_READ_KIB).contains(&self.read_kib)
    }

    pub(crate) fn time(self) -> Duration {
        Duration::from_secs(self.seconds)
    }

    pub(crate) fn page_bytes(self) -> usize {
        self.read_kib * KIB
    }
}
