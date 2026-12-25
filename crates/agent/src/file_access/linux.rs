use crate::prelude::*;
use cap_std::fs::File as OpenFile;
use rustix::fs::{XattrFlags, fgetxattr, fremovexattr, fsetxattr};
use rustix::io::Errno;

const NAME: &str = "system.posix_acl_access";
const RULES_LIMIT: usize = 65_536;

pub(super) fn read(file: &OpenFile) -> io::Result<Option<Vec<u8>>> {
    let mut rules = vec![0; RULES_LIMIT];
    match fgetxattr(file, NAME, &mut rules) {
        Ok(length) => rules.truncate(length),
        Err(Errno::NODATA | Errno::OPNOTSUPP) => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    Ok(Some(rules))
}

pub(super) fn give(rules: Option<&[u8]>, file: &OpenFile) -> io::Result<()> {
    if let Some(rules) = rules {
        return Ok(fsetxattr(file, NAME, rules, XattrFlags::empty())?);
    }
    match fremovexattr(file, NAME) {
        Ok(()) | Err(Errno::NODATA | Errno::OPNOTSUPP) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
