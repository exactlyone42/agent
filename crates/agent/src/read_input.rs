use crate::prelude::*;
use crate::task::ReadArgs;
use crate::task_settings::READ_INPUT_DESCRIPTION;
use crate::text_page::text_page;
use crate::tool_refusal::ToolRefusal;
use agent_harness::ToolFuture;

pub(crate) struct ReadInput {
    pub(crate) source: Mutex<Option<File>>,
    pub(crate) page_bytes: usize,
    pub(crate) cancellation: CancellationToken,
}

impl ReadInput {
    fn read(&self, offset: usize) -> Result<ToolOutput, ToolError> {
        if self.cancellation.is_cancelled() {
            return Err(ToolRefusal::ReadCancelled.into());
        }
        let mut guard = self.source.lock().map_err(|_| ToolRefusal::SourceState)?;
        let file = guard.as_mut().ok_or(ToolRefusal::ReadNotAuthorized)?;
        file.seek(SeekFrom::Start(0)).map_err(ToolError::failed)?;
        let mut content = String::new();
        file.take(FILE_LIMIT + 1)
            .read_to_string(&mut content)
            .map_err(ToolError::failed)?;
        if content.len() as u64 > FILE_LIMIT {
            return Err(ToolRefusal::SourceTooLarge.into());
        }
        let page =
            text_page(&content, offset, self.page_bytes).ok_or(ToolRefusal::OffsetOutside)?;
        Ok(ToolOutput {
            content: page,
            source_hash: Some(digest(&content)),
        })
    }
}

impl Tool for ReadInput {
    fn spec(&self) -> ToolSpec {
        ToolSpec::typed::<ReadArgs>(READ_INPUT_TOOL, READ_INPUT_DESCRIPTION)
    }

    fn call(&self, args: serde_json::Value) -> ToolFuture<'_> {
        Box::pin(async move {
            let args = serde_json::from_value::<ReadArgs>(args)
                .map_err(|_| ToolRefusal::InvalidArguments)?;
            self.read(args.offset.unwrap_or_default())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn a_cancelled_reader_refuses() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let reader = ReadInput {
            source: Mutex::default(),
            page_bytes: 1,
            cancellation,
        };
        let refused = reader
            .call(json!({}))
            .await
            .map_err(|error| error.to_string());
        assert_eq!(refused, Err(ToolRefusal::ReadCancelled.to_string()));
    }
}
