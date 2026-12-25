use agent_harness::{
    AgentId, AgentIdentity, CancellationToken, Capability, CapabilityContext, Dispatch,
    DispatchAction, Event, Hook, Intent, Message, Model, ModelError, ModelFailure, ModelReply,
    MortalAgent, Outcome, OutcomeAction, RunError, RunOutput, StopReason, Tool, ToolCall,
    ToolError, ToolFuture, ToolSpec,
};
use agent_harness_capabilities::{Loop, ToolCalling};
use agent_platform_agent::agent_runtime::AgentRuntime;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

#[derive(Clone)]
struct Script {
    replies: Arc<Mutex<VecDeque<Result<Message, ModelError>>>>,
    asked: Arc<AtomicUsize>,
}

impl Script {
    fn new(replies: Vec<Result<Message, ModelError>>) -> Self {
        Self {
            replies: Arc::new(Mutex::new(replies.into())),
            asked: Arc::default(),
        }
    }
}

impl Model for Script {
    async fn complete(&self, _: &[Message], _: &[ToolSpec]) -> Result<ModelReply, ModelError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(ModelError::new(ModelFailure::BadReply, "腳本用完")))
            .map(Into::into)
    }
}

struct Counter {
    runs: Arc<AtomicUsize>,
    cancel_on_call: Option<CancellationToken>,
}

impl Tool for Counter {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "count".into(),
            description: "計數".into(),
            parameters: json!({}),
        }
    }

    fn call(&self, args: Value) -> ToolFuture<'_> {
        Box::pin(async move {
            if args["fail"] == true {
                return Err(ToolError::refused("故意失敗"));
            }
            self.runs.fetch_add(1, Ordering::SeqCst);
            if let Some(cancel) = &self.cancel_on_call {
                cancel.cancel();
            }
            Ok("已計數".to_owned().into())
        })
    }
}

struct Stuck;

impl Tool for Stuck {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "stuck".into(),
            description: "never returns".into(),
            parameters: json!({}),
        }
    }

    fn call(&self, _: Value) -> ToolFuture<'_> {
        Box::pin(std::future::pending())
    }
}

struct Verdict(fn() -> DispatchAction);

impl Hook for Verdict {
    async fn on_dispatch(&self, _: Dispatch<'_>) -> DispatchAction {
        (self.0)()
    }
}

struct Probe {
    name: &'static str,
    fired: bool,
    propose: fn(&Event, &CapabilityContext) -> Vec<Intent>,
    once: bool,
}

impl Capability for Probe {
    fn id(&self) -> &str {
        self.name
    }

    fn on_event(&mut self, event: &Event, context: &CapabilityContext) -> Vec<Intent> {
        if self.once && self.fired {
            return Vec::new();
        }
        let intents = (self.propose)(event, context);
        self.fired |= !intents.is_empty();
        intents
    }
}

fn named(name: &'static str, propose: fn(&Event, &CapabilityContext) -> Vec<Intent>) -> Probe {
    Probe {
        name,
        fired: false,
        propose,
        once: true,
    }
}

fn probe(propose: fn(&Event, &CapabilityContext) -> Vec<Intent>) -> Probe {
    Probe {
        name: "probe",
        fired: false,
        propose,
        once: true,
    }
}

fn verify_call() -> ToolCall {
    ToolCall {
        id: "v1".into(),
        name: "count".into(),
        args: json!({}),
    }
}

fn after_plain_reply_verify(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ModelReplied(Message::Assistant { calls, .. }) if calls.is_empty() => {
            vec![Intent::CallTool(verify_call())]
        }
        _ => Vec::new(),
    }
}

fn after_report_verify(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ToolReported { .. } => vec![Intent::CallTool(verify_call())],
        _ => Vec::new(),
    }
}

fn stop_after_reply(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ModelReplied(_) => vec![Intent::Stop],
        _ => Vec::new(),
    }
}

fn ask_after_report(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ToolReported { .. } => vec![Intent::AskModel],
        _ => Vec::new(),
    }
}

