use crate::keep_open::keep_open;
use crate::running::Running;
use std::io::{PipeReader, PipeWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub struct SyncPipes {
    notify_read: PipeReader,
    notify_write: PipeWriter,
    release_read: PipeReader,
    release_write: PipeWriter,
}

impl SyncPipes {
    pub fn attach(command: &mut Command, library: &Path, artifact: &Path) -> Self {
        let pipes = Self::connect(command, library);
        let release = pipes.release_read.as_raw_fd();
        command
            .env("AGENT_TEST_BLOCK_SYNC", artifact)
            .env("AGENT_TEST_SYNC_NOTIFY", pipes.notify_number())
            .env("AGENT_TEST_SYNC_RELEASE", release.to_string());
        pipes
    }

    pub fn attach_open(command: &mut Command, library: &Path, path: &Path) -> Self {
        let pipes = Self::connect(command, library);
        command
            .env("AGENT_TEST_BLOCK_INPUT", path)
            .env("AGENT_TEST_BLOCK_NOTIFY_FD", pipes.notify_number());
        pipes
    }

    fn connect(command: &mut Command, library: &Path) -> Self {
        let (notify_read, notify_write) = std::io::pipe().expect("notify pipe");
        let (release_read, release_write) = std::io::pipe().expect("release pipe");
        let kept = vec![notify_write.as_raw_fd(), release_read.as_raw_fd()];
        keep_open(command, kept);
        command.env("LD_PRELOAD", library);
        Self {
            notify_read,
            notify_write,
            release_read,
            release_write,
        }
    }

    fn notify_number(&self) -> String {
        self.notify_write.as_raw_fd().to_string()
    }

    pub fn reached(&mut self, running: &mut Running) -> bool {
        if !running.wait_readable(self.notify_read.as_raw_fd(), Duration::from_secs(5)) {
            return false;
        }
        let mut byte = [0u8; 1];
        self.notify_read.read_exact(&mut byte).is_ok() && byte == *b"1"
    }

    pub fn release(&mut self) {
        self.release_write.write_all(b"1").expect("release sync");
    }
}
