use crate::prelude::*;
use crate::runtime::run_state::RunState;
use agent_harness::{Capability, Dispatch, DispatchAction, Outcome, OutcomeAction, ToolResult};

pub struct AgentRuntime<M, H = ()> {
    agent: MortalAgent,
    model: M,
    hook: H,
    tools: Vec<Box<dyn Tool>>,
    capabilities: Vec<Box<dyn Capability>>,
    time_limit: Duration,
}

impl<M: Model> AgentRuntime<M> {
    pub fn new(agent: MortalAgent, model: M) -> Self {
        Self {
            agent,
            model,
            hook: (),
            tools: Vec::new(),
            capabilities: Vec::new(),
            time_limit: Duration::MAX,
        }
    }
}

impl<M: Model, H: Hook> AgentRuntime<M, H> {
    pub fn hook<N: Hook>(self, hook: N) -> AgentRuntime<M, N> {
        AgentRuntime {
            agent: self.agent,
            model: self.model,
            hook,
            tools: self.tools,
            capabilities: self.capabilities,
            time_limit: self.time_limit,
        }
    }

    pub fn time_limit(mut self, time_limit: Duration) -> Self {
        self.time_limit = time_limit;
        self
    }

    pub fn tool(mut self, tool: impl Tool + 'static) -> Self {
        self.tools.push(Box::new(tool));
        self
    }

    pub fn capability(mut self, capability: impl Capability + 'static) -> Self {
        self.capabilities.push(Box::new(capability));
        self
    }

    pub async fn run(&mut self, messages: Vec<Message>, cancel: &CancellationToken) -> RunOutput {
        let mut state = RunState::from_history(messages);
        let ended = tokio::select! {
            biased;
            () = cancel.cancelled() => Err(RunError::Cancelled),
            ended = tokio::time::timeout(self.time_limit, self.drive(&mut state, cancel)) => {
                ended.unwrap_or(Err(RunError::TimedOut))
            }
        };
        if cancel.is_cancelled() {
            return state.finish(Err(RunError::Cancelled));
        }
        state.finish(ended)
    }

    async fn drive(
        &mut self,
        state: &mut RunState,
        cancel: &CancellationToken,
    ) -> Result<(), RunError> {
        let specs: Vec<ToolSpec> = self.tools.iter().map(|tool| tool.spec()).collect();
        while let Some(event) = self.next_event(state).await? {
            self.handle(&event, state, &specs, cancel).await?;
        }
        Ok(())
    }

    async fn next_event(&self, state: &mut RunState) -> Result<Option<Event>, RunError> {
        let queued = state.queue.pop_front();
        if queued.is_some() || state.stopped() || !self.add_instructions(state).await? {
            return Ok(queued);
        }
        Ok(Some(Event::InstructionsReceived))
    }

    async fn add_instructions(&self, state: &mut RunState) -> Result<bool, RunError> {
        let instructions = self.hook.instructions().await.map_err(RunError::Stopped)?;
        let added = !instructions.is_empty();
        state.add_instructions(instructions);
        Ok(added)
    }

    async fn keep_messages(&self, state: &mut RunState) -> Result<(), RunError> {
        for message in state.unsaved() {
            continue_after(self.hook.on_message(message).await)?;
        }
        state.mark_saved();
        Ok(())
    }

    async fn handle(
        &mut self,
        event: &Event,
        state: &mut RunState,
        specs: &[ToolSpec],
        cancel: &CancellationToken,
    ) -> Result<(), RunError> {
        if cancel.is_cancelled() {
            return Err(RunError::Cancelled);
        }
        if !state.accepts(event) {
            return Ok(());
        }
        let context = state.context();
        let proposals = self
            .capabilities
            .iter_mut()
            .map(|capability| {
                (
                    capability.id().to_owned(),
                    capability.on_event(event, &context),
                )
            })
            .collect();
        let arbitration = Arbitration::decide_by_capability(proposals);
        state.adopt(&arbitration);
        self.run_calls(&arbitration.calls, state, cancel).await?;
        self.ask_if_ready(state, specs, cancel).await
    }

    async fn run_calls(
        &self,
        calls: &[ToolCall],
        state: &mut RunState,
        cancel: &CancellationToken,
    ) -> Result<(), RunError> {
        let accepted = state.expect_calls(calls);
        let answered = state.take_answered();
        for (call, accepted) in calls.iter().zip(accepted).skip(answered) {
            self.run_call(call, accepted, state, cancel).await?;
            self.keep_messages(state).await?;
        }
        Ok(())
    }

    async fn run_call(
        &self,
        call: &ToolCall,
        accepted: bool,
        state: &mut RunState,
        cancel: &CancellationToken,
    ) -> Result<(), RunError> {
        if !accepted {
            state.refuse_duplicate(call);
            return Ok(());
        }
        let turn = state.turn.saturating_sub(1);
        let tool = match self.authorize(turn, call).await? {
            Ok(tool) => tool,
            Err(why) => {
                state.record_report(&call.id, why, true);
                return Ok(());
            }
        };
        if cancel.is_cancelled() {
            return Err(RunError::Cancelled);
        }
        state.start_call(&call.id);
        let (content, result) = match tool.call(call.args.clone()).await {
            Ok(content) => (content, ToolResult::Succeeded),
            Err(error) => (error.to_string(), ToolResult::Failed),
        };
        state.record_report(&call.id, content.clone(), result == ToolResult::Failed);
        let outcome = Outcome {
            turn,
            call,
            result,
            content: &content,
        };
        continue_after(self.hook.on_outcome(outcome).await)?;
        state.mark_saved();
        Ok(())
    }

    async fn authorize(
        &self,
        turn: usize,
        call: &ToolCall,
    ) -> Result<Result<&dyn Tool, String>, RunError> {
        let Some(tool) = self.tools.iter().find(|tool| tool.spec().name == call.name) else {
            return Ok(Err(format!("there is no tool named {}", call.name)));
        };
        let forbidden = self
            .capabilities
            .iter()
            .find_map(|capability| capability.forbids(call));
        if let Some(why) = forbidden {
            return Ok(Err(why));
        }
        match self.hook.on_dispatch(Dispatch { turn, call }).await {
            DispatchAction::Stop(why) => Err(RunError::Stopped(why)),
            DispatchAction::Skip(why) => Ok(Err(why)),
            DispatchAction::Proceed => Ok(Ok(tool.as_ref())),
        }
    }

    async fn ask_if_ready(
        &self,
        state: &mut RunState,
        specs: &[ToolSpec],
        cancel: &CancellationToken,
    ) -> Result<(), RunError> {
        if !state.ready_to_ask() {
            return Ok(());
        }
        state.start_model_call();
        self.keep_messages(state).await?;
        self.add_instructions(state).await?;
        let reply = self
            .agent
            .think(&self.model, &state.work, specs, cancel)
            .await?;
        state.record_reply(reply);
        self.keep_messages(state).await
    }
}

fn continue_after(action: OutcomeAction) -> Result<(), RunError> {
    match action {
        OutcomeAction::Stop(why) => Err(RunError::Stopped(why)),
        OutcomeAction::Proceed => Ok(()),
    }
}