fn always_ask(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ModelReplied(_) => vec![Intent::AskModel],
        _ => Vec::new(),
    }
}

fn agent() -> MortalAgent {
    MortalAgent::new(
        AgentId("a1".into()),
        AgentIdentity {
            name: "worker".into(),
        },
    )
}

fn counter() -> (Arc<AtomicUsize>, Counter) {
    let runs = Arc::new(AtomicUsize::new(0));
    let tool = Counter {
        runs: runs.clone(),
        cancel_on_call: None,
    };
    (runs, tool)
}

fn proceed() -> Verdict {
    Verdict(|| DispatchAction::Proceed)
}

fn runtime(model: Script, tool: Counter, max_turns: usize) -> AgentRuntime<Script, Verdict> {
    AgentRuntime::new(agent(), model)
        .hook(proceed())
        .tool(tool)
        .capability(Loop::new().max_turns(max_turns))
        .capability(ToolCalling::new())
}

fn task() -> Vec<Message> {
    vec![Message::User("x".into())]
}

async fn run(mut runtime: AgentRuntime<Script, Verdict>) -> RunOutput {
    runtime.run(task(), &CancellationToken::new()).await
}

async fn run_to_end(runtime: AgentRuntime<Script, Verdict>) -> RunOutput {
    let out = run(runtime).await;
    assert_eq!(out.stop_reason(), StopReason::Completed);
    out
}

fn tool_message(id: &str, content: &str, is_error: bool) -> Message {
    Message::Tool {
        call_id: id.into(),
        content: content.into(),
        is_error,
    }
}

fn call_reply(id: &str) -> Result<Message, ModelError> {
    Ok(Message::call(id, "count", json!({})))
}

#[tokio::test]
async fn plain_answer_ends_in_one_model_call() {
    let (_, tool) = counter();
    let model = Script::new(vec![Ok(Message::text("好"))]);
    let out = run(runtime(model.clone(), tool, 8)).await;
    assert_eq!(out.result.unwrap(), "好");
    assert_eq!(model.asked.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn tool_runs_and_result_goes_back_to_model() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("1"), Ok(Message::text("完"))]);
    let out = run_to_end(runtime(model, tool, 8)).await;
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(out.messages[2], tool_message("1", "已計數", false));
}

#[tokio::test]
async fn skip_hides_tool_and_tells_model() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("1"), Ok(Message::text("完"))]);
    let hook = Verdict(|| DispatchAction::Skip("不准".into()));
    let rt = AgentRuntime::new(agent(), model)
        .hook(hook)
        .tool(tool)
        .capability(Loop::new())
        .capability(ToolCalling::new());
    let out = run_to_end(rt).await;
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert_eq!(out.messages[2], tool_message("1", "不准", true));
}

#[tokio::test]
async fn stop_ends_run_without_running_tool() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("1")]);
    let hook = Verdict(|| DispatchAction::Stop("攔下".into()));
    let rt = AgentRuntime::new(agent(), model)
        .hook(hook)
        .tool(tool)
        .capability(Loop::new())
        .capability(ToolCalling::new());
    let result = run(rt).await.result;
    assert!(matches!(result, Err(RunError::Stopped(why)) if why == "攔下"));
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn unauthorized_tool_is_refused_reported_and_hook_is_not_asked() {
    let (runs, tool) = counter();
    let model = Script::new(vec![
        Ok(Message::call("1", "delete_everything", json!({}))),
        Ok(Message::text("完")),
    ]);
    let hook = Verdict(|| panic!("不該詢問"));
    let rt = AgentRuntime::new(agent(), model)
        .hook(hook)
        .tool(tool)
        .capability(Loop::new())
        .capability(ToolCalling::new());
    let out = run_to_end(rt).await;
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert!(matches!(
        &out.messages[2],
        Message::Tool { is_error: true, .. }
    ));
}

