use crate::prelude::*;
use crate::settings::{SCHEME_HTTP, SCHEME_HTTPS, TASK_FILE_LIMIT};
use crate::user_settings::listed_gateways;
use agent_harness_openai::RESERVED_PARAMETERS;
use agent_platform_agent::{store::TaskSpec, task::FileTask};
use serde_json::{Map, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub endpoint: url::Url,
    pub model: String,
    #[serde(default)]
    pub model_parameters: Map<String, Value>,
    pub task: FileTask,
}

impl Request {
    pub fn load(path: &Path) -> Result<Self, Message> {
        let mut bytes = Vec::new();
        open_checked(path, u64::MAX)
            .map_err(|_| Message::TaskFileOpenFailed)?
            .take(TASK_FILE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Message::TaskFileReadFailed)?;
        if bytes.len() as u64 > TASK_FILE_LIMIT {
            return Err(Message::TaskFileTooLarge);
        }
        let request: Self = serde_json::from_slice(&bytes).map_err(|_| Message::TaskFileInvalid)?;
        if RESERVED_PARAMETERS
            .iter()
            .any(|name| request.model_parameters.contains_key(*name))
        {
            return Err(Message::TaskFileInvalid);
        }
        request.check_endpoint()?;
        Ok(request)
    }

    pub fn spec(&self, workspace: &Path, task_file: &Path) -> TaskSpec {
        let mut task = self.task.clone();
        task.input = task.input.map(|path| workspace.join(path));
        task.output = task.output.map(|path| workspace.join(path));
        task.folder = task
            .folder
            .map(|path| workspace.join(path).components().collect());
        TaskSpec {
            task_file: workspace.join(task_file),
            workspace: workspace.into(),
            endpoint: self.endpoint.to_string(),
            model: self.model.clone(),
            model_parameters: self.model_parameters.clone(),
            task,
        }
    }

    fn check_endpoint(&self) -> Result<(), Message> {
        let loopback = match self.endpoint.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        };
        if !matches!(self.endpoint.scheme(), SCHEME_HTTP | SCHEME_HTTPS)
            || !self.endpoint.username().is_empty()
            || self.endpoint.password().is_some()
            || self.endpoint.query().is_some()
            || self.endpoint.fragment().is_some()
            || self.model.trim().is_empty()
        {
            return Err(Message::EndpointRejected);
        }
        if loopback {
            return Ok(());
        }
        if self.endpoint.scheme() == SCHEME_HTTPS
            && let Some(host) = self.endpoint.host()
            && listed_gateways()?.iter().any(|listed| *listed == host)
        {
            return Ok(());
        }
        Err(Message::EndpointRejected)
    }
}
