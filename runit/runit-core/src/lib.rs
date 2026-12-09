//! Core runit service management primitives
//!
//! This crate provides the fundamental building blocks for the enhanced runit
//! service manager including service definitions, supervision tree, and IPC.

pub mod error;
pub mod service;
pub mod supervise;
pub mod ipc;
pub mod config;
pub mod signal;
pub mod util;

pub use error::{Error, Result};
pub use service::{Service, ServiceState, ServiceType, RunScript, FinishScript};
pub use supervise::{Supervisor, SupervisionTree};
pub use ipc::{ControlSocket, ControlMessage, ControlResponse};
pub use config::{Config, ServiceDir, LogDir};

#[cfg(unix)]
pub use signal::{Signal, SignalHandler};

/// Runit core version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default service directory
pub const DEFAULT_SERVICE_DIR: &str = "/etc/runit/sv";

/// Default log directory
pub const DEFAULT_LOG_DIR: &str = "/var/log/runit";

/// Default control socket path
pub const DEFAULT_CONTROL_SOCKET: &str = "/run/runit/control";

/// Maximum service name length
pub const MAX_SERVICE_NAME_LEN: usize = 255;

/// Service control commands
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum ControlCommand {
    /// Start the service
    Start = 1,
    /// Stop the service
    Stop = 2,
    /// Restart the service
    Restart = 3,
    /// Send TERM signal
    Term = 4,
    /// Send KILL signal
    Kill = 5,
    /// Send HUP signal
    Hup = 6,
    /// Send USR1 signal
    Usr1 = 7,
    /// Send USR2 signal
    Usr2 = 8,
    /// Pause the service (send STOP)
    Pause = 9,
    /// Resume the service (send CONT)
    Resume = 10,
    /// Get service status
    Status = 11,
    /// Get service PID
    Pid = 12,
    /// Enable service (create symlink)
    Enable = 13,
    /// Disable service (remove symlink)
    Disable = 14,
    /// Reload service configuration
    Reload = 15,
    /// Check service health
    HealthCheck = 16,
}

impl ControlCommand {
    /// Get the command as a single byte for the control protocol
    pub fn as_byte(self) -> u8 {
        self as u8
    }

    /// Parse a byte into a ControlCommand
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(ControlCommand::Start),
            2 => Some(ControlCommand::Stop),
            3 => Some(ControlCommand::Restart),
            4 => Some(ControlCommand::Term),
            5 => Some(ControlCommand::Kill),
            6 => Some(ControlCommand::Hup),
            7 => Some(ControlCommand::Usr1),
            8 => Some(ControlCommand::Usr2),
            9 => Some(ControlCommand::Pause),
            10 => Some(ControlCommand::Resume),
            11 => Some(ControlCommand::Status),
            12 => Some(ControlCommand::Pid),
            13 => Some(ControlCommand::Enable),
            14 => Some(ControlCommand::Disable),
            15 => Some(ControlCommand::Reload),
            16 => Some(ControlCommand::HealthCheck),
            _ => None,
        }
    }
}

/// Service status information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceStatus {
    /// Service name
    pub name: String,
    /// Current state
    pub state: ServiceState,
    /// Process ID (if running)
    pub pid: Option<u32>,
    /// Exit code (if stopped)
    pub exit_code: Option<i32>,
    /// Start time (if running)
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Uptime in seconds
    pub uptime: Option<u64>,
    /// Number of restarts
    pub restart_count: u32,
    /// Whether service is enabled
    pub enabled: bool,
    /// Whether service is supervised
    pub supervised: bool,
    /// Dependencies
    pub dependencies: Vec<String>,
    /// Resource usage
    pub resource_usage: Option<ResourceUsage>,
}

/// Resource usage statistics
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ResourceUsage {
    /// CPU usage percentage
    pub cpu_percent: f64,
    /// Memory usage in bytes
    pub memory_bytes: u64,
    /// Memory limit in bytes
    pub memory_limit: Option<u64>,
    /// CPU limit (quota/period)
    pub cpu_quota: Option<u64>,
    /// CPU period
    pub cpu_period: Option<u64>,
    /// Number of threads
    pub num_threads: u32,
    /// File descriptors open
    pub open_fds: u32,
}

/// Service notification events
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum ServiceEvent {
    /// Service started
    Started { name: String, pid: u32, timestamp: chrono::DateTime<chrono::Utc> },
    /// Service stopped
    Stopped { name: String, exit_code: i32, timestamp: chrono::DateTime<chrono::Utc> },
    /// Service restarted
    Restarted { name: String, pid: u32, timestamp: chrono::DateTime<chrono::Utc> },
    /// Service failed health check
    HealthCheckFailed { name: String, reason: String, timestamp: chrono::DateTime<chrono::Utc> },
    /// Service enabled
    Enabled { name: String, timestamp: chrono::DateTime<chrono::Utc> },
    /// Service disabled
    Disabled { name: String, timestamp: chrono::DateTime<chrono::Utc> },
    /// Service configuration changed
    ConfigChanged { name: String, timestamp: chrono::DateTime<chrono::Utc> },
}

/// Supervision tree event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SupervisionEvent {
    /// Event type
    pub event: ServiceEvent,
    /// Supervision tree name
    pub tree: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_control_command_serialization() {
        let cmd = ControlCommand::Start;
        assert_eq!(cmd.as_byte(), 1);
        assert_eq!(ControlCommand::from_byte(1), Some(ControlCommand::Start));
        assert_eq!(ControlCommand::from_byte(255), None);
    }

    #[test]
    fn test_service_status_defaults() {
        let status = ServiceStatus {
            name: "test".to_string(),
            state: ServiceState::Down,
            pid: None,
            exit_code: None,
            started_at: None,
            uptime: None,
            restart_count: 0,
            enabled: false,
            supervised: true,
            dependencies: vec![],
            resource_usage: None,
        };
        assert_eq!(status.name, "test");
        assert_eq!(status.state, ServiceState::Down);
    }
}