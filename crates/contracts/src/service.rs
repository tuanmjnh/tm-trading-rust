use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::OperationActionDto;

/// Canonical desired state of a service instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DesiredStateDto {
    Running,
    Stopped,
}

impl DesiredStateDto {
    /// Wire representation of the desired state.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "RUNNING",
            Self::Stopped => "STOPPED",
        }
    }

    /// Parses the durable wire representation written by [`Self::as_str`].
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "RUNNING" => Some(Self::Running),
            "STOPPED" => Some(Self::Stopped),
            _ => None,
        }
    }
}

/// Canonical observed state of a service instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObservedStateDto {
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
    Unknown,
}

impl ObservedStateDto {
    /// Wire representation of the observed state.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "STARTING",
            Self::Running => "RUNNING",
            Self::Stopping => "STOPPING",
            Self::Stopped => "STOPPED",
            Self::Failed => "FAILED",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// Parses the durable wire representation written by [`Self::as_str`].
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "STARTING" => Some(Self::Starting),
            "RUNNING" => Some(Self::Running),
            "STOPPING" => Some(Self::Stopping),
            "STOPPED" => Some(Self::Stopped),
            "FAILED" => Some(Self::Failed),
            "UNKNOWN" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// Canonical readiness of a service instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadinessDto {
    Ready,
    Degraded,
    NotReady,
    Unknown,
}

impl ReadinessDto {
    /// Wire representation of the readiness value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "READY",
            Self::Degraded => "DEGRADED",
            Self::NotReady => "NOT_READY",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// Parses the durable wire representation written by [`Self::as_str`].
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "READY" => Some(Self::Ready),
            "DEGRADED" => Some(Self::Degraded),
            "NOT_READY" => Some(Self::NotReady),
            "UNKNOWN" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// Registration status of a worker in the local registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RegistrationStatusDto {
    Registered,
    Disabled,
    Unknown,
}

impl RegistrationStatusDto {
    /// Wire representation of the registration status.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Registered => "REGISTERED",
            Self::Disabled => "DISABLED",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// Parses the durable wire representation written by [`Self::as_str`].
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "REGISTERED" => Some(Self::Registered),
            "DISABLED" => Some(Self::Disabled),
            "UNKNOWN" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// Reason why a worker is disabled in the local registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DisabledReasonDto {
    EnvironmentVariable,
    ManualOverride,
    DependencyMissing,
    SecurityPolicy,
}

impl DisabledReasonDto {
    /// Wire representation of the disabled reason.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnvironmentVariable => "ENVIRONMENT_VARIABLE",
            Self::ManualOverride => "MANUAL_OVERRIDE",
            Self::DependencyMissing => "DEPENDENCY_MISSING",
            Self::SecurityPolicy => "SECURITY_POLICY",
        }
    }

    /// Parses the durable wire representation written by [`Self::as_str`].
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ENVIRONMENT_VARIABLE" => Some(Self::EnvironmentVariable),
            "MANUAL_OVERRIDE" => Some(Self::ManualOverride),
            "DEPENDENCY_MISSING" => Some(Self::DependencyMissing),
            "SECURITY_POLICY" => Some(Self::SecurityPolicy),
            _ => None,
        }
    }
}

/// Read model of one service instance as reported by its owning Agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ServiceSnapshot {
    pub service_instance_id: String,
    pub service_definition_id: String,
    pub agent_id: String,
    pub desired_state: DesiredStateDto,
    pub observed_state: ObservedStateDto,
    pub readiness: ReadinessDto,
    pub registration_status: RegistrationStatusDto,
    pub disabled_reason: Option<DisabledReasonDto>,
    pub process_alive: Option<bool>,
    pub restart_count: u32,
    pub last_exit_code: Option<i32>,
    pub retry_blocked: bool,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// Agent heartbeat carrying the current service read model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AgentHeartbeatRequest {
    pub agent_id: String,
    pub agent_version: String,
    pub host_os: String,
    pub host_architecture: String,
    pub services: Vec<ServiceSnapshot>,
}

/// Response to an Agent heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AgentHeartbeatResponse {
    pub accepted: bool,
    pub server_time: DateTime<Utc>,
}

/// Request to claim the next command addressed to an Agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaimCommandRequest {
    pub agent_id: String,
}

/// A single leased command addressed to an Agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AgentCommandDto {
    pub operation_id: String,
    pub service_instance_id: String,
    pub service_definition_id: String,
    pub action: OperationActionDto,
    pub fencing_token: u64,
    pub lease_expires_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Response to a command claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClaimCommandResponse {
    pub command: Option<AgentCommandDto>,
}

/// Agent report that a claimed command has started executing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProgressCommandRequest {
    pub operation_id: String,
    pub agent_id: String,
    pub fencing_token: u64,
}

/// Response to a command progress report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProgressCommandResponse {
    pub accepted: bool,
}

/// Agent report of the outcome of a claimed command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CompleteCommandRequest {
    pub operation_id: String,
    pub agent_id: String,
    pub fencing_token: u64,
    pub succeeded: bool,
    pub result_summary: Option<String>,
    pub error_code: Option<String>,
    pub redacted_error: Option<String>,
}

/// Response to a command completion report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CompleteCommandResponse {
    pub accepted: bool,
}
