//! Adapter for Neuron workflow execution. Engine callers use only Cinder types.

use neuron_app::run as upstream;
use serde_json::Value;
use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct WorkflowDefinition {
    inner: upstream::WorkflowDefinition,
    pub(crate) roles: BTreeMap<String, WorkflowRoleConfig>,
    pub(crate) complete_target: String,
}

impl WorkflowDefinition {
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    pub fn role(&self, name: &str) -> Option<&WorkflowRoleConfig> {
        self.roles.get(name)
    }
}

#[derive(Clone, Debug)]
pub struct WorkflowRoleConfig {
    pub handler: Option<String>,
    pub system_prompt: Option<String>,
    pub next_roles: Vec<String>,
}

impl WorkflowRoleConfig {
    fn from_upstream(role: &upstream::WorkflowRoleConfig) -> Self {
        Self {
            handler: role.handler.clone(),
            system_prompt: role.system_prompt.clone(),
            next_roles: role.next_roles.clone(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct WorkflowTraceContext(upstream::WorkflowTraceContext);

impl WorkflowTraceContext {
    pub(crate) fn new(trace_events: bool, trace_dir: &Path) -> Result<Self, Box<dyn Error>> {
        upstream::WorkflowTraceContext::new(trace_events, trace_dir).map(Self)
    }

    pub(crate) fn emit(&self, role: &str, topic: &str, payload: Value) -> Result<(), String> {
        self.0.emit(role, topic, payload)
    }
}

pub(crate) trait LocalWorkflowRunner: Send + Sync + Clone {
    fn run_role(
        &self,
        name: &str,
        prompt: &str,
        config: &WorkflowRoleConfig,
    ) -> Result<String, String>;

    fn run_symbolic_role(
        &self,
        name: &str,
        _prompt: &str,
        _config: &WorkflowRoleConfig,
    ) -> Result<String, String> {
        Err(format!(
            "role '{name}' is configured for symbolic planning, but this runner does not support symbolic execution"
        ))
    }

    fn set_trace_context(&self, _trace: WorkflowTraceContext) {}
}

#[derive(Clone)]
struct RunnerAdapter<R>(R);

impl<R: LocalWorkflowRunner> upstream::WorkflowLocalRunner for RunnerAdapter<R> {
    fn run_role(
        &self,
        name: &str,
        prompt: &str,
        config: &upstream::WorkflowRoleConfig,
    ) -> Result<String, String> {
        self.0
            .run_role(name, prompt, &WorkflowRoleConfig::from_upstream(config))
    }

    fn run_symbolic_role(
        &self,
        name: &str,
        prompt: &str,
        config: &upstream::WorkflowRoleConfig,
    ) -> Result<String, String> {
        self.0
            .run_symbolic_role(name, prompt, &WorkflowRoleConfig::from_upstream(config))
    }

    fn set_trace_context(&self, trace: upstream::WorkflowTraceContext) {
        self.0.set_trace_context(WorkflowTraceContext(trace));
    }
}

pub fn load_workflow(path: &Path) -> Result<WorkflowDefinition, Box<dyn Error>> {
    let inner = upstream::load_workflow(path)?;
    let roles = inner
        .roles
        .iter()
        .map(|(name, role)| (name.clone(), WorkflowRoleConfig::from_upstream(role)))
        .collect();
    Ok(WorkflowDefinition {
        complete_target: inner.complete_target.clone(),
        roles,
        inner,
    })
}

pub(crate) fn run_workflow<R>(
    workflow: &WorkflowDefinition,
    instruction: &str,
    trace_events: bool,
    trace_dir: &Path,
    runner: R,
) -> Result<String, Box<dyn Error>>
where
    R: LocalWorkflowRunner + 'static,
{
    upstream::run_local_workflow(
        &workflow.inner,
        instruction,
        trace_events,
        trace_dir,
        RunnerAdapter(runner),
    )
}

pub fn evaluate_symbolic_value(
    config: &serde_json::Value,
    input: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    upstream::evaluate_symbolic_value(config, input)
}

#[derive(Clone)]
pub(crate) struct RoleService(upstream::WorkflowRoleService);

pub(crate) struct RoleMetadata {
    pub backend: String,
    pub planner_mode: String,
    pub model: Option<String>,
    pub agent_profile: Option<String>,
    pub base_url: Option<String>,
}

impl RoleService {
    pub(crate) fn execute(
        &self,
        workflow: &WorkflowDefinition,
        name: &str,
        prompt: String,
        system_prompt: String,
    ) -> Result<String, String> {
        self.0
            .execute_role_detailed(&workflow.inner, name, prompt, Some(system_prompt))
            .map(|response| response.text)
            .map_err(|error| {
                if error.plan_rejections.is_empty() {
                    return error.to_string();
                }
                let reasons = error
                    .plan_rejections
                    .iter()
                    .map(|rejection| {
                        format!("{}: {}", rejection.step_kind, rejection.error_message)
                    })
                    .collect::<Vec<_>>()
                    .join(" | ");
                format!("{}. Rejected planner steps: {reasons}", error.message)
            })
    }

    pub(crate) fn execute_with_timeout(
        &self,
        workflow: &WorkflowDefinition,
        name: &'static str,
        prompt: String,
        system_prompt: String,
        timeout: Duration,
    ) -> Result<String, String> {
        let service = self.clone();
        let workflow = workflow.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = service
                .execute(&workflow, name, prompt, system_prompt)
                .map(|text| text.trim().to_string());
            let _ = tx.send(result);
        });
        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(format!(
                "role '{name}' timed out after {}s",
                timeout.as_secs()
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(format!("role '{name}' worker disconnected"))
            }
        }
    }

    pub(crate) fn preview(
        &self,
        workflow: &WorkflowDefinition,
        name: &str,
    ) -> Result<RoleMetadata, String> {
        let metadata = self.0.preview_role(&workflow.inner, name)?;
        Ok(RoleMetadata {
            backend: metadata.backend,
            planner_mode: metadata.planner_mode,
            model: metadata.model,
            agent_profile: metadata.agent_profile,
            base_url: metadata.base_url,
        })
    }
}

pub(crate) fn build_role_service() -> Result<RoleService, String> {
    static CACHED_SERVICE: OnceLock<Result<RoleService, String>> = OnceLock::new();
    CACHED_SERVICE
        .get_or_init(|| {
            let project_dir = crate::project_dir();
            let config_path = project_dir.join("neuron.toml");
            let dotenv_path = project_dir.join(".env");
            upstream::WorkflowRoleService::new_with_config_path_and_dotenv_path(
                &config_path,
                &dotenv_path,
            )
            .map(RoleService)
            .map_err(|error| format!("failed to initialize role execution service: {error}"))
        })
        .clone()
}
