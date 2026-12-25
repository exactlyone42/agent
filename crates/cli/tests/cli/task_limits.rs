use crate::case::Case;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::outcome::Outcome;
use crate::output_call::output_call;
use crate::run_each::run_each;
use crate::task_id_of::task_id_of;
use crate::text_message::text_message;
use crate::tool_call_message::tool_call_message;
use crate::write_json::write_json;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::time::Duration;

const SUMMARY: &str = "nothing was written yet";

fn run_limited(case: &Case, server: &FakeServer, limits: Value, parameters: Value) -> Outcome {
    let task = case.write_task(&json!({
        "endpoint": server.endpoint(),
        "model": "fixture-model",
        "model_parameters": parameters,
        "task": {
            "prompt": "copy the source",
            "input": "input.txt",
            "output": "output.txt",
            "allowed_tools": ["read_input", "write_output"],
            "limits": limits
        }
    }));
    case.run(&["run", task.to_str().expect("task path")])
}

fn answer_done(_: usize, _: &Value, stream: &mut TcpStream) {
    write_json(stream, &completion(text_message("done"), "stop"));
}

#[test]
fn a_task_that_runs_out_of_time_ends_with_a_summary_and_no_tools() {
    let server = FakeServer::start(|_, request, stream| {
        if request.get("tools").is_some() {
            std::thread::sleep(Duration::from_secs(4));
            return;
        }
        write_json(stream, &completion(text_message(SUMMARY), "stop"));
    });
    let case = Case::new();
    std::fs::write(case.root().join("input.txt"), "source").expect("source");
    let outcome = run_limited(&case, &server, json!({"seconds": 4}), json!({}));
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stderr);
    assert_eq!(outcome.error_code(), "artifact_missing");
    assert_eq!(server.requests().len(), 2);
    let result = case.run(&["result", &task_id_of(&outcome.stderr)]).json();
    assert_eq!(result["state"], "failed");
    assert_eq!(result["assistant_message"], SUMMARY);
}

#[test]
fn the_turn_limit_comes_from_the_task_file() {
    let server = FakeServer::start(|index, _, stream| {
        let call = tool_call_message(&format!("call_{index}"), "read_input", &json!({}));
        write_json(stream, &completion(call, "tool_calls"));
    });
    let case = Case::new();
    std::fs::write(case.root().join("input.txt"), "source").expect("source");
    let outcome = run_limited(&case, &server, json!({"turns": 2}), json!({}));
    assert_eq!(outcome.error_code(), "model_run_failed");
    assert_eq!(server.requests().len(), 2);
}

fn read_part(message: &Value) -> Option<(String, Option<u64>)> {
    let content = message["content"]
        .as_str()
        .filter(|_| message["role"] == "tool")?;
    let (text, note) = content.rsplit_once("\n[").unwrap_or((content, ""));
    let next = note
        .split_once("offset ")
        .and_then(|(_, rest)| rest.split(' ').next()?.parse().ok());
    Some((text.to_string(), next))
}

#[test]
fn a_long_source_is_read_to_the_end_in_parts() {
    let server = FakeServer::start(|index, request, stream| {
        let messages = request["messages"].as_array().expect("messages");
        let parts: Vec<_> = messages.iter().filter_map(read_part).collect();
        let next = parts.last().map_or(Some(0), |(_, next)| *next);
        let reply = match next {
            Some(offset) => {
                let arguments = json!({"offset": offset});
                let call = tool_call_message(&format!("call_{index}"), "read_input", &arguments);
                completion(call, "tool_calls")
            }
            None if index == 4 => {
                let whole: String = parts.into_iter().map(|(text, _)| text).collect();
                output_call(&whole)
            }
            None => completion(text_message("done"), "stop"),
        };
        write_json(stream, &reply);
    });
    let case = Case::new();
    let source = "來源 text ".repeat(250);
    std::fs::write(case.root().join("input.txt"), &source).expect("source");
    let outcome = run_limited(&case, &server, json!({"read_kib": 1}), json!({}));
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let written = std::fs::read_to_string(case.root().join("output.txt"));
    assert_eq!(written.expect("artifact"), source);
    assert_eq!(server.requests().len(), 5);
}

#[test]
fn limits_outside_the_allowed_range_are_refused() {
    let server = FakeServer::start(answer_done);
    let cases = [
        (json!({"seconds": 0}), "task_content_invalid"),
        (json!({"seconds": 3601}), "task_content_invalid"),
        (json!({"turns": 0}), "task_content_invalid"),
        (json!({"turns": 65}), "task_content_invalid"),
        (json!({"read_kib": 0}), "task_content_invalid"),
        (json!({"read_kib": 1025}), "task_content_invalid"),
        (json!({"minutes": 1}), "task_file_invalid"),
    ];
    run_each(&cases, |(limits, code)| {
        let outcome = run_limited(&Case::new(), &server, limits.clone(), json!({}));
        assert_eq!(outcome.code(), Some(1));
        assert_eq!(outcome.error_code(), *code);
    });
    assert!(server.requests().is_empty());
}

#[test]
fn extra_model_parameters_are_sent_but_cannot_replace_the_conversation() {
    let server = FakeServer::start(answer_done);
    let case = Case::new();
    std::fs::write(case.root().join("input.txt"), "source").expect("source");
    let parameters = json!({"temperature": 0, "reasoning_effort": "low"});
    run_limited(&case, &server, json!({}), parameters);
    let request = server.requests().pop().expect("request");
    assert_eq!(request["temperature"], 0);
    assert_eq!(request["reasoning_effort"], "low");
    assert_eq!(request["model"], "fixture-model");
    let sent = server.requests().len();
    run_each(["model", "messages", "tools", "stream"], |name| {
        let outcome = run_limited(&Case::new(), &server, json!({}), json!({name: true}));
        assert_eq!(outcome.error_code(), "task_file_invalid", "{name}");
    });
    assert_eq!(server.requests().len(), sent);
}