#[tokio::test]
async fn tool_failure_is_reported_to_model() {
    let (_, tool) = counter();
    let model = Script::new(vec![
        Ok(Message::call("1", "count", json!({"fail": true}))),
        Ok(Message::text("完")),
    ]);
    let out = run_to_end(runtime(model, tool, 8)).await;
    assert_eq!(out.messages[2], tool_message("1", "故意失敗", true));
}

#[tokio::test]
async fn cancelled_run_never_asks_model_or_runs_tools() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("1")]);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let mut rt = runtime(model.clone(), tool, 8);
    let result = rt.run(task(), &cancel).await.result;
    assert!(matches!(result, Err(RunError::Cancelled)));
    assert_eq!(model.asked.load(Ordering::SeqCst), 0);
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn cancel_during_a_tool_blocks_the_remaining_calls() {
    let cancel = CancellationToken::new();
    let runs = Arc::new(AtomicUsize::new(0));
    let tool = Counter {
        runs: runs.clone(),
        cancel_on_call: Some(cancel.clone()),
    };
    let two = Message::Assistant {
        text: String::new(),
        calls: vec![
            verify_call(),
            ToolCall {
                id: "v2".into(),
                ..verify_call()
            },
        ],
    };
    let model = Script::new(vec![Ok(two), Ok(Message::text("不該被問"))]);
    let mut rt = runtime(model.clone(), tool, 8);
    let result = rt.run(task(), &cancel).await.result;
    assert!(matches!(result, Err(RunError::Cancelled)));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(model.asked.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn endless_tool_calls_hit_the_limit_and_never_count_as_success() {
    let (_, tool) = counter();
    let replies = (0..5).map(|i| call_reply(&i.to_string())).collect();
    let model = Script::new(replies);
    let result = run(runtime(model.clone(), tool, 3)).await.result;
    assert!(matches!(result, Err(RunError::TurnLimit)));
    assert_eq!(model.asked.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn model_error_is_returned() {
    let (_, tool) = counter();
    let model = Script::new(vec![Err(ModelError::new(ModelFailure::Refused, "拒絕"))]);
    let result = run(runtime(model, tool, 8)).await.result;
    assert!(matches!(result, Err(RunError::Model(e)) if e.message == "拒絕"));
}

fn verifier_runtime(
    model: Script,
    tool: Counter,
    order: [usize; 3],
) -> AgentRuntime<Script, Verdict> {
    let mut rt = AgentRuntime::new(agent(), model).hook(proceed()).tool(tool);
    for slot in order {
        rt = match slot {
            0 => rt.capability(Loop::new()),
            1 => rt.capability(ToolCalling::new()),
            _ => rt.capability(probe(after_plain_reply_verify)),
        };
    }
    rt
}

async fn verifier_summary(order: [usize; 3]) -> (String, usize, usize) {
    let (runs, tool) = counter();
    let model = Script::new(vec![Ok(Message::text("答案")), Ok(Message::text("確認"))]);
    let out = run_to_end(verifier_runtime(model.clone(), tool, order)).await;
    (
        format!("{:?}", out.messages),
        model.asked.load(Ordering::SeqCst),
        runs.load(Ordering::SeqCst),
    )
}

#[tokio::test]
async fn the_loop_and_a_verifier_proposing_together_are_both_served() {
    let (messages, asked, runs) = verifier_summary([0, 1, 2]).await;
    assert_eq!(asked, 2);
    assert_eq!(runs, 1);
    assert!(messages.ends_with("Assistant { text: \"確認\", calls: [] }]"));
}

#[tokio::test]
async fn registration_order_does_not_change_the_result() {
    let first = verifier_summary([0, 1, 2]).await;
    let orders = [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for order in orders {
        assert_eq!(verifier_summary(order).await, first, "order {order:?}");
    }
}

#[tokio::test]
async fn a_loop_stop_does_not_end_the_run_while_other_work_is_pending() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("c1"), Ok(Message::text("不該被問"))]);
    let rt = AgentRuntime::new(agent(), model.clone())
        .hook(proceed())
        .tool(tool)
        .capability(Loop::new().max_turns(1))
        .capability(ToolCalling::new())
        .capability(probe(after_report_verify));
    let result = run(rt).await.result;
    assert!(matches!(result, Err(RunError::TurnLimit)));
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert_eq!(model.asked.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_duplicate_call_id_runs_once_and_never_continues_early_or_waits_forever() {
    let (runs, tool) = counter();
    let dup = Message::Assistant {
        text: String::new(),
        calls: vec![verify_call(), verify_call()],
    };
    let model = Script::new(vec![Ok(dup), Ok(Message::text("完"))]);
    let out = run(runtime(model.clone(), tool, 8)).await;
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(model.asked.load(Ordering::SeqCst), 2);
    assert_eq!(out.messages[2], tool_message("v1", "已計數", false));
    assert!(matches!(
        &out.messages[3],
        Message::Tool { is_error: true, .. }
    ));
    assert_eq!(out.result.unwrap(), "完");
}

#[tokio::test]
async fn a_model_call_proposed_too_early_waits_until_every_tool_has_reported() {
    let (runs, tool) = counter();
    let two = Message::Assistant {
        text: String::new(),
        calls: vec![
            verify_call(),
            ToolCall {
                id: "v2".into(),
                ..verify_call()
            },
        ],
    };
    let model = Script::new(vec![Ok(two), Ok(Message::text("完"))]);
    let rt = AgentRuntime::new(agent(), model.clone())
        .hook(proceed())
        .tool(tool)
        .capability(Loop::new())
        .capability(ToolCalling::new())
        .capability(probe(always_ask));
    let out = run_to_end(rt).await;
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert_eq!(model.asked.load(Ordering::SeqCst), 2);
    assert_eq!(out.messages.len(), 5);
}

#[tokio::test]
async fn without_tool_calling_the_loop_does_not_wait_for_tools_that_never_run() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("1")]);
    let rt = AgentRuntime::new(agent(), model.clone())
        .hook(proceed())
        .tool(tool)
        .capability(Loop::new());
    let result = run(rt).await.result;
    assert!(matches!(result, Err(RunError::Stalled)));
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert_eq!(model.asked.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn with_no_capabilities_nothing_runs_and_the_run_stalls() {
    let (_, tool) = counter();
    let model = Script::new(vec![Ok(Message::text("好"))]);
    let rt = AgentRuntime::new(agent(), model.clone())
        .hook(proceed())
        .tool(tool);
    let result = run(rt).await.result;
    assert!(matches!(result, Err(RunError::Stalled)));
    assert_eq!(model.asked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_stop_stays_in_force_when_another_capability_later_asks_for_the_model() {
    let (runs, tool) = counter();
    let model = Script::new(vec![call_reply("c1"), Ok(Message::text("not to be asked"))]);
    let rt = AgentRuntime::new(agent(), model.clone())
        .hook(proceed())
        .tool(tool)
        .capability(Loop::new())
        .capability(ToolCalling::new())
        .capability(Probe {
            name: "stopper",
            fired: false,
            propose: stop_after_reply,
            once: true,
        })
        .capability(probe(ask_after_report));
    let result = run(rt).await.result;
    assert!(matches!(result, Err(RunError::TurnLimit)));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(model.asked.load(Ordering::SeqCst), 1);
}

fn ask_on_task(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::TaskReceived(_) => vec![Intent::AskModel],
        _ => Vec::new(),
    }
}

fn answer_jia_after_reply(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ModelReplied(_) => vec![Intent::Answer("甲".into())],
        _ => Vec::new(),
    }
}

fn answer_yi_after_reply(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ModelReplied(_) => vec![Intent::Answer("乙".into())],
        _ => Vec::new(),
    }
}

fn answer_one_and_call(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::TaskReceived(_) => {
            vec![Intent::Answer("一".into()), Intent::CallTool(verify_call())]
        }
        _ => Vec::new(),
    }
}

fn answer_two_after_report(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::ToolReported { .. } => vec![Intent::Answer("二".into())],
        _ => Vec::new(),
    }
}

