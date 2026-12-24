use crate::prelude::*;
use crate::task::ReadArgs;
use crate::task_settings::READ_INPUT_DESCRIPTION;
use crate::tool_refusal::ToolRefusal;
use agent_harness::ToolFuture;

pub(crate) struct ReadInput(
    pub(crate) Arc<Mutex<Option<File>>>,
    pub(crate) CancellationToken,
);

impl ReadInput {
    fn read(&self) -> Result<String, ToolError> {
        if self.1.is_cancelled() {
            return Err(ToolRefusal::ReadCancelled.into());
        }
        let mut guard = self.0.lock().map_err(|_| ToolRefusal::SourceState)?;
        let file = guard.as_mut().ok_or(ToolRefusal::ReadNotAuthorized)?;
        file.seek(SeekFrom::Start(0)).map_err(ToolError::failed)?;
        let mut content = String::new();
        file.take(FILE_LIMIT + 1)
            .read_to_string(&mut content)
            .map_err(ToolError::failed)?;
        if content.len() as u64 > FILE_LIMIT {
            return Err(ToolRefusal::SourceTooLarge.into());
        }
        Ok(content)
    }
}

impl Tool for ReadInput {
    fn spec(&self) -> ToolSpec {
        ToolSpec::typed::<ReadArgs>(READ_INPUT_TOOL, READ_INPUT_DESCRIPTION)
    }

    fn call(&self, args: serde_json::Value) -> ToolFuture<'_> {
        Box::pin(async move {
            serde_json::from_value::<ReadArgs>(args).map_err(|_| ToolRefusal::InvalidArguments)?;
            self.read()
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
        let reader = ReadInput(Arc::default(), cancellation);
        let refused = reader
            .call(json!({}))
            .await
            .map_err(|error| error.to_string());
        assert_eq!(refused, Err(ToolRefusal::ReadCancelled.to_string()));
    }
}
