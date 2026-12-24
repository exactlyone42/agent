use crate::prelude::*;
use crate::{
    file_check::{input::read_text, verification::open_unchanged},
    file_task::Progress,
    store::{approvals::TaskSpec, file_reads::FileRead, written_file::WrittenFile},
    task_folder::TaskFolder,
};
use std::fs::symlink_metadata;

pub struct InterruptedTask {
    pub spec: TaskSpec,
    pub generation: i64,
    pub(crate) messages: Vec<Message>,
    pub(crate) reads: Vec<FileRead>,
    pub(crate) written: Option<WrittenFile>,
}

impl InterruptedTask {
    pub fn into_progress(self, folder: Option<TaskFolder>) -> Result<Progress, PathBuf> {
        let workspace = &self.spec.workspace;
        if !symlink_metadata(workspace).is_ok_and(|metadata| metadata.is_dir()) {
            return Err(workspace.clone());
        }
        let input = self.spec.task.input.as_deref();
        let changed = |read: &&FileRead| !is_unchanged(read, input, folder.as_ref());
        if let Some(read) = self.reads.iter().find(changed) {
            return Err(read.path.clone().into());
        }
        let artifact = self.written.map(unchanged_artifact).transpose()?.flatten();
        Ok(Progress {
            messages: self.messages,
            artifact,
            folder,
        })
    }
}

fn is_unchanged(read: &FileRead, input: Option<&Path>, folder: Option<&TaskFolder>) -> bool {
    let path = Path::new(&read.path);
    if input == Some(path) {
        return read_text(path).is_some_and(|text| digest(&text) == read.content_hash);
    }
    folder.is_some_and(|folder| folder.recall(path, &read.content_hash))
}

fn unchanged_artifact(written: WrittenFile) -> Result<Option<File>, PathBuf> {
    let path = PathBuf::from(written.path);
    match written.confirmed_content {
        Some(content) => open_unchanged(&path, &content).map(Some).ok_or(path),
        None if symlink_metadata(&path).is_ok() => Err(path),
        None => Ok(None),
    }
}
