use crate::folder_file::relative_path;
use crate::prelude::*;
use crate::task::ListArgs;
use crate::task_folder::TaskFolder;
use crate::task_settings::{LIST_FILES_DESCRIPTION, LIST_FILES_TOOL};
use crate::text_page::text_page;
use crate::tool_refusal::ToolRefusal;
use agent_harness::ToolFuture;
use cap_std::fs::DirEntry;

pub(crate) struct ListFiles {
    pub(crate) folder: Arc<TaskFolder>,
    pub(crate) page_bytes: usize,
    pub(crate) cancellation: CancellationToken,
}

impl ListFiles {
    fn list(&self, args: ListArgs) -> Result<ToolOutput, ToolError> {
        if self.cancellation.is_cancelled() {
            return Err(ToolRefusal::ReadCancelled.into());
        }
        let path = relative_path(&args.path).ok_or(ToolRefusal::InvalidArguments)?;
        let prefix = path
            .iter()
            .map(|name| format!("{}/", name.display()))
            .collect::<String>();
        let entries = self
            .folder
            .inside(&path)
            .and_then(|folder| folder.entries()?.collect::<io::Result<Vec<_>>>())
            .map_err(|_| ToolRefusal::FolderUnavailable)?;
        let mut lines: Vec<_> = entries.iter().filter_map(listed_name).collect();
        lines.sort();
        let left_out = entries.len() - lines.len();
        let mut listing: Vec<_> = lines.iter().map(|name| format!("{prefix}{name}")).collect();
        if left_out > 0 {
            listing.push(format!("[{left_out} more not listed: links, special files, or names that are not plain text]"));
        }
        let page = text_page(
            &listing.join("\n"),
            args.offset.unwrap_or_default(),
            self.page_bytes,
        )
        .ok_or(ToolRefusal::OffsetOutside)?;
        Ok(page.into())
    }
}

fn listed_name(entry: &DirEntry) -> Option<String> {
    let kind = entry.file_type().ok()?;
    let name = entry.file_name().into_string().ok()?;
    if name.contains(char::is_control) {
        return None;
    }
    if kind.is_dir() {
        return Some(name + "/");
    }
    kind.is_file().then_some(name)
}

impl Tool for ListFiles {
    fn spec(&self) -> ToolSpec {
        ToolSpec::typed::<ListArgs>(LIST_FILES_TOOL, LIST_FILES_DESCRIPTION)
    }

    fn call(&self, args: serde_json::Value) -> ToolFuture<'_> {
        Box::pin(async move {
            let args = serde_json::from_value(args).map_err(|_| ToolRefusal::InvalidArguments)?;
            self.list(args)
        })
    }
}
