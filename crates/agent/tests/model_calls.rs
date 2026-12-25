use agent_harness::{
    AgentId, AgentIdentity, CancellationToken, Dispatch, DispatchAction, Hook, Message, Model,
    ModelCall, ModelError, ModelFailure, ModelReply, MortalAgent, Outcome, OutcomeAction,
    RunOutput, StopReason, Tool, ToolFuture, ToolResult, ToolSpec, Usage,
};
use agent_harness_capabilities::{Loop, ToolCalling};
use agent_platform_agent::agent_runtime::AgentRuntime;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::Instant;

const USAGE: Usage = Usage {
    input_tokens: Some(3),
    output_tokens: None,
};
const WORK_SECONDS: u64 = 75;
const LIMIT_SECONDS: u64 = 100;
const TOOLS_OFF: &str = "the tool was not run because the time for this task is almost over";
const RESULT_UNKNOWN: &str = "the tool was started, but the run stopped before its result arrived";

enum Step {
    Reply(Message),
    Late(u64, Message),
    Fail(ModelFailure, Option<u64>),
    Hang,
}

#[derive(Clone)]
struct Request {
    at: Duration,
    messages: Vec<Message>,
    tools: usize,
}

struct Script {
    steps: Mutex<VecDeque<Step>>,
    seen: Arc<Mutex<Vec<Request>>>,
    started: Instant,
}

impl Model for Script {
    async fn complete(
        &self,
        messages: &[Message],
        specs: &[ToolSpec],
    ) -> Result<ModelReply, ModelError> {
        self.seen.lock().unwrap().push(Request {
            at: self.started.elapsed(),
            messages: messages.to_vec(),
            tools: specs.len(),
        });
        let step = self.steps.lock().unwrap().pop_front();
        match step.expect("one more step") {
            Step::Reply(message) => Ok(ModelReply {
                message,
                usage: USAGE,
            }),
            Step::Late(seconds, message) => {
                tokio::time::sleep(Duration::from_secs(seconds)).await;
                Ok(ModelReply {
                    message,
                    usage: USAGE,
                })
            }
            Step::Fail(failure, seconds) => Err(ModelError {
                retry_after: seconds.map(Duration::from_secs),
                ..ModelError::new(failure, "failed")
            }),
            Step::Hang => std::future::pending().await,
        }
    }
}

struct Wait(u64);

impl Tool for Wait {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "wait".into(),
            description: "wait".into(),
            parameters: json!({}),
        }
    }

    fn call(&self, _: Value) -> ToolFuture<'_> {
        Box::pin(async move {
            tokio::time::sleep(Duration::from_secs(self.0)).await;
            Ok("waited".to_owned().into())
        })
    }
}

struct Records {
    calls: Arc<Mutex<Vec<ModelCall>>>,
    outcomes: Arc<Mutex<Vec<(ToolResult, String)>>>,
    dispatch_seconds: u64,
    full: bool,
}

impl Hook for Records {
    async fn on_dispatch(&self, _: Dispatch<'_>) -> DispatchAction {
        tokio::time::sleep(Duration::from_secs(self.dispatch_seconds)).await;
        DispatchAction::Proceed
    }

    async fn on_outcome(&self, outcome: Outcome<'_>) -> OutcomeAction {
        let mut outcomes = self.outcomes.lock().unwrap();
        outcomes.push((outcome.result, outcome.content.to_owned()));
        OutcomeAction::Proceed
    }

    async fn on_model_call(&self, call: ModelCall) -> OutcomeAction {
        self.calls.lock().unwrap().push(call);
        if self.full {
            return OutcomeAction::Stop("full".into());
        }
        OutcomeAction::Proceed
    }
}

struct Case {
    limit: u64,
    turns: usize,
    dispatch_seconds: u64,
    tool_seconds: u64,
    full: bool,
    cancel: CancellationToken,
}

impl Default for Case {
    fn default() -> Self {
        Self {
            limit: LIMIT_SECONDS,
            turns: 8,
            dispatch_seconds: 0,
            tool_seconds: 0,
            full: false,
            cancel: CancellationToken::new(),
        }
    }
}

struct Ended {
    out: RunOutput,
    seen: Vec<Request>,
    calls: Vec<ModelCall>,
    outcomes: Vec<(ToolResult, String)>,
    after: Duration,
}

impl Ended {
    fn asked_at(&self) -> Vec<u64> {
        self.seen.iter().map(|asked| asked.at.as_secs()).collect()
    }

    fn results(&self) -> Vec<(usize, usize, Result<Usage, ModelFailure>)> {
        let calls = self.calls.iter();
        calls
            .map(|call| (call.turn, call.attempt, call.result))
            .collect()
    }

    fn tool_failures(&self) -> Vec<&str> {
        let messages = self.out.messages.iter();
        messages
            .filter_map(|message| match message {
                Message::Tool {
                    content,
                    is_error: true,
                    ..
                } => Some(content.as_str()),
                _ => None,
            })
            .collect()
    }
}

