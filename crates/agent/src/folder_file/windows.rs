use crate::prelude::*;
use cap_std::fs::Dir;
use std::os::windows::fs::OpenOptionsExt;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
};

pub(super) fn keep_links_closed(options: &mut OpenOptions) {
    options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
}

pub(crate) fn sync_folder(_: &Dir) -> io::Result<()> {
    Ok(())
}
