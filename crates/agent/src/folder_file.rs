use crate::prelude::*;
use crate::tool_refusal::ToolRefusal;
use cap_fs_ext::{DirExt, FollowSymlinks, MetadataExt, OpenOptionsFollowExt, OpenOptionsSyncExt};
use cap_std::fs::{Dir, File as OpenFile, OpenOptions as FileOptions, Permissions};
use cap_tempfile::TempFile;
use std::{ffi::OsStr, io::Write, path::Component};

pub(crate) struct FolderFile {
    pub(crate) parent: Dir,
    pub(crate) place: (u64, u64),
    pub(crate) content: String,
    pub(crate) permissions: Permissions,
}

impl FolderFile {
    pub(crate) fn open(folder: &Dir, path: &Path) -> Result<Self, ToolError> {
        let (parent, file) = open_file(folder, path).map_err(|_| ToolRefusal::FileUnavailable)?;
        let place = parent.dir_metadata().map_err(ToolError::failed)?;
        let permissions = file.metadata().map_err(ToolError::failed)?.permissions();
        let mut bytes = Vec::new();
        file.take(FILE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(ToolError::failed)?;
        if bytes.len() as u64 > FILE_LIMIT {
            return Err(ToolRefusal::FileTooLarge.into());
        }
        let content = String::from_utf8(bytes).map_err(|_| ToolRefusal::FileNotText)?;
        Ok(Self {
            parent,
            place: (place.dev(), place.ino()),
            content,
            permissions,
        })
    }
}

pub(crate) fn open_folder(path: &Path) -> io::Result<Dir> {
    let mut options = OpenOptions::new();
    options.read(true);
    keep_links_closed(&mut options);
    let folder = options.open(path)?;
    if !folder.metadata()?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    Ok(Dir::from_std_file(folder))
}

#[cfg(unix)]
fn keep_links_closed(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;

    options.custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW);
}

#[cfg(windows)]
fn keep_links_closed(options: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };

    options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
}

pub(crate) fn relative_path(path: &str) -> Option<PathBuf> {
    Path::new(path)
        .components()
        .filter(|component| *component != Component::CurDir)
        .map(|component| match component {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect()
}

pub(crate) fn open_inside(folder: &Dir, path: &Path) -> io::Result<Dir> {
    path.iter().try_fold(folder.try_clone()?, |inside, name| {
        inside.open_dir_nofollow(name)
    })
}

fn open_file(folder: &Dir, path: &Path) -> io::Result<(Dir, OpenFile)> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::ErrorKind::IsADirectory.into());
    };
    let parent = open_inside(folder, parent)?;
    let file = open_plain(&parent, name, FileOptions::new().read(true))?;
    Ok((parent, file))
}

pub(crate) fn open_plain(
    parent: &Dir,
    name: &OsStr,
    options: &mut FileOptions,
) -> io::Result<OpenFile> {
    let options = options.follow(FollowSymlinks::No).nonblock(true);
    let file = parent.open_with(name, options)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

pub(crate) fn write_beside<'d>(
    folder: &'d Dir,
    content: &str,
    permissions: &Permissions,
) -> io::Result<TempFile<'d>> {
    let mut file = TempFile::new(folder)?;
    file.as_file().set_permissions(permissions.clone())?;
    file.write_all(content.as_bytes())?;
    file.as_file().sync_all()?;
    Ok(file)
}

#[cfg(unix)]
pub(crate) fn sync_folder(folder: &Dir) -> io::Result<()> {
    folder.open(".")?.sync_all()
}

#[cfg(windows)]
pub(crate) fn sync_folder(_: &Dir) -> io::Result<()> {
    Ok(())
}