impl Case {
    async fn run(self, steps: Vec<Step>) -> Ended {
        let started = Instant::now();
        let seen = Arc::default();
        let calls = Arc::default();
        let outcomes = Arc::default();
        let agent = MortalAgent::new(AgentId("a1".into()), AgentIdentity { name: "w".into() });
        let model = Script {
            steps: Mutex::new(steps.into()),
            seen: Arc::clone(&seen),
            started,
        };
        let hook = Records {
            calls: Arc::clone(&calls),
            outcomes: Arc::clone(&outcomes),
            dispatch_seconds: self.dispatch_seconds,
            full: self.full,
        };
        let out = AgentRuntime::new(agent, model)
            .hook(hook)
            .tool(Wait(self.tool_seconds))
            .capability(Loop::new().max_turns(self.turns))
            .capability(ToolCalling::new())
            .time_limit(Duration::from_secs(self.limit))
            .run(vec![Message::User("work".into())], &self.cancel)
            .await;
        let seen = seen.lock().unwrap().clone();
        let calls = calls.lock().unwrap().clone();
        let outcomes = outcomes.lock().unwrap().clone();
        Ended {
            out,
            seen,
            calls,
            outcomes,
            after: started.elapsed(),
        }
    }
}

fn done() -> Step {
    Step::Reply(Message::text("done"))
}

fn call(id: &str) -> Message {
    Message::call(id, "wait", json!({}))
}

#[tokio::test(start_paused = true)]
async fn a_passing_failure_is_tried_again_after_a_growing_wait() {
    let ended = Case::default()
        .run(vec![
            Step::Fail(ModelFailure::Unreachable, None),
            Step::Fail(ModelFailure::Unavailable, None),
            Step::Fail(ModelFailure::Unreachable, None),
            done(),
        ])
        .await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0, 1, 3, 7]);
    assert!(
        ended
            .seen
            .iter()
            .all(|asked| asked.messages == [Message::User("work".into())])
    );
    let failed = [
        ModelFailure::Unreachable,
        ModelFailure::Unavailable,
        ModelFailure::Unreachable,
    ];
    let mut expected: Vec<_> = (1..).zip(failed).map(|(n, f)| (0, n, Err(f))).collect();
    expected.push((0, 4, Ok(USAGE)));
    assert_eq!(ended.results(), expected);
}

#[tokio::test(start_paused = true)]
async fn the_number_of_attempts_is_limited() {
    let failures = (0..4).map(|_| Step::Fail(ModelFailure::Unavailable, None));
    let ended = Case::default().run(failures.collect()).await;
    assert_eq!(ended.out.stop_reason(), StopReason::ModelFailed);
    assert_eq!(ended.asked_at(), [0, 1, 3, 7]);
    assert_eq!(ended.after, Duration::from_secs(7));
}

#[tokio::test(start_paused = true)]
async fn the_wait_named_by_the_service_is_used() {
    let ended = Case::default()
        .run(vec![
            Step::Fail(ModelFailure::Unavailable, Some(20)),
            Step::Fail(ModelFailure::Unavailable, Some(0)),
            done(),
        ])
        .await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0, 20, 20]);
}

#[tokio::test(start_paused = true)]
async fn a_wait_that_does_not_fit_in_the_time_left_ends_the_run_at_once() {
    let limited = Case::default()
        .run(vec![Step::Fail(
            ModelFailure::Unavailable,
            Some(WORK_SECONDS),
        )])
        .await;
    assert_eq!(limited.out.stop_reason(), StopReason::ModelFailed);
    assert_eq!(limited.after, Duration::ZERO);
    let last_moment = Some(WORK_SECONDS - 1);
    let fits = Case::default()
        .run(vec![
            Step::Fail(ModelFailure::Unavailable, last_moment),
            done(),
        ])
        .await;
    assert_eq!(fits.asked_at(), [0, WORK_SECONDS - 1]);
}

