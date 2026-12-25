use crate::prelude::*;
use crate::runtime::time_budget::TimeBudget;

pub struct RunScope<'a> {
    pub specs: Vec<ToolSpec>,
    pub cancel: &'a CancellationToken,
    pub budget: TimeBudget,
}
