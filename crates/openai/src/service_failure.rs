use crate::model_failures::SERVICE_STATUS;
use crate::wire_keys::ERROR_CODE_POINTER;
use agent_harness::{ModelError, ModelFailure};
use reqwest::{Response, StatusCode, header::RETRY_AFTER};
use serde_json::Value;
use std::time::{Duration, SystemTime};

const QUOTA_CODES: [&str; 3] = ["insufficient_quota", "quota_exceeded", "quota_deferred"];
const MAX_CODE_BYTES: usize = 64;
const MAX_BODY_BYTES: usize = 16 * 1024;

pub(crate) async fn service_failure(response: Response) -> ModelError {
    let status = response.status();
    let retry_after = retry_after(&response);
    let code = short_code(response).await.unwrap_or_default();
    let failure = match status {
        StatusCode::UNAUTHORIZED => ModelFailure::KeyRejected,
        StatusCode::TOO_MANY_REQUESTS if QUOTA_CODES.contains(&code.as_str()) => {
            ModelFailure::OutOfQuota
        }
        StatusCode::TOO_MANY_REQUESTS | StatusCode::REQUEST_TIMEOUT => ModelFailure::Unavailable,
        status if status.is_server_error() => ModelFailure::Unavailable,
        _ => ModelFailure::Refused,
    };
    let mut message = format!("{SERVICE_STATUS} {status}");
    if !code.is_empty() {
        message = format!("{message}: {code}");
    }
    ModelError {
        retry_after,
        ..ModelError::new(failure, &message)
    }
}

fn retry_after(response: &Response) -> Option<Duration> {
    let wait = response.headers().get(RETRY_AFTER)?.to_str().ok()?;
    if let Ok(seconds) = wait.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let until = httpdate::parse_http_date(wait).ok()?;
    Some(until.duration_since(SystemTime::now()).unwrap_or_default())
}

async fn short_code(mut response: Response) -> Option<String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_BODY_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let body: Value = serde_json::from_slice(&bytes).ok()?;
    let code = body.pointer(ERROR_CODE_POINTER)?.as_str()?;
    let short = code.len() <= MAX_CODE_BYTES
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    short.then(|| code.to_owned())
}
