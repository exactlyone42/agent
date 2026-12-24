use crate::case::Case;
use crate::fake_server::FakeServer;
use crate::open_database::open_database;
use crate::output_only_task::output_only_task;
use serde_json::Value;
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::process::Stdio;
use std::sync::mpsc::channel;
use std::thread::spawn;
use std::time::Duration;

fn full_pipe() -> (PipeReader, PipeWriter) {
    let (reader, mut writer) = std::io::pipe().expect("pipe");
    let size = unsafe { libc::fcntl(writer.as_raw_fd(), libc::F_GETPIPE_SZ) };
    let size = usize::try_from(size).expect("pipe size");
    writer.write_all(&vec![b'\n'; size]).expect("fill pipe");
    (reader, writer)
}

fn stored(case: &Case, column: &str) -> String {
    open_database(&case.database())
        .query_row(&format!("SELECT {column} FROM tasks"), [], |row| row.get(0))
        .expect("stored task")
}

#[test]
fn the_task_id_arrives_while_nobody_reads_stderr() {
    let case = Case::new();
    let server = FakeServer::start(|_, _, _| {});
    let task = output_only_task(&case, &server);
    let (_unread, stderr) = full_pipe();
    let mut child = case
        .cli(&["run", task.to_str().expect("task path")])
        .stdout(Stdio::piped())
        .stderr(stderr)
        .spawn()
        .expect("start agent-platform");
    let stdout = child.stdout.take().expect("stdout pipe");
    let (sender, first_line) = channel();
    let reader = spawn(move || {
        let line = BufReader::new(stdout).lines().next();
        sender.send(line.and_then(Result::ok)).ok();
    });
    let line = first_line.recv_timeout(Duration::from_secs(5));
    child.kill().expect("stop agent-platform");
    child.wait().expect("wait for agent-platform");
    reader.join().expect("reader");
    let line = line.ok().flatten().expect("first line");
    let started: Value = serde_json::from_str(&line).expect("json line");
    assert_eq!(started["task_id"], stored(&case, "task_id"));
}

#[test]
fn a_lost_first_line_stays_an_error_after_the_pipe_recovers() {
    let case = Case::new();
    let server = FakeServer::start(|_, _, _| {});
    let task = output_only_task(&case, &server);
    let (mut unread, stdout) = full_pipe();
    unsafe { libc::fcntl(stdout.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    let mut child = case
        .cli(&["run", task.to_str().expect("task path")])
        .stdout(stdout)
        .stderr(Stdio::piped())
        .spawn()
        .expect("start agent-platform");
    let mut stderr = BufReader::new(child.stderr.take().expect("stderr pipe"));
    stderr.read_line(&mut String::new()).expect("first notice");
    unread.read_to_string(&mut String::new()).expect("drain");
    let status = child.wait().expect("wait for agent-platform");
    assert_eq!(status.code(), Some(1));
    assert!(server.requests().is_empty());
    assert_eq!(stored(&case, "recorded_state"), "cancelled");
}
