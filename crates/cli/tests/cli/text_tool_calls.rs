use crate::case::Case;
use crate::completion::completion;
use crate::fake_server::FakeServer;
use crate::output_call::output_call;
use crate::output_only_task::output_only_task;
use crate::text_message::text_message;
use crate::write_json::write_json;
use serde_json::json;

const WRITTEN_AS_TEXT: &str =
    "<tool_call>{\"name\": \"write_output\", \"arguments\": {\"content\": \"kept\"}}</tool_call>";

#[test]
fn a_tool_call_written_as_text_is_asked_for_again() {
    let server = FakeServer::start(|index, _, stream| {
        let reply = match index {
            1 => completion(text_message(WRITTEN_AS_TEXT), "stop"),
            2 => output_call("kept"),
            _ => completion(text_message("done"), "stop"),
        };
        write_json(stream, &reply);
    });
    let case = Case::new();
    let task = output_only_task(&case, &server);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.code(), Some(2), "{}", outcome.stderr);
    let requests = server.requests();
    assert_eq!(requests.len(), 3);
    let messages = requests[1]["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[1]["content"], json!(WRITTEN_AS_TEXT));
    assert_eq!(messages[2]["role"], "user");
    let written = std::fs::read_to_string(case.root().join("output.txt"));
    assert_eq!(written.expect("artifact"), "kept");
}

#[test]
fn tool_calls_that_stay_text_never_count_as_a_finished_task() {
    let server = FakeServer::start(|_, _, stream| {
        write_json(stream, &completion(text_message(WRITTEN_AS_TEXT), "stop"));
    });
    let case = Case::new();
    let task = output_only_task(&case, &server);
    let outcome = case.run(&["run", task.to_str().expect("task path")]);
    assert_eq!(outcome.code(), Some(1), "{}", outcome.stdout);
    assert_eq!(outcome.error_code(), "model_run_failed");
    assert_eq!(server.requests().len(), 3);
}
