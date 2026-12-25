use crate::prelude::*;
use crate::{
    file_check::{input::open_checked, verification::open_unchanged},
    file_task::Progress,
    store::{approvals::TaskSpec, file_reads::FileRead, written_file::WrittenFile},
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
    pub fn into_progress(self) -> Result<Progress, PathBuf> {
        let workspace = &self.spec.workspace;
        if !symlink_metadata(workspace).is_ok_and(|metadata| metadata.is_dir()) {
            return Err(workspace.clone());
        }
        if let Some(read) = self.reads.into_iter().find(is_changed) {
            return Err(read.path.into());
        }
        let artifact = self.written.map(unchanged_artifact).transpose()?.flatten();
        Ok(Progress {
            messages: self.messages,
            artifact,
        })
    }
}

fn is_changed(read: &FileRead) -> bool {
    current_hash(Path::new(&read.path)).as_ref() != Some(&read.content_hash)
}

fn current_hash(path: &Path) -> Option<String> {
    let mut content = String::new();
    let mut file = open_checked(path, FILE_LIMIT).ok()?;
    file.read_to_string(&mut content).ok()?;
    Some(digest(&content))
}

fn unchanged_artifact(written: WrittenFile) -> Result<Option<File>, PathBuf> {
    let path = PathBuf::from(written.path);
    match written.confirmed_content {
        Some(content) => open_unchanged(&path, &content).map(Some).ok_or(path),
        None if symlink_metadata(&path).is_ok() => Err(path),
        None => Ok(None),
    }
}
