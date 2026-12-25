use crate::prelude::*;
use cap_std::fs::Dir;
use std::os::unix::fs::OpenOptionsExt;

pub(super) fn keep_links_closed(options: &mut OpenOptions) {
    options.custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW);
}

pub(crate) fn sync_folder(folder: &Dir) -> io::Result<()> {
    folder.open(".")?.sync_all()
}