async fn tie_answer(first_is_a: bool) -> String {
    let (_, tool) = counter();
    let model = Script::new(vec![Ok(Message::text("原文"))]);
    let a = named("a", answer_jia_after_reply);
    let b = named("b", answer_yi_after_reply);
    let rt = AgentRuntime::new(agent(), model)
        .hook(proceed())
        .tool(tool)
        .capability(named("asker", ask_on_task));
    let rt = if first_is_a {
        rt.capability(a).capability(b)
    } else {
        rt.capability(b).capability(a)
    };
    run(rt).await.result.unwrap()
}

#[tokio::test]
async fn same_event_exclusive_ties_do_not_depend_on_registration_order() {
    assert_eq!(tie_answer(true).await, "甲");
    assert_eq!(tie_answer(false).await, "甲");
}

#[tokio::test]
async fn the_first_received_answer_is_kept_when_a_later_event_answers_again() {
    let (_, tool) = counter();
    let model = Script::new(Vec::new());
    let rt = AgentRuntime::new(agent(), model)
        .hook(proceed())
        .tool(tool)
        .capability(named("first", answer_one_and_call))
        .capability(named("second", answer_two_after_report));
    assert_eq!(run(rt).await.result.unwrap(), "一");
}

const NOT_RUN: &str = "the tool was not run because the run stopped";
const RESULT_UNKNOWN: &str = "the tool was started, but the run stopped before its result arrived";
const TOOLS_OFF: &str = "the tool was not run because the time for this task is almost over";

