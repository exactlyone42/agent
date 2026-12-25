mod call_order;
mod model_failures;
mod service_failure;
mod wire_keys;

use agent_harness::{Message, Model, ModelReply, ToolCall, ToolSpec, Usage};
pub use agent_harness::{ModelError, ModelFailure};
use call_order::results_follow_calls;
use model_failures::{
    CALLS_NOT_ANSWERED, CLIENT_UNAVAILABLE, REPLY_CUT_SHORT, REPLY_NOT_JSON, REPLY_SHAPE,
    SERVICE_UNREACHABLE,
};
use service_failure::service_failure;
use wire_keys::{
    ARGUMENTS, CALL_ARGUMENTS_POINTER, CALL_NAME_POINTER, CHAT_COMPLETIONS_PATH, CONTENT, DATA,
    DESCRIPTION, EMPTY_ARGUMENTS, FIRST_CHOICE_MESSAGE, FUNCTION, ID, INPUT_TOKENS_POINTER,
    MESSAGES, MODEL, MODELS_PATH, NAME, OUTPUT_TOKENS_POINTER, PARALLEL_TOOL_CALLS, PARAMETERS,
    ROLE, ROLE_ASSISTANT, ROLE_TOOL, ROLE_USER, STREAM, TOOL_CALL_ID, TOOL_CALLS, TOOL_CHOICE,
    TOOLS, TYPE, TYPE_FUNCTION,
};

use serde_json::{Map, Value, json};
use std::time::Duration;
use url::Url;

pub const RESERVED_PARAMETERS: [&str; 6] = [
    MODEL,
    MESSAGES,
    TOOLS,
    TOOL_CHOICE,
    PARALLEL_TOOL_CALLS,
    STREAM,
];

pub struct OpenAi {
    http: reqwest::Client,
    base: Url,
    model: String,
    key: String,
    parameters: Map<String, Value>,
}

impl OpenAi {
    pub fn new(
        base: &Url,
        model: impl Into<String>,
        key: impl Into<String>,
        timeout: Duration,
    ) -> Result<Self, ModelError> {
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(timeout)
            .build()
            .map_err(|_| ModelError::new(ModelFailure::Refused, CLIENT_UNAVAILABLE))?;
        Ok(Self {
            http,
            base: base.clone(),
            model: model.into(),
            key: key.into(),
            parameters: Map::new(),
        })
    }

    pub fn parameters(mut self, parameters: Map<String, Value>) -> Self {
        self.parameters = parameters;
        self
    }

    pub async fn check_service(&self) -> Result<(), ModelError> {
        let body = self
            .answer(self.http.get(self.address(MODELS_PATH)))
            .await?;
        if !body[DATA].is_array() {
            return Err(ModelError::new(ModelFailure::BadReply, REPLY_SHAPE));
        }
        Ok(())
    }

    fn address(&self, path: &str) -> Url {
        let mut url = self.base.clone();
        url.set_path(&format!("{}/{path}", url.path().trim_end_matches('/')));
        url
    }

    async fn answer(&self, mut request: reqwest::RequestBuilder) -> Result<Value, ModelError> {
        if !self.key.is_empty() {
            request = request.bearer_auth(&self.key);
        }
        let response = request
            .send()
            .await
            .map_err(|_| ModelError::new(ModelFailure::Unreachable, SERVICE_UNREACHABLE))?;
        if !response.status().is_success() {
            return Err(service_failure(response).await);
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|_| ModelError::new(ModelFailure::Unreachable, REPLY_CUT_SHORT))?;
        serde_json::from_slice(&bytes)
            .map_err(|_| ModelError::new(ModelFailure::BadReply, REPLY_NOT_JSON))
    }

    fn body(&self, messages: &[Message], tools: &[ToolSpec]) -> Value {
        let mut body = Value::Object(self.parameters.clone());
        body[MODEL] = json!(self.model);
        body[MESSAGES] = messages.iter().map(wire_message).collect();
        if !tools.is_empty() {
            body[TOOLS] = tools.iter().map(wire_tool).collect();
        }
        body
    }
}

fn wire_message(message: &Message) -> Value {
    match message {
        Message::User(text) => json!({ROLE: ROLE_USER, CONTENT: text}),
        Message::Assistant { text, calls } if calls.is_empty() => {
            json!({ROLE: ROLE_ASSISTANT, CONTENT: text})
        }
        Message::Assistant { text, calls } => {
            let calls: Vec<Value> = calls.iter().map(wire_call).collect();
            let content = if text.is_empty() {
                Value::Null
            } else {
                json!(text)
            };
            json!({ROLE: ROLE_ASSISTANT, CONTENT: content, TOOL_CALLS: calls})
        }
        Message::Tool {
            call_id, content, ..
        } => {
            json!({ROLE: ROLE_TOOL, TOOL_CALL_ID: call_id, CONTENT: content})
        }
    }
}

fn wire_call(call: &ToolCall) -> Value {
    let arguments = if call.args.is_object() {
        call.args.to_string()
    } else {
        EMPTY_ARGUMENTS.to_owned()
    };
    json!({
        ID: call.id,
        TYPE: TYPE_FUNCTION,
        FUNCTION: {NAME: call.name, ARGUMENTS: arguments},
    })
}

fn wire_tool(spec: &ToolSpec) -> Value {
    json!({
        TYPE: TYPE_FUNCTION,
        FUNCTION: {
            NAME: spec.name,
            DESCRIPTION: spec.description,
            PARAMETERS: spec.parameters,
        },
    })
}

fn read_usage(body: &Value) -> Usage {
    let tokens = |pointer| u32::try_from(body.pointer(pointer)?.as_u64()?).ok();
    Usage {
        input_tokens: tokens(INPUT_TOKENS_POINTER),
        output_tokens: tokens(OUTPUT_TOKENS_POINTER),
    }
}

fn read_reply(body: &Value) -> Result<Message, ModelError> {
    let bad = || ModelError::new(ModelFailure::BadReply, REPLY_SHAPE);
    let message = body.pointer(FIRST_CHOICE_MESSAGE).ok_or_else(bad)?;
    let text = message
        .get(CONTENT)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut calls = Vec::new();
    for raw in message
        .get(TOOL_CALLS)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let id = raw.get(ID).and_then(Value::as_str).ok_or_else(bad)?;
        let name = raw
            .pointer(CALL_NAME_POINTER)
            .and_then(Value::as_str)
            .ok_or_else(bad)?;
        let arguments = raw
            .pointer(CALL_ARGUMENTS_POINTER)
            .and_then(Value::as_str)
            .ok_or_else(bad)?;
        let args =
            serde_json::from_str(arguments).unwrap_or_else(|_| Value::String(arguments.to_owned()));
        calls.push(ToolCall {
            id: id.to_owned(),
            name: name.to_owned(),
            args,
        });
    }
    Ok(Message::Assistant { text, calls })
}

impl Model for OpenAi {
    async fn complete(
        &self,
        messages: &[Message],
        tools: &[ToolSpec],
    ) -> Result<ModelReply, ModelError> {
        if !results_follow_calls(messages) {
            return Err(ModelError::new(ModelFailure::Refused, CALLS_NOT_ANSWERED));
        }
        let request = self
            .http
            .post(self.address(CHAT_COMPLETIONS_PATH))
            .json(&self.body(messages, tools));
        let body = self.answer(request).await?;
        Ok(ModelReply {
            message: read_reply(&body)?,
            usage: read_usage(&body),
        })
    }
}
