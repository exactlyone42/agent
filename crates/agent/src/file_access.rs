use crate::prelude::*;
use cap_std::fs::{File as OpenFile, Permissions};

#[cfg(target_os = "linux")]
#[path = "file_access/linux.rs"]
mod rules;

#[derive(PartialEq, Eq)]
pub(crate) struct FileAccess {
    permissions: Permissions,
    #[cfg(unix)]
    owner: (u32, u32),
    #[cfg(target_os = "linux")]
    rules: Option<Vec<u8>>,
}

impl FileAccess {
    pub(crate) fn of(file: &OpenFile) -> io::Result<Self> {
        let details = file.metadata()?;
        Ok(Self {
            #[cfg(unix)]
            owner: {
                use cap_std::fs::MetadataExt;
                (details.uid(), details.gid())
            },
            #[cfg(target_os = "linux")]
            rules: rules::read(file)?,
            permissions: details.permissions(),
        })
    }

    pub(crate) fn give(&self, file: &OpenFile) -> io::Result<()> {
        #[cfg(unix)]
        std::os::unix::fs::fchown(file, Some(self.owner.0), Some(self.owner.1))?;
        #[cfg(target_os = "linux")]
        rules::give(self.rules.as_deref(), file)?;
        file.set_permissions(self.without_owner_rights())
    }

    fn without_owner_rights(&self) -> Permissions {
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            Permissions::from_mode(self.permissions.mode() & 0o777)
        }
        #[cfg(not(unix))]
        self.permissions.clone()
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use cap_std::fs::{MetadataExt, PermissionsExt};

    #[test]
    fn the_right_to_run_as_the_owner_is_never_passed_on() -> io::Result<()> {
        let program = OpenFile::from_std(tempfile::tempfile()?);
        program.set_permissions(Permissions::from_mode(0o6754))?;
        let replacement = OpenFile::from_std(tempfile::tempfile()?);
        FileAccess::of(&program)?.give(&replacement)?;
        assert_eq!(program.metadata()?.mode() & 0o7777, 0o6754);
        assert_eq!(replacement.metadata()?.mode() & 0o7777, 0o754);
        Ok(())
    }

    #[test]
    fn a_file_of_another_owner_is_never_taken_over() -> io::Result<()> {
        let others = FileAccess::of(&OpenFile::from_std(File::open("/")?))?;
        let own = OpenFile::from_std(tempfile::tempfile()?);
        let given = others.give(&own).map_err(|error| error.kind());
        let is_root = own.metadata()?.uid() == 0;
        assert_eq!(given == Err(io::ErrorKind::PermissionDenied), !is_root);
        Ok(())
    }
}