fn calls_reply(calls: &[(&str, &str, Value)]) -> Result<Message, ModelError> {
    Ok(Message::Assistant {
        text: String::new(),
        calls: calls
            .iter()
            .map(|(id, name, args)| ToolCall {
                id: (*id).into(),
                name: (*name).into(),
                args: args.clone(),
            })
            .collect(),
    })
}

fn called_ids(out: &RunOutput) -> Vec<String> {
    out.messages
        .iter()
        .flat_map(|message| match message {
            Message::Assistant { calls, .. } => calls.clone(),
            _ => Vec::new(),
        })
        .map(|call| call.id)
        .collect()
}

fn answered_ids(out: &RunOutput) -> Vec<String> {
    out.messages
        .iter()
        .filter_map(|message| match message {
            Message::Tool { call_id, .. } => Some(call_id.clone()),
            _ => None,
        })
        .collect()
}

fn assert_paired(out: &RunOutput, expected: &[&str], reason: StopReason) {
    assert_eq!(called_ids(out), expected);
    assert_eq!(answered_ids(out), expected);
    assert_eq!(out.stop_reason(), reason);
}

#[tokio::test]
async fn a_completed_run_has_a_result_for_every_call_and_a_reason() {
    let (_, tool) = counter();
    let model = Script::new(vec![
        call_reply("1"),
        call_reply("1"),
        Ok(Message::text("完")),
    ]);
    let out = run(runtime(model, tool, 8)).await;
    assert_paired(&out, &["1", "1"], StopReason::Completed);
}

#[tokio::test]
async fn each_result_carries_the_id_of_its_own_call() {
    let (_, tool) = counter();
    let model = Script::new(vec![
        calls_reply(&[
            ("a", "count", json!({"fail": true})),
            ("b", "count", json!({})),
            ("c", "missing", json!({})),
        ]),
        Ok(Message::text("完")),
    ]);
    let out = run(runtime(model, tool, 8)).await;
    assert_paired(&out, &["a", "b", "c"], StopReason::Completed);
    assert_eq!(out.messages[2], tool_message("a", "故意失敗", true));
    assert_eq!(out.messages[3], tool_message("b", "已計數", false));
    assert_eq!(
        out.messages[4],
        tool_message("c", "there is no tool named missing", true)
    );
}

