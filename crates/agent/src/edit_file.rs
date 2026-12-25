use crate::folder_file::{FolderFile, open_plain, relative_path, sync_folder, write_beside};
use crate::prelude::*;
use crate::task::EditArgs;
use crate::task_folder::TaskFolder;
use crate::task_settings::{
    EDIT_FILE_DESCRIPTION, EDIT_FILE_DONE, EDIT_FILE_NOT_DURABLE, EDIT_FILE_TOOL,
};
use crate::tool_refusal::ToolRefusal;
use agent_harness::ToolFuture;
use cap_std::fs::OpenOptions as FileOptions;
use std::ffi::OsStr;

pub(crate) struct EditFile {
    pub(crate) folder: Arc<TaskFolder>,
    pub(crate) cancellation: CancellationToken,
}

impl EditFile {
    fn edit(&self, args: &EditArgs) -> Result<ToolOutput, ToolError> {
        let path = relative_path(&args.path).ok_or(ToolRefusal::InvalidArguments)?;
        let file = self.unchanged_file(&path)?;
        let content = args
            .apply(&file.content)
            .ok_or(ToolRefusal::TextNotUnique)?;
        if content.len() as u64 > FILE_LIMIT {
            return Err(ToolRefusal::FileTooLarge.into());
        }
        let name = path.file_name().ok_or(ToolRefusal::FileUnavailable)?;
        open_plain(
            &file.parent,
            name,
            FileOptions::new().read(true).write(true),
        )
        .map_err(|_| ToolRefusal::FileReadOnly)?;
        self.replace(&path, name, &file, &content)?;
        let hash = digest(&content);
        self.folder.remember(path, hash.clone())?;
        Ok(ToolOutput {
            content: EDIT_FILE_DONE.into(),
            source_hash: Some(hash),
        })
    }

    fn unchanged_file(&self, path: &Path) -> Result<FolderFile, ToolError> {
        if self.cancellation.is_cancelled() {
            return Err(ToolRefusal::WriteCancelled.into());
        }
        let file = self.folder.file(path)?;
        let known = self
            .folder
            .known_hash(path)?
            .ok_or(ToolRefusal::FileNotRead)?;
        if known != digest(&file.content) {
            return Err(ToolRefusal::FileChanged.into());
        }
        Ok(file)
    }

    fn replace(
        &self,
        path: &Path,
        name: &OsStr,
        file: &FolderFile,
        content: &str,
    ) -> Result<(), ToolError> {
        let not_saved = |error| ToolError::from(ToolRefusal::FileNotSaved(error));
        self.folder.keep_original(file).map_err(not_saved)?;
        let replacement =
            write_beside(&file.parent, content, &file.permissions).map_err(not_saved)?;
        let current = self.unchanged_file(path)?;
        if current.place != file.place || current.permissions != file.permissions {
            return Err(ToolRefusal::FileChanged.into());
        }
        replacement.replace(name).map_err(not_saved)?;
        sync_folder(&file.parent).map_err(|_| ToolError::Unconfirmed(EDIT_FILE_NOT_DURABLE.into()))
    }
}

impl Tool for EditFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec::typed::<EditArgs>(EDIT_FILE_TOOL, EDIT_FILE_DESCRIPTION)
    }

    fn call(&self, args: serde_json::Value) -> ToolFuture<'_> {
        Box::pin(async move {
            let args = serde_json::from_value(args).map_err(|_| ToolRefusal::InvalidArguments)?;
            self.edit(&args)
        })
    }
}
