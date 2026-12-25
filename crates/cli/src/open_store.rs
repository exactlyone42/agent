use crate::prelude::*;
use crate::settings::DATABASE_FILE;
use agent_platform_agent::{
    TaskFolder,
    single_link::single_link,
    store::{TaskSpec, TaskStore},
};
use std::path::PathBuf;

pub fn state_directory() -> Result<PathBuf, Message> {
    let directory = match std::env::var_os(STATE_DIR_ENV) {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        Some(_) => return Err(Message::StateDirEmpty),
        None => directories::ProjectDirs::from("", "", APP_NAME)
            .map(|dirs| dirs.data_local_dir().to_path_buf())
            .ok_or(Message::NoUserDataDir)?,
    };
    if !directory.is_absolute() {
        return Err(Message::StateDirNotAbsolute);
    }
    Ok(directory)
}

pub fn open_task_folder(spec: &TaskSpec) -> Result<Option<TaskFolder>, Message> {
    let Some(folder) = &spec.task.folder else {
        return Ok(None);
    };
    TaskFolder::open(folder, &state_directory()?, &spec.task_file)
        .map(Some)
        .map_err(|_| Message::FolderRejected(folder.clone()))
}

pub fn check_output(spec: &TaskSpec) -> Result<(), Message> {
    let Some(output) = &spec.task.output else {
        return Ok(());
    };
    let state = state_directory()?
        .canonicalize()
        .map_err(|_| Message::StateDirMissing)?;
    let folder = output
        .ancestors()
        .skip(1)
        .find_map(|path| path.canonicalize().ok());
    if folder.is_some_and(|folder| folder.starts_with(state)) {
        return Err(Message::OutputRejected(output.clone()));
    }
    Ok(())
}

pub fn state_folder(access: StoreAccess) -> Result<PathBuf, Message> {
    let directory = state_directory()?;
    if access == StoreAccess::Create {
        crate::state_dir::create_directory(&directory)
            .map_err(|_| Message::StateDirCreateFailed)?;
    }
    let metadata = std::fs::symlink_metadata(&directory).map_err(|_| Message::StateDirMissing)?;
    if !metadata.is_dir() {
        return Err(Message::StateDirNotPlain);
    }
    if !crate::state_dir::is_private(&metadata) {
        return Err(Message::StateDirTooOpen);
    }
    Ok(directory)
}

pub fn has_no_database() -> Result<bool, Message> {
    let path = state_folder(StoreAccess::Read)?.join(DATABASE_FILE);
    Ok(std::fs::symlink_metadata(path)
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound))
}

pub fn open_store(access: StoreAccess) -> Result<TaskStore, Message> {
    let create = access == StoreAccess::Create;
    let path = state_folder(access)?.join(DATABASE_FILE);
    match std::fs::symlink_metadata(&path) {
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err(Message::DatabaseNotPlain);
            }
            if !single_link(&metadata) {
                return Err(Message::DatabaseHardLink);
            }
        }
        Err(error) if create && error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(Message::DatabaseUnreadable),
    }
    match access {
        StoreAccess::Create => TaskStore::open(&path),
        StoreAccess::Read => TaskStore::read(&path),
        StoreAccess::Write => TaskStore::write(&path),
    }
    .map_err(Message::from)
}
