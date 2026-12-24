use agent_harness::{
    AgentId, AgentIdentity, CancellationToken, Hook, Message, Model, ModelError, ModelFailure,
    ModelReply, MortalAgent, Outcome, OutcomeAction, RunError, RunOutput, Tool, ToolCall,
    ToolFuture, ToolResult, ToolSpec,
};
use agent_harness_capabilities::{Loop, ToolCalling};
use agent_platform_agent::agent_runtime::AgentRuntime;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

const COUNTED: &str = "counted";
const PLENTY: usize = 8;

type Log = Arc<Mutex<Vec<&'static str>>>;
type Polled = Result<Vec<String>, String>;

struct Script {
    replies: Mutex<VecDeque<Message>>,
    log: Log,
}

impl Model for Script {
    async fn complete(&self, _: &[Message], _: &[ToolSpec]) -> Result<ModelReply, ModelError> {
        self.log.lock().unwrap().push("ask");
        let reply = self.replies.lock().unwrap().pop_front();
        reply
            .map(Into::into)
            .ok_or_else(|| ModelError::new(ModelFailure::BadReply, "the script is empty"))
    }
}

struct Count(Log);

impl Tool for Count {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "count".into(),
            description: "count".into(),
            parameters: json!({}),
        }
    }

    fn call(&self, _: Value) -> ToolFuture<'_> {
        Box::pin(async move {
            self.0.lock().unwrap().push("run");
            Ok(COUNTED.to_owned().into())
        })
    }
}

#[derive(Clone, Default)]
struct Journal {
    log: Log,
    saved: Arc<Mutex<Vec<Message>>>,
    waiting: Arc<Mutex<VecDeque<Polled>>>,
    full: bool,
}

impl Journal {
    fn waiting(polls: Vec<Polled>) -> Self {
        Self {
            waiting: Arc::new(Mutex::new(polls.into())),
            ..Self::default()
        }
    }

    fn log(&self) -> Vec<&'static str> {
        self.log.lock().unwrap().clone()
    }

    fn count(&self, entry: &str) -> usize {
        self.log().iter().filter(|logged| **logged == entry).count()
    }

    fn saved(&self) -> Vec<Message> {
        self.saved.lock().unwrap().clone()
    }
}

impl Hook for Journal {
    async fn on_outcome(&self, event: Outcome<'_>) -> OutcomeAction {
        self.log.lock().unwrap().push("receipt");
        self.saved.lock().unwrap().push(Message::Tool {
            call_id: event.call.id.clone(),
            content: event.content.into(),
            is_error: event.result == ToolResult::Failed,
        });
        OutcomeAction::Proceed
    }

    async fn on_message(&self, message: &Message) -> OutcomeAction {
        self.log.lock().unwrap().push("save");
        if self.full {
            return OutcomeAction::Stop("the disk is full".into());
        }
        self.saved.lock().unwrap().push(message.clone());
        OutcomeAction::Proceed
    }

    async fn instructions(&self) -> Polled {
        let polled = self.waiting.lock().unwrap().pop_front();
        let added = polled.unwrap_or_else(|| Ok(Vec::new()))?;
        let messages = added.iter().cloned().map(Message::User);
        self.saved.lock().unwrap().extend(messages);
        Ok(added)
    }
}

fn user(text: &str) -> Message {
    Message::User(text.into())
}

fn calls(calls: &[(&str, &str)]) -> Message {
    let calls = calls.iter().map(|(id, name)| ToolCall {
        id: (*id).into(),
        name: (*name).into(),
        args: json!({}),
    });
    Message::Assistant {
        text: String::new(),
        calls: calls.collect(),
    }
}

fn counted(id: &str) -> Message {
    Message::Tool {
        call_id: id.into(),
        content: COUNTED.into(),
        is_error: false,
    }
}

async fn resume(
    history: Vec<Message>,
    replies: Vec<Message>,
    max_turns: usize,
    journal: &Journal,
) -> RunOutput {
    let identity = AgentIdentity {
        name: "worker".into(),
    };
    let model = Script {
        replies: Mutex::new(replies.into()),
        log: journal.log.clone(),
    };
    AgentRuntime::new(MortalAgent::new(AgentId("a1".into()), identity), model)
        .hook(journal.clone())
        .tool(Count(journal.log.clone()))
        .capability(Loop::new().max_turns(max_turns))
        .capability(ToolCalling::new())
        .run(history, &CancellationToken::new())
        .await
}

