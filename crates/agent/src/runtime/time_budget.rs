use crate::prelude::*;
use tokio::time::Instant;

const LONGEST_RUN: Duration = Duration::from_secs(365 * 24 * 60 * 60);
const LONGEST_WRAP_UP: Duration = Duration::from_secs(30);
const WRAP_UP_SHARE: u32 = 4;

pub struct TimeBudget {
    pub work_until: Instant,
    pub end: Instant,
}

impl TimeBudget {
    pub fn new(limit: Duration) -> Self {
        let limit = limit.min(LONGEST_RUN);
        let end = Instant::now() + limit;
        Self {
            work_until: end - (limit / WRAP_UP_SHARE).min(LONGEST_WRAP_UP),
            end,
        }
    }

    pub fn work_is_over(&self) -> bool {
        time_left(self.work_until).is_zero()
    }
}

pub fn time_left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}
