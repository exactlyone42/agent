use crate::prelude::*;
use agent_harness::Outcome;

pub trait ApprovalStore: Send + Sync {
    type Prepared: Send;

    fn prepare(&self, turn: usize, call: &ToolCall) -> Result<Self::Prepared, Fault>;

    fn claim(&self, prepared: &Self::Prepared) -> Result<Claim, Fault>;

    fn receipt(&self, event: &Outcome<'_>) -> Result<(), Fault>;

    fn reject(&self, call: &ToolCall) -> Result<(), Fault>;
}
