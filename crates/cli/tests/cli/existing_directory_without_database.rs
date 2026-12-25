use crate::case::Case;

#[test]
fn existing_directory_without_database_is_refused_for_queries() {
    let case = Case::new();
    create_private_directory(&case.state());
    let result = case.run(&["status", "missing"]);
    assert_eq!(result.code(), Some(1));
    assert!(
        result.stderr.contains("找不到或無法讀取任務資料庫"),
        "{}",
        result.stderr
    );
    assert_eq!(result.error_code(), "database_unreadable");
    assert!(!case.database().exists());
}

#[test]
fn listing_before_the_first_task_shows_nothing() {
    let case = Case::new();
    assert_eq!(case.run(&["doctor"]).code(), Some(0));
    assert!(!case.database().exists());
    let result = case.run(&["list"]);
    assert_eq!(result.code(), Some(0), "{}", result.stderr);
    assert_eq!((result.stdout.as_str(), result.stderr.as_str()), ("", ""));
    assert!(!case.database().exists());
}

#[cfg(unix)]
#[test]
fn listing_refuses_a_database_link_to_nowhere() {
    let case = Case::new();
    create_private_directory(&case.state());
    std::os::unix::fs::symlink("nowhere", case.database()).expect("link database");
    let result = case.run(&["list"]);
    assert_eq!(result.error_code(), "database_not_plain");
}

fn create_private_directory(path: &std::path::Path) {
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path).expect("create state directory");
}