#[tokio::test]
async fn a_reply_is_saved_before_its_tools_run() {
    let journal = Journal::default();
    let replies = vec![calls(&[("a", "count")]), Message::text("done")];
    let out = resume(vec![user("x")], replies, PLENTY, &journal).await;
    assert_eq!(out.result.unwrap(), "done");
    let order = ["ask", "save", "run", "receipt", "ask", "save"];
    assert_eq!(journal.log(), order);
}

#[tokio::test]
async fn a_reply_that_cannot_be_saved_runs_no_tool() {
    let journal = Journal {
        full: true,
        ..Journal::default()
    };
    let replies = vec![calls(&[("a", "count")]), Message::text("done")];
    let out = resume(vec![user("x")], replies, PLENTY, &journal).await;
    assert!(matches!(out.result, Err(RunError::Stopped(why)) if why == "the disk is full"));
    assert_eq!(journal.log(), ["ask", "save"]);
}

#[tokio::test]
async fn a_run_continues_from_every_saved_message() {
    let replies = vec![
        calls(&[("a", "count"), ("a", "count"), ("b", "missing")]),
        calls(&[("c", "count"), ("d", "count")]),
        Message::text("done"),
    ];
    let journal = Journal::default();
    let whole = resume(vec![user("x")], replies, PLENTY, &journal)
        .await
        .messages;
    assert_eq!(whole.len(), 9);
    assert_eq!(journal.saved(), whole[1..]);
    for length in 1..=whole.len() {
        let (before, after) = whole.split_at(length);
        let replies: Vec<_> = after
            .iter()
            .filter(|message| matches!(message, Message::Assistant { .. }))
            .cloned()
            .collect();
        let runs = ["a", "c", "d"].map(counted);
        let runs = after.iter().filter(|message| runs.contains(message));
        let (asks, runs) = (replies.len(), runs.count());
        let journal = Journal::default();
        let out = resume(before.to_vec(), replies, PLENTY, &journal).await;
        assert_eq!(out.messages, whole, "{length}");
        assert_eq!(out.result.unwrap(), "done", "{length}");
        assert_eq!(journal.saved(), after, "{length}");
        assert_eq!(journal.count("ask"), asks, "{length}");
        assert_eq!(journal.count("run"), runs, "{length}");
    }
}

#[tokio::test]
async fn waiting_instructions_join_the_next_question() {
    let journal = Journal::waiting(vec![Ok(vec!["first".into(), "second".into()])]);
    let out = resume(
        vec![user("x")],
        vec![Message::text("done")],
        PLENTY,
        &journal,
    )
    .await;
    let added = [user("first"), user("second"), Message::text("done")];
    assert_eq!(out.messages[1..], added);
    assert_eq!(journal.saved(), added);
}

#[tokio::test]
async fn an_instruction_after_the_last_answer_asks_again() {
    let whole = [
        user("x"),
        Message::text("done"),
        user("more"),
        Message::text("done again"),
    ];
    let waiting = Journal::waiting(vec![Ok(Vec::new()), Ok(vec!["more".into()])]);
    let replies = vec![whole[1].clone(), whole[3].clone()];
    let live = resume(whole[..1].to_vec(), replies, PLENTY, &waiting).await;
    let journal = Journal::default();
    let resumed = resume(whole[..3].to_vec(), whole[3..].to_vec(), PLENTY, &journal).await;
    for out in [live, resumed] {
        assert_eq!(out.messages, whole);
        assert_eq!(out.result.unwrap(), "done again");
    }
}

#[tokio::test]
async fn turns_before_the_interruption_still_count() {
    for history in [
        vec![user("x"), calls(&[("a", "count")]), counted("a")],
        vec![user("x"), Message::text("done"), user("more")],
    ] {
        let journal = Journal::waiting(vec![Ok(vec!["late".into()])]);
        let out = resume(history.clone(), Vec::new(), 1, &journal).await;
        assert!(matches!(out.result, Err(RunError::TurnLimit)));
        assert_eq!(out.messages, history);
        assert!(journal.log().is_empty());
    }
}

#[tokio::test]
async fn unreadable_instructions_stop_the_run() {
    let journal = Journal::waiting(vec![Err("unreadable".into())]);
    let out = resume(vec![user("x")], Vec::new(), PLENTY, &journal).await;
    assert!(matches!(out.result, Err(RunError::Stopped(why)) if why == "unreadable"));
    assert!(journal.log().is_empty());
}
