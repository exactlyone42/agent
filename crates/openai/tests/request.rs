use agent_harness::{Message, Model, ModelError, ModelFailure, ModelReply, ToolCall, Usage};
use agent_harness_openai::OpenAi;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};
use url::Url;

const REPLY: &str = r#"{"choices":[{"message":{"content":"ok"}}]}"#;
const ERROR_LIMIT: usize = 16 * 1024;

async fn serve() -> (Url, JoinHandle<String>) {
    serve_reply(REPLY).await
}

async fn serve_reply(reply: &str) -> (Url, JoinHandle<String>) {
    serve_response("200 OK", "", reply.len(), reply).await
}

async fn serve_response(
    status: &str,
    headers: &str,
    length: usize,
    body: &str,
) -> (Url, JoinHandle<String>) {
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{headers}content-length: {length}\r\nconnection: close\r\n\r\n{body}"
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    let handle = tokio::spawn(async move {
        let accepted = tokio::time::timeout(Duration::from_secs(5), listener.accept()).await;
        let (mut stream, _) = accepted.expect("no request arrived").unwrap();
        let mut raw = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let read = stream.read(&mut chunk).await.unwrap();
            raw.extend_from_slice(&chunk[..read]);
            let text = String::from_utf8_lossy(&raw).to_string();
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                continue;
            };
            let length = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(str::to_owned)
                })
                .map(|value| value.trim().parse::<usize>().unwrap())
                .unwrap_or(0);
            if body.len() >= length {
                break;
            }
        }
        stream.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8(raw).unwrap()
    });
    (url, handle)
}

fn body_of(raw: &str) -> Value {
    serde_json::from_str(raw.split_once("\r\n\r\n").unwrap().1).unwrap()
}

fn answered(call_id: &str) -> Message {
    Message::Tool {
        call_id: call_id.into(),
        content: "text".into(),
        is_error: false,
    }
}

fn two_calls(text: &str) -> Message {
    Message::Assistant {
        text: text.into(),
        calls: [("c1", "a"), ("c2", "b")]
            .map(|(id, path)| ToolCall {
                id: id.into(),
                name: "read".into(),
                args: json!({"path": path}),
            })
            .to_vec(),
    }
}

async fn ask(url: &Url, history: &[Message]) -> Result<ModelReply, ModelError> {
    let model = OpenAi::new(url, "m", "", Duration::from_secs(5)).unwrap();
    model.complete(history, &[]).await
}

async fn failure_of(status: &str, headers: &str, body: &str) -> ModelError {
    let (url, handle) = serve_response(status, headers, body.len(), body).await;
    let error = ask(&url, &[Message::User("hi".into())]).await.unwrap_err();
    handle.await.unwrap();
    error
}

#[tokio::test]
async fn plain_assistant_message_has_no_tool_calls_field() {
    let (url, handle) = serve().await;
    let model = OpenAi::new(&url, "m", "", Duration::from_secs(5)).unwrap();
    let history = [Message::Assistant {
        text: "hello".into(),
        calls: vec![],
    }];
    model.complete(&history, &[]).await.unwrap();
    let body = body_of(&handle.await.unwrap());
    assert_eq!(
        body["messages"][0],
        json!({"role": "assistant", "content": "hello"})
    );
}

#[tokio::test]
async fn assistant_message_with_calls_keeps_them() {
    let (url, handle) = serve().await;
    let model = OpenAi::new(&url, "m", "", Duration::from_secs(5)).unwrap();
    let history = [
        Message::call("c1", "read", json!({"path": "a"})),
        answered("c1"),
    ];
    model.complete(&history, &[]).await.unwrap();
    let body = body_of(&handle.await.unwrap());
    assert_eq!(body["messages"][0]["tool_calls"][0]["id"], "c1");
    assert_eq!(body["messages"][0]["content"], Value::Null);
}