#[tokio::test]
async fn a_duplicate_call_id_still_has_one_result_per_call_when_the_run_is_cancelled() {
    let cancel = CancellationToken::new();
    let tool = Counter {
        runs: Arc::default(),
        cancel_on_call: Some(cancel.clone()),
    };
    let model = Script::new(vec![calls_reply(&[
        ("a", "count", json!({})),
        ("a", "count", json!({})),
        ("b", "count", json!({})),
    ])]);
    let out = runtime(model, tool, 8).run(task(), &cancel).await;
    assert_paired(&out, &["a", "a", "b"], StopReason::Cancelled);
    assert_eq!(out.messages[2], tool_message("a", "已計數", false));
    assert_eq!(out.messages[4], tool_message("b", NOT_RUN, true));
}

#[tokio::test]
async fn a_cancel_between_two_calls_keeps_the_first_result_and_marks_the_second() {
    let cancel = CancellationToken::new();
    let tool = Counter {
        runs: Arc::default(),
        cancel_on_call: Some(cancel.clone()),
    };
    let model = Script::new(vec![calls_reply(&[
        ("v1", "count", json!({})),
        ("v2", "count", json!({})),
    ])]);
    let out = runtime(model, tool, 8).run(task(), &cancel).await;
    assert_paired(&out, &["v1", "v2"], StopReason::Cancelled);
    assert_eq!(out.messages[2], tool_message("v1", "已計數", false));
    assert_eq!(out.messages[3], tool_message("v2", NOT_RUN, true));
}

#[tokio::test(start_paused = true)]
async fn a_tool_cut_off_by_the_time_limit_is_reported_as_unknown_not_as_not_run() {
    let (_, tool) = counter();
    let model = Script::new(vec![
        calls_reply(&[
            ("a", "count", json!({})),
            ("b", "stuck", json!({})),
            ("c", "count", json!({})),
        ]),
        Ok(Message::text("整理")),
    ]);
    let out = run(runtime(model, tool, 8)
        .tool(Stuck)
        .time_limit(Duration::from_millis(20)))
    .await;
    assert_paired(&out, &["a", "b", "c"], StopReason::Completed);
    assert_eq!(out.messages[2], tool_message("a", "已計數", false));
    assert_eq!(out.messages[3], tool_message("b", RESULT_UNKNOWN, true));
    assert_eq!(out.messages[4], tool_message("c", TOOLS_OFF, true));
}

#[tokio::test]
async fn a_cancel_while_a_tool_hangs_ends_the_run_at_once() {
    let cancel = CancellationToken::new();
    let (_, tool) = counter();
    let model = Script::new(vec![calls_reply(&[("a", "stuck", json!({}))])]);
    let mut rt = runtime(model, tool, 8).tool(Stuck);
    let stopper = cancel.clone();
    let (out, ()) = tokio::join!(rt.run(task(), &cancel), async move {
        tokio::task::yield_now().await;
        stopper.cancel();
    });
    assert_paired(&out, &["a"], StopReason::Cancelled);
    assert_eq!(out.messages[2], tool_message("a", RESULT_UNKNOWN, true));
}

#[tokio::test]
async fn a_rule_that_stops_before_a_tool_leaves_every_call_marked_as_not_run() {
    let (_, tool) = counter();
    let model = Script::new(vec![calls_reply(&[
        ("a", "count", json!({})),
        ("b", "count", json!({})),
    ])]);
    let rt = runtime(model, tool, 8).hook(Verdict(|| DispatchAction::Stop("攔下".into())));
    let out = run(rt).await;
    assert_paired(&out, &["a", "b"], StopReason::StoppedByRule);
    assert_eq!(out.messages[2], tool_message("a", NOT_RUN, true));
    assert_eq!(out.messages[3], tool_message("b", NOT_RUN, true));
}

struct StopAfter;

impl Hook for StopAfter {
    async fn on_outcome(&self, _: Outcome<'_>) -> OutcomeAction {
        OutcomeAction::Stop("收不下".into())
    }
}

