use crate::folder_file::relative_path;
use crate::prelude::*;
use crate::task::ReadFileArgs;
use crate::task_folder::TaskFolder;
use crate::task_settings::{READ_FILE_DESCRIPTION, READ_FILE_TOOL};
use crate::text_page::text_page;
use crate::tool_refusal::ToolRefusal;
use agent_harness::ToolFuture;

pub(crate) struct ReadFile {
    pub(crate) folder: Arc<TaskFolder>,
    pub(crate) page_bytes: usize,
    pub(crate) cancellation: CancellationToken,
}

impl ReadFile {
    fn read(&self, args: ReadFileArgs) -> Result<ToolOutput, ToolError> {
        if self.cancellation.is_cancelled() {
            return Err(ToolRefusal::ReadCancelled.into());
        }
        let path = relative_path(&args.path).ok_or(ToolRefusal::InvalidArguments)?;
        let content = self.folder.file(&path)?.content;
        let offset = args.offset.unwrap_or_default();
        let page =
            text_page(&content, offset, self.page_bytes).ok_or(ToolRefusal::OffsetOutside)?;
        let hash = digest(&content);
        self.folder.remember(path, hash.clone())?;
        Ok(ToolOutput {
            content: page,
            source_hash: Some(hash),
        })
    }
}

impl Tool for ReadFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec::typed::<ReadFileArgs>(READ_FILE_TOOL, READ_FILE_DESCRIPTION)
    }

    fn call(&self, args: serde_json::Value) -> ToolFuture<'_> {
        Box::pin(async move {
            let args = serde_json::from_value(args).map_err(|_| ToolRefusal::InvalidArguments)?;
            self.read(args)
        })
    }
}
