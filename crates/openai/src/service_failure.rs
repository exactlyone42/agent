use crate::model_failures::SERVICE_STATUS;
use crate::wire_keys::ERROR_CODE_POINTER;
use agent_harness::{ModelError, ModelFailure};
use reqwest::{Response, StatusCode, header::RETRY_AFTER};
use serde_json::Value;
use std::time::{Duration, SystemTime};

const QUOTA_CODES: [&str; 3] = ["insufficient_quota", "quota_exceeded", "quota_deferred"];

pub(crate) async fn service_failure(response: Response) -> ModelError {
    let status = response.status();
    let retry_after = retry_after(&response);
    let failure = match status {
        StatusCode::TOO_MANY_REQUESTS if is_out_of_quota(response).await => {
            ModelFailure::OutOfQuota
        }
        StatusCode::TOO_MANY_REQUESTS => ModelFailure::Unavailable,
        status if status.is_server_error() => ModelFailure::Unavailable,
        _ => ModelFailure::Refused,
    };
    ModelError {
        retry_after,
        ..ModelError::new(failure, &format!("{SERVICE_STATUS} {status}"))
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

async fn is_out_of_quota(response: Response) -> bool {
    let Ok(body) = response.json::<Value>().await else {
        return false;
    };
    body.pointer(ERROR_CODE_POINTER)
        .and_then(Value::as_str)
        .is_some_and(|code| QUOTA_CODES.contains(&code))
}