#[tokio::test(start_paused = true)]
async fn other_failures_are_not_tried_again() {
    for failure in [
        ModelFailure::OutOfQuota,
        ModelFailure::KeyRejected,
        ModelFailure::Refused,
        ModelFailure::BadReply,
    ] {
        let ended = Case::default()
            .run(vec![Step::Fail(failure, Some(0))])
            .await;
        assert_eq!(ended.out.stop_reason(), StopReason::ModelFailed);
        assert_eq!(ended.results(), [(0, 1, Err(failure))]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_new_turn_starts_with_a_first_attempt() {
    let ended = Case::default()
        .run(vec![
            Step::Fail(ModelFailure::Unreachable, None),
            Step::Reply(call("a")),
            done(),
        ])
        .await;
    let expected = [
        (0, 1, Err(ModelFailure::Unreachable)),
        (0, 2, Ok(USAGE)),
        (1, 1, Ok(USAGE)),
    ];
    assert_eq!(ended.results(), expected);
}

#[tokio::test(start_paused = true)]
async fn a_model_that_is_too_slow_is_asked_for_a_summary_without_tools() {
    let ended = Case::default()
        .run(vec![Step::Hang, Step::Reply(call("late"))])
        .await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0, WORK_SECONDS]);
    assert_eq!(ended.seen[0].tools, 1);
    assert_eq!(ended.seen[1].tools, 0);
    let asked = &ended.seen[1].messages;
    assert_eq!(asked[0], Message::User("work".into()));
    assert!(matches!(&asked[1..], [Message::User(text)] if text.contains("switched off")));
    let kept = [Message::User("work".into()), Message::text("")];
    assert_eq!(ended.out.messages, kept);
    assert_eq!(
        ended.calls[0],
        ModelCall {
            turn: 0,
            attempt: 1,
            duration: Duration::from_secs(WORK_SECONDS),
            result: Err(ModelFailure::TimedOut),
        }
    );
}

#[tokio::test(start_paused = true)]
async fn a_summary_that_never_comes_ends_the_run_as_a_timeout() {
    let ended = Case::default().run(vec![Step::Hang, Step::Hang]).await;
    assert_eq!(ended.out.stop_reason(), StopReason::TimedOut);
    assert_eq!(ended.after, Duration::from_secs(LIMIT_SECONDS));
    let timed_out = Err(ModelFailure::TimedOut);
    assert_eq!(ended.results(), [(0, 1, timed_out), (0, 2, timed_out)]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_summary_is_tried_again_while_time_is_left() {
    let ended = Case::default()
        .run(vec![
            Step::Hang,
            Step::Fail(ModelFailure::Unavailable, Some(24)),
            done(),
        ])
        .await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0, WORK_SECONDS, WORK_SECONDS + 24]);
}

#[tokio::test(start_paused = true)]
async fn a_long_task_keeps_thirty_seconds_for_the_summary() {
    let case = Case {
        limit: 400,
        ..Case::default()
    };
    let ended = case.run(vec![Step::Hang, done()]).await;
    assert_eq!(ended.asked_at(), [0, 370]);
}

#[tokio::test(start_paused = true)]
async fn a_tool_that_is_too_slow_is_stopped_and_later_calls_are_refused() {
    let calls = ["slow", "late"].map(|id| agent_harness::ToolCall {
        id: id.into(),
        name: "wait".into(),
        args: json!({}),
    });
    let case = Case {
        tool_seconds: LIMIT_SECONDS,
        ..Case::default()
    };
    let asked = Message::Assistant {
        text: String::new(),
        calls: calls.into(),
    };
    let ended = case.run(vec![Step::Reply(asked), done()]).await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0, WORK_SECONDS]);
    assert_eq!(ended.tool_failures(), [RESULT_UNKNOWN, TOOLS_OFF]);
}

#[tokio::test(start_paused = true)]
async fn a_tool_that_uses_up_the_last_turn_and_the_time_still_gets_a_summary() {
    let case = Case {
        turns: 1,
        tool_seconds: LIMIT_SECONDS,
        ..Case::default()
    };
    let ended = case.run(vec![Step::Reply(call("slow")), done()]).await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0, WORK_SECONDS]);
    assert_eq!(ended.seen[1].tools, 0);
}

#[tokio::test(start_paused = true)]
async fn an_answer_at_the_last_moment_needs_no_summary() {
    let answer = Step::Late(WORK_SECONDS, Message::text("done"));
    let ended = Case::default().run(vec![answer]).await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.asked_at(), [0]);
}

#[tokio::test(start_paused = true)]
async fn a_tool_allowed_only_after_the_time_is_over_is_not_started() {
    let case = Case {
        dispatch_seconds: WORK_SECONDS,
        ..Case::default()
    };
    let ended = case.run(vec![Step::Reply(call("a")), done()]).await;
    assert_eq!(ended.out.stop_reason(), StopReason::Completed);
    assert_eq!(ended.tool_failures(), [TOOLS_OFF]);
    let refused = (ToolResult::Failed, TOOLS_OFF.to_owned());
    assert_eq!(ended.outcomes, [refused]);
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_call_is_recorded_too() {
    let cancel = CancellationToken::new();
    let case = Case {
        cancel: cancel.clone(),
        ..Case::default()
    };
    let (ended, ()) = tokio::join!(case.run(vec![Step::Hang]), async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        cancel.cancel();
    });
    assert_eq!(ended.out.stop_reason(), StopReason::Cancelled);
    assert_eq!(ended.results(), [(0, 1, Err(ModelFailure::Cancelled))]);
    assert_eq!(ended.calls[0].duration, Duration::from_secs(5));
}

#[tokio::test(start_paused = true)]
async fn a_call_that_cannot_be_recorded_stops_the_run() {
    let case = Case {
        full: true,
        ..Case::default()
    };
    let ended = case.run(vec![Step::Reply(call("a"))]).await;
    assert_eq!(ended.out.stop_reason(), StopReason::StoppedByRule);
    assert_eq!(ended.out.messages, [Message::User("work".into())]);
}
