use crate::approval_defaults::{DEFAULT_CLAIM_WAIT, DEFAULT_MAX_CALLS, DEFAULT_RECEIPT_WAIT};
use crate::prelude::*;

#[derive(Clone, Debug)]
pub struct Policy {
    pub max_calls: usize,
    pub claim_wait: Duration,
    pub receipt_wait: Duration,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_calls: DEFAULT_MAX_CALLS,
            claim_wait: DEFAULT_CLAIM_WAIT,
            receipt_wait: DEFAULT_RECEIPT_WAIT,
        }
    }
}
