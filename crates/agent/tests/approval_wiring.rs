use agent_harness::ToolCall;
use agent_harness_approval::{ApprovalStore, Policy};
use agent_platform_agent::{
    store::{APPROVAL_TTL_SECONDS, TOOL_CALL_LIMIT, TaskSpec, TaskStore},
    task::FileTask,
    task_approval::TaskApprovals,
};
use serde_json::json;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[test]
fn gate_defaults_match_store_limits() {
    let policy = Policy::default();
    assert_eq!(policy.max_calls, TOOL_CALL_LIMIT as usize);
    assert_eq!(
        policy.claim_wait,
        Duration::from_secs(APPROVAL_TTL_SECONDS as u64)
    );
}

#[test]
fn rejecting_a_call_records_it_in_the_task() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("tasks.sqlite3");
    let mut store = TaskStore::open(&path)?;
    let workspace = std::env::temp_dir();
    let (id, _) = store.start_spec(&TaskSpec {
        task_file: workspace.join("task.json"),
        task: FileTask {
            prompt: "work".into(),
            input: Some(workspace.join("input")),
            output: Some(workspace.join("output")),
            folder: None,
            expected: None,
            allowed_tools: vec!["read_input".into(), "write_output".into()],
            limits: Default::default(),
        },
        workspace,
        endpoint: "http://127.0.0.1:1/v1".into(),
        model: "fixture-model".into(),
        model_parameters: Default::default(),
    })?;
    let store = Arc::new(Mutex::new(store));
    let approvals = TaskApprovals::new(store.clone(), id.clone());
    let call = ToolCall {
        id: "call-1".into(),
        name: "write_output".into(),
        args: json!({}),
    };
    approvals.reject(&call).map_err(|_| "reject failed")?;
    let events = store.lock().map_err(|_| "poisoned")?.events(&id, 0)?;
    assert!(events.iter().any(|e| e.event_type == "tool_rejected"));
    Ok(())
}
