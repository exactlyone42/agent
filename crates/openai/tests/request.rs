use agent_harness::{Message, Model, ToolCall};
use agent_harness_openai::OpenAi;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};
use url::Url;

const REPLY: &str = r#"{"choices":[{"message":{"content":"ok"}}]}"#;

async fn serve() -> (Url, JoinHandle<String>) {
    serve_reply(REPLY).await
}

async fn serve_reply(reply: &'static str) -> (Url, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    let handle = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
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
        let response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
            reply.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8(raw).unwrap()
    });
    (url, handle)
}

fn body_of(raw: &str) -> Value {
    serde_json::from_str(raw.split_once("\r\n\r\n").unwrap().1).unwrap()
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
    let history = [Message::Assistant {
        text: String::new(),
        calls: vec![ToolCall {
            id: "c1".into(),
            name: "read".into(),
            args: json!({"path": "a"}),
        }],
    }];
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
    assert_eq!(reply, Message::call("c1", "read", json!("{broken")));
}

#[tokio::test]
async fn refused_arguments_are_sent_back_as_an_empty_object() {
    let (url, handle) = serve().await;
    let model = OpenAi::new(&url, "m", "", Duration::from_secs(5)).unwrap();
    let history = [Message::call("c1", "read", json!("{broken"))];
    model.complete(&history, &[]).await.unwrap();
    let body = body_of(&handle.await.unwrap());
    assert_eq!(
        body["messages"][0]["tool_calls"][0]["function"]["arguments"],
        json!("{}")
    );
}
