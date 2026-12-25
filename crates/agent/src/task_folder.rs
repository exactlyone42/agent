use crate::folder_file::{FolderFile, open_folder, open_inside, sync_folder, write_beside};
use crate::prelude::*;
use crate::store::sqlite_settings::ORIGINALS_DIRECTORY;
use crate::tool_refusal::ToolRefusal;
use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use std::collections::HashMap;

pub struct TaskFolder {
    path: PathBuf,
    folder: Dir,
    state: PathBuf,
    known: Mutex<HashMap<PathBuf, String>>,
}

impl TaskFolder {
    pub fn open(path: &Path, state: &Path, task_file: &Path) -> io::Result<Self> {
        let folder = open_folder(path)?;
        let real = path.canonicalize()?;
        let real_state = state.canonicalize()?;
        if real.starts_with(&real_state)
            || real_state.starts_with(&real)
            || task_file.canonicalize()?.starts_with(&real)
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            path: path.into(),
            folder,
            state: state.into(),
            known: Mutex::default(),
        })
    }

    pub(crate) fn file(&self, path: &Path) -> Result<FolderFile, ToolError> {
        FolderFile::open(&self.folder, path)
    }

    pub(crate) fn inside(&self, path: &Path) -> io::Result<Dir> {
        open_inside(&self.folder, path)
    }

    pub(crate) fn known_hash(&self, path: &Path) -> Result<Option<String>, ToolRefusal> {
        let known = self.known.lock().map_err(|_| ToolRefusal::SourceState)?;
        Ok(known.get(path).cloned())
    }

    pub(crate) fn remember(&self, path: PathBuf, hash: String) -> Result<(), ToolRefusal> {
        let mut known = self.known.lock().map_err(|_| ToolRefusal::SourceState)?;
        known.insert(path, hash);
        Ok(())
    }

    pub(crate) fn recall(&self, path: &Path, hash: &str) -> bool {
        let Ok(relative) = path.strip_prefix(&self.path) else {
            return false;
        };
        let unchanged = self
            .file(relative)
            .is_ok_and(|file| digest(&file.content) == hash);
        unchanged && self.remember(relative.into(), hash.into()).is_ok()
    }

    pub(crate) fn keep_original(&self, file: &FolderFile) -> io::Result<()> {
        let state = open_folder(&self.state)?;
        match state.create_dir(ORIGINALS_DIRECTORY) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => sync_folder(&state)?,
        }
        let originals = state.open_dir_nofollow(ORIGINALS_DIRECTORY)?;
        write_beside(&originals, &file.content, &file.permissions)?
            .replace(digest(&file.content))?;
        sync_folder(&originals)
    }
}
