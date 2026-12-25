use crate::prelude::*;
use crate::runtime::{
    agent_runtime::continue_after, run_scope::RunScope, run_state::RunState, time_budget::time_left,
};
use agent_harness::ModelError;
use tokio::time::{Instant, sleep, timeout_at};

const RETRY_WAITS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];
const OUT_OF_TIME: &str = "the model did not reply in time";
const WRAP_UP: &str = "The time for this task is almost over and the tools are switched off. Do not call a tool. Reply with text only: say what is finished, what is not finished, and what you are not sure about.";

pub struct ModelCalls<'a, M, H> {
    pub agent: &'a MortalAgent,
    pub model: &'a M,
    pub hook: &'a H,
    pub scope: &'a RunScope<'a>,
}

impl<M: Model, H: Hook> ModelCalls<'_, M, H> {
    pub async fn ask(&self, state: &mut RunState) -> Result<(), RunError> {
        let mut attempt = 1;
        while !self.answered(state, attempt).await? {
            attempt += 1;
        }
        Ok(())
    }

    async fn answered(&self, state: &mut RunState, attempt: usize) -> Result<bool, RunError> {
        let wrapping_up = self.scope.budget.work_is_over();
        let error = match self.attempt(state, attempt, wrapping_up).await? {
            Ok(reply) if wrapping_up => {
                state.record_last_reply(reply);
                return Ok(true);
            }
            Ok(reply) => {
                state.record_reply(reply);
                return Ok(true);
            }
            Err(error) => error,
        };
        if wrapping_up || error.failure != ModelFailure::TimedOut {
            self.wait(error, attempt, wrapping_up).await?;
        }
        Ok(false)
    }

    async fn attempt(
        &self,
        state: &RunState,
        attempt: usize,
        wrapping_up: bool,
    ) -> Result<Result<Message, ModelError>, RunError> {
        let mut work = state.work.clone();
        let mut specs = self.scope.specs.as_slice();
        if wrapping_up {
            work.push(Message::User(WRAP_UP.to_owned()));
            specs = &[];
        }
        let started = Instant::now();
        let thinking = self
            .agent
            .think(self.model, &work, specs, self.scope.cancel);
        let reply = timeout_at(self.deadline(wrapping_up), thinking)
            .await
            .unwrap_or_else(|_| Err(ModelError::new(ModelFailure::TimedOut, OUT_OF_TIME)));
        let call = ModelCall {
            turn: state.turn,
            attempt,
            duration: started.elapsed(),
            result: reply
                .as_ref()
                .map(|reply| reply.usage)
                .map_err(|error| error.failure),
        };
        continue_after(self.hook.on_model_call(call).await)?;
        Ok(reply.map(|reply| reply.message))
    }

    async fn wait(
        &self,
        error: ModelError,
        attempt: usize,
        wrapping_up: bool,
    ) -> Result<(), RunError> {
        let passing = matches!(
            error.failure,
            ModelFailure::Unreachable | ModelFailure::Unavailable
        );
        let wait = RETRY_WAITS
            .get(attempt - 1)
            .filter(|_| passing)
            .map(|wait| error.retry_after.unwrap_or(*wait))
            .filter(|wait| *wait < time_left(self.deadline(wrapping_up)));
        let Some(wait) = wait else {
            return Err(error.into());
        };
        sleep(wait).await;
        Ok(())
    }

    fn deadline(&self, wrapping_up: bool) -> Instant {
        if wrapping_up {
            return self.scope.budget.end;
        }
        self.scope.budget.work_until
    }
}
