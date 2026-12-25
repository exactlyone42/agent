use crate::prelude::*;
use crate::{ModelError, ModelFailure, ModelReply};

const CANCELLED: &str = "the model call was cancelled";

pub(crate) async fn ask_model(
    model: &impl Model,
    messages: &[Message],
    specs: &[ToolSpec],
    cancel: &CancellationToken,
) -> Result<ModelReply, ModelError> {
    let cancelled = || Err(ModelError::new(ModelFailure::Cancelled, CANCELLED));
    if cancel.is_cancelled() {
        return cancelled();
    }
    tokio::select! {
        biased;
        _ = cancel.cancelled() => cancelled(),
        reply = model.complete(messages, specs) => reply,
    }
}
