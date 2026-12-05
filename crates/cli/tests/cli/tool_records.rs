use crate::record_scenario::RecordScenario;
use crate::run_each::run_each;

#[test]
fn allow_list_and_tool_records_control_real_tool_execution() {
    let mut actions = vec!["listed", "unlisted", "claim_failure", "receipt_failure"];
    if cfg!(target_os = "linux") {
        actions.extend([
            "receipt_busy",
            "receipt_busy_timeout",
            "receipt_busy_cancel",
        ]);
    }
    run_each(actions, |action| {
        let mut scenario = RecordScenario::start(action);
        scenario.act();
        scenario.finish();
    });
}
