use crate::assert_secret_absent::{SECRET, assert_secret_absent};
use crate::case::{Case, ENGLISH, LANGUAGE_ENV};
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::model_calls::model_calls;
use crate::output_call::output_call;
use crate::output_only_task::output_only_task;
use crate::run_each::run_each;
use crate::task_id_of::task_id_of;
use crate::text_message::text_message;
use crate::write_json::write_json;
use crate::write_reply::write_reply;
use serde_json::{Value, json};

fn outcomes(calls: &[Value]) -> Vec<(u64, &str)> {
    calls
        .iter()
        .map(|call| {
            let attempt = call["attempt"].as_u64().expect("attempt");
            (attempt, call["outcome"].as_str().expect("outcome"))
        })
        .collect()
}

#[test]
fn a_failure_that_may_pass_is_asked_again() {
    let at_once = "Retry-After: 0\r\n";
    let busy = json!({"error": {"code": "scheduler_queue_full"}});
    let expired = json!({"error": {"code": "scheduler_queue_expired"}});
    let server = FakeServer::start(move |index, _, stream| match index {
        1 => {}
        2 => write_reply(stream, 503, at_once, &busy),
        3 => write_reply(stream, 429, at_once, &busy),
        4 => write_json(stream, &output_call("kept")),
        5 => write_reply(stream, 408, at_once, &expired),
        _ => write_json(stream, &completion(text_message("done"), "stop")),
    });
    let case = Case::new();
    let task = output_only_task(&case, &server);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let requests = server.requests();
    assert_eq!(requests.len(), 6);
    assert_eq!(requests[0], requests[3]);
    let calls = model_calls(&case, &task_id_of(&outcome.stderr));
    assert_eq!(
        outcomes(&calls),
        [
            (1, "unreachable"),
            (2, "unavailable"),
            (3, "unavailable"),
            (4, "replied"),
            (1, "unavailable"),
            (2, "replied"),
        ]
    );
}

#[test]
fn a_failure_that_waiting_cannot_fix_is_not_asked_again() {
    let quota = json!({"error": {"code": "insufficient_quota"}});
    let other = json!({"error": {"code": "invalid_request"}});
    let cases = [
        (400, &other, "refused", "model_run_failed"),
        (401, &other, "key_rejected", "api_key_rejected"),
        (403, &other, "refused", "model_run_failed"),
        (404, &other, "refused", "model_run_failed"),
        (429, &quota, "out_of_quota", "model_quota_exhausted"),
        (200, &other, "bad_reply", "model_run_failed"),
    ];
    run_each(cases, |(status, body, recorded, code)| {
        let body = body.clone();
        let server = FakeServer::start(move |_, _, stream| write_reply(stream, status, "", &body));
        let case = Case::new();
        let task = output_only_task(&case, &server);
        let outcome = case.run(&["run", task.to_str().expect("task path")]);
        assert_eq!(outcome.code(), Some(1), "{status}");
        assert_eq!(outcome.error_code(), code, "{status}");
        assert!(outcome.stderr.contains("開新任務"), "{}", outcome.stderr);
        let task_id = task_id_of(&outcome.stderr);
        let resumed = case.run(&["resume", &task_id]);
        assert_eq!(resumed.error_code(), "outcome_unknown", "{status}");
        assert_eq!(server.requests().len(), 1, "{status}");
        let calls = model_calls(&case, &task_id);
        assert_eq!(outcomes(&calls), [(1, recorded)], "{status}");
        assert_eq!(calls[0]["input_tokens"], Value::Null);
    });
}

#[test]
fn a_reply_without_usage_is_recorded_as_not_given() {
    let server = FakeServer::start(|index, _, stream| {
        let mut reply = output_call("kept");
        if index > 1 {
            reply = completion(text_message("done"), "stop");
            reply.as_object_mut().expect("reply").remove("usage");
        }
        write_json(stream, &reply);
    });
    let case = Case::new();
    let task = output_only_task(&case, &server);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let calls = model_calls(&case, &task_id_of(&outcome.stderr));
    let tokens: Vec<_> = calls
        .iter()
        .map(|call| (&call["input_tokens"], &call["output_tokens"]))
        .collect();
    assert_eq!(
        tokens,
        [(&json!(1), &json!(1)), (&Value::Null, &Value::Null)]
    );
    assert!(calls.iter().all(|call| call["duration_ms"].is_u64()));
}

#[test]
fn a_refusal_shows_the_short_code_of_the_service_and_never_the_key() {
    let long = "x".repeat(65);
    let echoed = format!("bad key {SECRET}");
    let cases = [
        (403, "model_forbidden", "403 Forbidden: model_forbidden"),
        (400, long.as_str(), "400 Bad Request)"),
        (400, echoed.as_str(), "400 Bad Request)"),
        (400, "", "400 Bad Request)"),
        (401, echoed.as_str(), "AGENT_API_KEY"),
    ];
    run_each(cases, |(status, code, shown)| {
        let body = json!({"error": {"code": code, "message": SECRET}});
        let server = FakeServer::start(move |_, _, stream| write_reply(stream, status, "", &body));
        let case = Case::new();
        let task = output_only_task(&case, &server);
        let mut command = case.cli(&["run", task.to_str().expect("task path")]);
        command
            .env("AGENT_API_KEY", SECRET)
            .env(LANGUAGE_ENV, ENGLISH);
        let outcome = case.execute(command);
        assert!(outcome.stderr.contains(shown), "{}", outcome.stderr);
        assert!(outcome.stderr.contains("new task"), "{}", outcome.stderr);
        assert_secret_absent(&case, &outcome);
    });
}
