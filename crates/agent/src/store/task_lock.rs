use crate::prelude::*;
use crate::store::sqlite_settings::LOCK_DIRECTORY;
use std::fs::{TryLockError, create_dir_all, symlink_metadata};

pub(crate) struct TaskLocks {
    directory: PathBuf,
    held: Vec<File>,
}

impl TaskLocks {
    pub(crate) fn beside(database: &Path) -> Self {
        Self {
            directory: database.with_file_name(LOCK_DIRECTORY),
            held: Vec::new(),
        }
    }

    pub(crate) fn hold(&mut self, task_id: &str) -> Result<(), StoreError> {
        create_dir_all(&self.directory).map_err(StoreError::Lock)?;
        let metadata = symlink_metadata(&self.directory).map_err(StoreError::Lock)?;
        if !metadata.is_dir() {
            return Err(StoreError::Lock(io::ErrorKind::NotADirectory.into()));
        }
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path(task_id))
            .map_err(StoreError::Lock)?;
        match file.try_lock() {
            Ok(()) => self.held.push(file),
            Err(TryLockError::WouldBlock) => return Err(StoreError::Busy),
            Err(TryLockError::Error(error)) => return Err(StoreError::Lock(error)),
        }
        Ok(())
    }

    pub(crate) fn is_held(&self, task_id: &str) -> Result<bool, StoreError> {
        let file = match File::open(self.path(task_id)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(StoreError::Lock(error)),
        };
        match file.try_lock_shared() {
            Ok(()) => Ok(false),
            Err(TryLockError::WouldBlock) => Ok(true),
            Err(TryLockError::Error(error)) => Err(StoreError::Lock(error)),
        }
    }

    fn path(&self, task_id: &str) -> PathBuf {
        self.directory.join(format!("{task_id}.lock"))
    }
}

impl TaskStore {
    pub fn lock_task(&mut self, task_id: &str) -> Result<(), StoreError> {
        self.record(task_id)?;
        self.locks.hold(task_id)
    }
}