#[tokio::test]
async fn a_rule_that_stops_after_a_tool_keeps_the_real_result() {
    let (_, tool) = counter();
    let model = Script::new(vec![calls_reply(&[
        ("a", "count", json!({})),
        ("b", "count", json!({})),
    ])]);
    let out = runtime(model, tool, 8)
        .hook(StopAfter)
        .run(task(), &CancellationToken::new())
        .await;
    assert_paired(&out, &["a", "b"], StopReason::StoppedByRule);
    assert_eq!(out.messages[2], tool_message("a", "已計數", false));
    assert_eq!(out.messages[3], tool_message("b", NOT_RUN, true));
}

struct CancelThenStop(CancellationToken);

impl Hook for CancelThenStop {
    async fn on_dispatch(&self, _: Dispatch<'_>) -> DispatchAction {
        self.0.cancel();
        DispatchAction::Stop("the run was asked to stop".into())
    }
}

#[tokio::test]
async fn a_rule_that_stops_because_of_a_cancel_is_reported_as_a_cancel() {
    let cancel = CancellationToken::new();
    let (_, tool) = counter();
    let model = Script::new(vec![call_reply("a")]);
    let out = runtime(model, tool, 8)
        .hook(CancelThenStop(cancel.clone()))
        .run(task(), &cancel)
        .await;
    assert_paired(&out, &["a"], StopReason::Cancelled);
}

#[tokio::test]
async fn calls_that_no_capability_handles_are_marked_as_not_run() {
    let (_, tool) = counter();
    let rt = AgentRuntime::new(agent(), Script::new(vec![call_reply("a")]))
        .hook(proceed())
        .tool(tool)
        .capability(Loop::new());
    let out = run(rt).await;
    assert_paired(&out, &["a"], StopReason::Stalled);
    assert_eq!(out.messages[2], tool_message("a", NOT_RUN, true));
}

#[tokio::test]
async fn the_turn_limit_and_a_model_error_keep_their_own_reasons() {
    let (_, tool) = counter();
    let limited = run(runtime(Script::new(vec![call_reply("a")]), tool, 1)).await;
    assert_paired(&limited, &["a"], StopReason::LimitReached);
    let (_, tool) = counter();
    let broken = run(runtime(
        Script::new(vec![
            call_reply("a"),
            Err(ModelError::new(ModelFailure::Refused, "拒絕")),
        ]),
        tool,
        8,
    ))
    .await;
    assert_paired(&broken, &["a"], StopReason::ModelFailed);
}

struct StopOnTurn(usize);

impl Hook for StopOnTurn {
    async fn on_dispatch(&self, dispatch: Dispatch<'_>) -> DispatchAction {
        if dispatch.turn == self.0 {
            return DispatchAction::Stop("enough".into());
        }
        DispatchAction::Proceed
    }
}

#[tokio::test]
async fn a_call_id_used_again_is_not_mistaken_for_the_call_that_ran_before() {
    let (_, tool) = counter();
    let model = Script::new(vec![call_reply("a"), call_reply("a")]);
    let out = runtime(model, tool, 8)
        .hook(StopOnTurn(1))
        .run(task(), &CancellationToken::new())
        .await;
    assert_paired(&out, &["a", "a"], StopReason::StoppedByRule);
    assert_eq!(out.messages[2], tool_message("a", "已計數", false));
    assert_eq!(out.messages[4], tool_message("a", NOT_RUN, true));
}

fn stop_after_every_reply_and_report(event: &Event, _: &CapabilityContext) -> Vec<Intent> {
    match event {
        Event::TaskReceived(_) => Vec::new(),
        _ => vec![Intent::Stop],
    }
}

#[tokio::test]
async fn a_second_stop_does_not_undo_the_first() {
    let (_, tool) = counter();
    let rt = runtime(Script::new(vec![call_reply("a")]), tool, 8).capability(Probe {
        name: "stopper",
        fired: false,
        propose: stop_after_every_reply_and_report,
        once: false,
    });
    assert_paired(&run(rt).await, &["a"], StopReason::LimitReached);
}