#[tokio::test]
async fn bearer_header_is_sent_only_with_a_key() {
    let (url, handle) = serve().await;
    let model = OpenAi::new(&url, "m", "secret", Duration::from_secs(5)).unwrap();
    model
        .complete(&[Message::User("hi".into())], &[])
        .await
        .unwrap();
    let with_key = handle.await.unwrap().to_ascii_lowercase();
    assert!(with_key.contains("authorization: bearer secret"));

    let (url, handle) = serve().await;
    let model = OpenAi::new(&url, "m", "", Duration::from_secs(5)).unwrap();
    model
        .complete(&[Message::User("hi".into())], &[])
        .await
        .unwrap();
    let without_key = handle.await.unwrap().to_ascii_lowercase();
    assert!(!without_key.contains("authorization"));
}

async fn check(status: &str, body: &str, key: &str) -> (Result<(), ModelError>, String) {
    let (url, handle) = serve_response(status, "", body.len(), body).await;
    let service = OpenAi::new(&url, "", key, Duration::from_secs(5)).unwrap();
    let checked = service.check_service().await;
    (checked, handle.await.unwrap().to_ascii_lowercase())
}

#[tokio::test]
async fn checking_the_service_only_asks_for_its_models() {
    let (checked, request) = check("200 OK", r#"{"data":[]}"#, "secret").await;
    checked.unwrap();
    assert!(request.starts_with("get /v1/models http/1.1\r\n"));
    assert!(request.contains("authorization: bearer secret"));

    let (checked, request) = check("200 OK", r#"{"data":[{"id":"m"}]}"#, "").await;
    checked.unwrap();
    assert!(!request.contains("authorization"));
}

#[tokio::test]
async fn a_service_that_lists_no_models_fails_the_check() {
    let answers = [
        ("200 OK", "{}", ModelFailure::BadReply),
        ("200 OK", r#"{"data":{}}"#, ModelFailure::BadReply),
        ("200 OK", "<html>", ModelFailure::BadReply),
        ("401 Unauthorized", "{}", ModelFailure::KeyRejected),
        ("503 Busy", "{}", ModelFailure::Unavailable),
    ];
    for (status, body, failure) in answers {
        let (checked, _) = check(status, body, "").await;
        assert_eq!(checked.unwrap_err().failure, failure, "{status} {body}");
    }
}

const BROKEN_ARGUMENTS_REPLY: &str = r#"{"choices":[{"message":{"content":null,"tool_calls":[{"id":"c1","type":"function","function":{"name":"read","arguments":"{broken"}}]}}]}"#;

#[tokio::test]
async fn broken_tool_arguments_become_a_call_the_tool_can_refuse() {
    let (url, handle) = serve_reply(BROKEN_ARGUMENTS_REPLY).await;
    let model = OpenAi::new(&url, "m", "", Duration::from_secs(5)).unwrap();
    let reply = model
        .complete(&[Message::User("go".into())], &[])
        .await
        .unwrap();
    handle.await.unwrap();
    assert_eq!(reply.message, Message::call("c1", "read", json!("{broken")));
}

const TWO_CALLS_REPLY: &str = r#"{"choices":[{"message":{"content":"reading","tool_calls":[{"id":"c1","type":"function","function":{"name":"read","arguments":"{\"path\":\"a\"}"}},{"id":"c2","type":"function","function":{"name":"read","arguments":"{\"path\":\"b\"}"}}]}}]}"#;

#[tokio::test]
async fn several_calls_in_one_reply_keep_their_order() {
    let (url, handle) = serve_reply(TWO_CALLS_REPLY).await;
    let reply = ask(&url, &[Message::User("go".into())]).await.unwrap();
    handle.await.unwrap();
    assert_eq!(reply.message, two_calls("reading"));
}

#[tokio::test]
async fn refused_arguments_are_sent_back_as_an_empty_object() {
    let (url, handle) = serve().await;
    let model = OpenAi::new(&url, "m", "", Duration::from_secs(5)).unwrap();
    let history = [
        Message::call("c1", "read", json!("{broken")),
        answered("c1"),
    ];
    model.complete(&history, &[]).await.unwrap();
    let body = body_of(&handle.await.unwrap());
    assert_eq!(
        body["messages"][0]["tool_calls"][0]["function"]["arguments"],
        json!("{}")
    );
}

#[tokio::test]
async fn each_kind_of_refusal_is_told_apart() {
    let quota = |code: &str| json!({"error": {"code": code}}).to_string();
    let cases = [
        (
            "500 Internal Server Error",
            "{}".to_owned(),
            ModelFailure::Unavailable,
        ),
        (
            "503 Service Unavailable",
            "busy".to_owned(),
            ModelFailure::Unavailable,
        ),
        (
            "429 Too Many Requests",
            "{}".to_owned(),
            ModelFailure::Unavailable,
        ),
        (
            "429 Too Many Requests",
            "busy".to_owned(),
            ModelFailure::Unavailable,
        ),
        (
            "429 Too Many Requests",
            quota("scheduler_queue_full"),
            ModelFailure::Unavailable,
        ),
        (
            "429 Too Many Requests",
            quota("insufficient_quota"),
            ModelFailure::OutOfQuota,
        ),
        (
            "429 Too Many Requests",
            quota("quota_exceeded"),
            ModelFailure::OutOfQuota,
        ),
        (
            "429 Too Many Requests",
            quota("quota_deferred"),
            ModelFailure::OutOfQuota,
        ),
        (
            "400 Bad Request",
            quota("quota_exceeded"),
            ModelFailure::Refused,
        ),
        (
            "401 Unauthorized",
            "{}".to_owned(),
            ModelFailure::KeyRejected,
        ),
        (
            "408 Request Timeout",
            quota("scheduler_queue_expired"),
            ModelFailure::Unavailable,
        ),
        (
            "307 Temporary Redirect",
            "{}".to_owned(),
            ModelFailure::Refused,
        ),
    ];
    for (status, body, expected) in cases {
        let error = failure_of(status, "", &body).await;
        assert_eq!(error.failure, expected, "{status} {body}");
        assert!(error.message.contains(status), "{}", error.message);
        assert_eq!(error.retry_after, None);
    }
}

#[tokio::test]
async fn a_refusal_is_read_only_up_to_a_limit() {
    let body = json!({"error": {"code": "model_forbidden"}}).to_string();
    for (length, shown) in [(ERROR_LIMIT, true), (ERROR_LIMIT + 1, false)] {
        let padded = format!("{body:length$}");
        let error = failure_of("403 Forbidden", "", &padded).await;
        assert_eq!(error.failure, ModelFailure::Refused);
        assert_eq!(error.message.contains("model_forbidden"), shown, "{length}");
    }
}

#[tokio::test]
async fn the_code_in_a_refusal_that_was_cut_short_is_not_used() {
    let body = json!({"error": {"code": "quota_exceeded"}}).to_string();
    let status = "429 Too Many Requests";
    let (url, handle) = serve_response(status, "", body.len() + 1, &body).await;
    let error = ask(&url, &[Message::User("hi".into())]).await.unwrap_err();
    handle.await.unwrap();
    assert_eq!(error.failure, ModelFailure::Unavailable);
}

#[tokio::test]
async fn the_wait_that_the_service_asks_for_is_reported() {
    let cases = [
        ("retry-after: 0\r\n", Some(Duration::ZERO)),
        ("Retry-After: 7\r\n", Some(Duration::from_secs(7))),
        (
            "retry-after: Fri, 25 Dec 2020 00:00:00 GMT\r\n",
            Some(Duration::ZERO),
        ),
        ("retry-after: -1\r\n", None),
        ("retry-after: soon\r\n", None),
    ];
    for (header, expected) in cases {
        let error = failure_of("503 Service Unavailable", header, "{}").await;
        assert_eq!(error.retry_after, expected, "{header}");
    }
}

#[tokio::test]
async fn a_wait_given_as_a_date_lasts_until_that_date() {
    let header = "retry-after: Thu, 31 Dec 2099 23:59:59 GMT\r\n";
    let error = failure_of("503 Service Unavailable", header, "{}").await;
    let until = SystemTime::now() + error.retry_after.expect("wait");
    let expected = SystemTime::UNIX_EPOCH + Duration::from_secs(4_102_444_799);
    let gap = until
        .duration_since(expected)
        .unwrap_or_else(|early| early.duration());
    assert!(gap < Duration::from_secs(60), "{gap:?}");
}

#[tokio::test]
async fn a_broken_connection_is_not_a_bad_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    drop(listener);
    let refused = ask(&url, &[]).await.unwrap_err();
    assert_eq!(refused.failure, ModelFailure::Unreachable);

    let (url, handle) = serve_response("200 OK", "", REPLY.len() + 1, REPLY).await;
    let cut = ask(&url, &[]).await.unwrap_err();
    handle.await.unwrap();
    assert_eq!(cut.failure, ModelFailure::Unreachable);

    for body in ["not json", "{}", r#"{"choices":[]}"#] {
        let error = failure_of("200 OK", "", body).await;
        assert_eq!(error.failure, ModelFailure::BadReply, "{body}");
    }
}

#[tokio::test]
async fn missing_usage_stays_unknown() {
    let cases = [
        (
            json!({"prompt_tokens": 12, "completion_tokens": 3}),
            Some(12),
            Some(3),
        ),
        (json!({"prompt_tokens": 0}), Some(0), None),
        (
            json!({"prompt_tokens": -1, "completion_tokens": "3"}),
            None,
            None,
        ),
        (json!({"prompt_tokens": 4_294_967_296_u64}), None, None),
        (Value::Null, None, None),
    ];
    for (usage, input_tokens, output_tokens) in cases {
        let body = json!({"choices": [{"message": {"content": "ok"}}], "usage": usage});
        let (url, handle) = serve_reply(&body.to_string()).await;
        let reply = ask(&url, &[]).await.unwrap();
        handle.await.unwrap();
        let expected = Usage {
            input_tokens,
            output_tokens,
        };
        assert_eq!(reply.usage, expected, "{body}");
    }
}

#[tokio::test]
async fn only_the_model_name_depends_on_the_model() {
    let parameters = json!({"temperature": 0.5, "model": "other", "messages": []});
    let history = [
        Message::User("go".into()),
        two_calls("reading"),
        answered("c1"),
        answered("c2"),
    ];
    let mut bodies = Vec::new();
    for name in ["gpt", "claude", "gemini"] {
        let (url, handle) = serve().await;
        let model = OpenAi::new(&url, name, "", Duration::from_secs(5))
            .unwrap()
            .parameters(parameters.as_object().unwrap().clone());
        model.complete(&history, &[]).await.unwrap();
        let mut body = body_of(&handle.await.unwrap());
        assert_eq!(body["model"], name);
        body["model"] = Value::Null;
        bodies.push(body);
    }
    assert_eq!(bodies[0], bodies[1]);
    assert_eq!(bodies[0], bodies[2]);
    assert_eq!(bodies[0]["temperature"], 0.5);
    let messages = bodies[0]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 4);
    let called = messages[1]["tool_calls"].as_array().unwrap();
    for (call, result) in called.iter().zip(&messages[2..]) {
        assert_eq!(call["id"], result["tool_call_id"]);
    }
}

#[tokio::test]
async fn a_conversation_without_matching_results_is_never_sent() {
    let user = || Message::User("go".into());
    let both = || two_calls("");
    let call = |id: &str| Message::call(id, "read", json!({"path": "a"}));
    let histories = [
        vec![user(), both()],
        vec![user(), both(), answered("c1")],
        vec![user(), both(), answered("c2"), answered("c1")],
        vec![user(), both(), answered("c1"), user(), answered("c2")],
        vec![user(), both(), answered("c1"), both(), answered("c2")],
        vec![
            user(),
            call("c1"),
            call("c2"),
            answered("c1"),
            answered("c2"),
        ],
        vec![user(), answered("c1")],
    ];
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    for history in histories {
        let error = ask(&url, &history).await.unwrap_err();
        assert_eq!(error.failure, ModelFailure::Refused, "{history:?}");
    }
    let contacted = tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
    assert!(contacted.is_err());
}
