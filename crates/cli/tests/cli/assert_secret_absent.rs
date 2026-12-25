use crate::case::Case;
use crate::outcome::Outcome;

pub const SECRET: &str = "test-secret-canary";

pub fn assert_secret_absent(case: &Case, outcome: &Outcome) {
    assert!(!format!("{}{}", outcome.stdout, outcome.stderr).contains(SECRET));
    let mut folders = vec![case.state()];
    let mut searched = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("state folder") {
            let path = entry.expect("state entry").path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let bytes = std::fs::read(&path).expect("state file");
            let found = bytes
                .windows(SECRET.len())
                .any(|part| part == SECRET.as_bytes());
            assert!(!found, "{}", path.display());
            searched += 1;
        }
    }
    assert!(searched > 0, "no state file was searched");
}
