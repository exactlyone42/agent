use crate::case::Case;
use crate::run_each::run_each;

#[test]
fn queries_refuse_missing_database_and_invalid_arguments() {
    let commands: [(&[&str], &str); 7] = [
        (&["status", "missing"], "state_dir_missing"),
        (&["events", "missing"], "state_dir_missing"),
        (&["events", "missing", "x"], "invalid_event_position"),
        (
            &["events", "missing", "9223372036854775808"],
            "invalid_event_position",
        ),
        (&["status"], "invalid_arguments"),
        (&["events", "id", "0", "extra"], "invalid_arguments"),
        (&["version", "extra"], "invalid_arguments"),
    ];
    run_each(commands, |(command, code)| {
        let case = Case::new();
        let result = case.run(command);
        assert_eq!(result.code(), Some(1));
        assert_eq!(result.error_code(), code);
        assert!(!case.state().exists());
    });
}
