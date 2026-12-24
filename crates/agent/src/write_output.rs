use crate::prelude::*;
use crate::task::WriteArgs;
use crate::task_settings::{WRITE_OUTPUT_DESCRIPTION, WRITE_OUTPUT_DONE};
use crate::tool_refusal::ToolRefusal;
use agent_harness::ToolFuture;
use std::io::Write;

pub(crate) struct Artifact {
    pub(crate) file: File,
    pub(crate) complete: bool,
}

pub(crate) struct WriteOutput {
    pub(crate) path: PathBuf,
    pub(crate) allowed: bool,
    pub(crate) artifact: Arc<Mutex<Option<Artifact>>>,
    pub(crate) cancellation: CancellationToken,
}

impl WriteOutput {
    fn write(&self, args: WriteArgs) -> Result<String, ToolError> {
        if !self.allowed {
            return Err(ToolRefusal::WriteNotAuthorized.into());
        }
        if args.content.len() as u64 > FILE_LIMIT {
            return Err(ToolRefusal::ArtifactTooLarge.into());
        }
        let mut artifact = self
            .artifact
            .lock()
            .map_err(|_| ToolRefusal::ArtifactState)?;
        if artifact.is_some() {
            return Err(ToolRefusal::ArtifactExists.into());
        }
        if self.cancellation.is_cancelled() {
            return Err(ToolRefusal::WriteCancelled.into());
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&self.path)
            .map_err(ToolError::failed)?;
        let artifact = artifact.insert(Artifact {
            file,
            complete: false,
        });
        artifact
            .file
            .write_all(args.content.as_bytes())
            .map_err(ToolError::failed)?;
        artifact.file.sync_all().map_err(ToolError::failed)?;
        artifact.complete = true;
        Ok(WRITE_OUTPUT_DONE.into())
    }
}

impl Tool for WriteOutput {
    fn spec(&self) -> ToolSpec {
        ToolSpec::typed::<WriteArgs>(WRITE_OUTPUT_TOOL, WRITE_OUTPUT_DESCRIPTION)
    }

    fn call(&self, args: serde_json::Value) -> ToolFuture<'_> {
        Box::pin(async move {
            let args = serde_json::from_value::<WriteArgs>(args)
                .map_err(|_| ToolRefusal::InvalidArguments)?;
            self.write(args).map(Into::into)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn refusal<T>(result: Result<T, ToolError>) -> Option<String> {
        result.err().map(|error| error.to_string())
    }

    #[tokio::test]
    async fn a_cancelled_writer_refuses_before_touching_files()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("output.txt");
        let cancellation = CancellationToken::new();
        let artifact = Arc::default();
        let writer = WriteOutput {
            path: path.clone(),
            allowed: true,
            artifact: Arc::clone(&artifact),
            cancellation: cancellation.clone(),
        };
        let content = json!({"content": "must not write"});
        let args = serde_json::from_value(content.clone())?;
        let busy = artifact.lock().map_err(|_| "artifact state")?;
        let late = std::thread::scope(|scope| {
            let waiting = scope.spawn(|| refusal(writer.write(args)));
            std::thread::sleep(Duration::from_millis(100));
            cancellation.cancel();
            drop(busy);
            waiting.join()
        });
        let refused = Some(ToolRefusal::WriteCancelled.to_string());
        assert_eq!(late.map_err(|_| "writer thread")?, refused);
        assert_eq!(refusal(writer.call(content).await), refused);
        assert!(!path.exists());
        Ok(())
    }
}
