use serde_json::Value;
use std::process::ExitStatus;

pub struct Outcome {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    pub fn code(&self) -> Option<i32> {
        self.status.code()
    }

    pub fn lines(&self) -> Vec<Value> {
        self.stdout
            .lines()
            .map(|line| serde_json::from_str(line).expect("json line"))
            .collect()
    }

    pub fn json(&self) -> Value {
        let mut lines = self.lines();
        let last = lines.pop().expect("one json line");
        assert!(lines.len() <= 1, "{}", self.stdout);
        assert!(lines.iter().all(|line| line["state"] == "running"));
        last
    }

    pub fn started(&self) -> Value {
        self.lines().swap_remove(0)
    }

    pub fn error_code(&self) -> String {
        self.json()["error_code"]
            .as_str()
            .expect("error code")
            .to_string()
    }

    #[cfg(unix)]
    pub fn signal(&self) -> Option<i32> {
        use std::os::unix::process::ExitStatusExt;
        self.status.signal()
    }
}
