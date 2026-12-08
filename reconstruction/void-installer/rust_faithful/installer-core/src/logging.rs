//! Logging configuration for the installer

use std::path::Path;
use anyhow::{Context, Result};
use tracing::{Level, Subscriber};
use tracing_subscriber::{
    fmt, prelude::*, EnvFilter, Registry,
    fmt::writer::MakeWriterExt,
};
use tracing_appender::{rolling, non_blocking::WorkerGuard};

/// Logging guards for cleanup
pub struct LoggingGuards {
    _file_guard: Option<WorkerGuard>,
    _syslog_guard: Option<WorkerGuard>,
}

impl LoggingGuards {
    pub fn new() -> Self {
        Self {
            _file_guard: None,
            _syslog_guard: None,
        }
    }
}

/// Initialize logging to file
pub fn init_file_logging(log_path: &Path, syslog: bool) -> Result<LoggingGuards> {
    let file_appender = rolling::daily(
        log_path.parent().unwrap_or_else(|| Path::new(".")),
        log_path.file_name().unwrap_or_else(|| "void-installer.log".as_ref())
    );

    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let file_layer = fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_file(true)
        .with_line_number(true)
        .json();

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,void_installer=debug"));

    let subscriber = Registry::default()
        .with(env_filter)
        .with(file_layer);

    if syslog {
        #[cfg(unix)]
        {
            use tracing_subscriber::fmt::format::Format;
            use tracing_subscriber::fmt::writer::BoxMakeWriter;
            use syslog::{Facility, Formatter3164, BasicLogger};
            
            let formatter = Formatter3164 {
                facility: Facility::LOG_USER,
                hostname: None,
                process: "void-installer".into(),
                pid: std::process::id(),
            };
            
            let logger = syslog::unix(formatter)?;
            let (non_blocking_syslog, syslog_guard) = tracing_appender::non_blocking(logger);
            
            let syslog_layer = fmt::layer()
                .with_writer(non_blocking_syslog)
                .with_ansi(false)
                .json();
            
            let subscriber = subscriber.with(syslog_layer);
            tracing::subscriber::set_global_default(subscriber)?;
            
            return Ok(LoggingGuards {
                _file_guard: Some(guard),
                _syslog_guard: Some(syslog_guard),
            });
        }
    }

    tracing::subscriber::set_global_default(subscriber)?;
    
    Ok(LoggingGuards {
        _file_guard: Some(guard),
        _syslog_guard: None,
    })
}

/// Initialize syslog logging
#[cfg(unix)]
pub fn init_syslog_logging() -> Result<LoggingGuards> {
    use syslog::{Facility, Formatter3164};
    
    let formatter = Formatter3164 {
        facility: Facility::LOG_USER,
        hostname: None,
        process: "void-installer".into(),
        pid: std::process::id(),
    };
    
    let logger = syslog::unix(formatter)?;
    let (non_blocking, guard) = tracing_appender::non_blocking(logger);

    let syslog_layer = fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .json();

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,void_installer=debug"));

    let subscriber = Registry::default()
        .with(env_filter)
        .with(syslog_layer);

    tracing::subscriber::set_global_default(subscriber)?;
    
    Ok(LoggingGuards {
        _file_guard: None,
        _syslog_guard: Some(guard),
    })
}

/// Initialize console logging (for development)
pub fn init_console_logging(verbose: bool) -> Result<()> {
    let level = if verbose { Level::DEBUG } else { Level::INFO };
    
    let console_layer = fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(true)
        .with_thread_ids(false)
        .with_thread_names(false)
        .with_file(false)
        .with_line_number(false)
        .pretty();

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(format!("{},void_installer={}", level, level)));

    let subscriber = Registry::default()
        .with(env_filter)
        .with(console_layer);

    tracing::subscriber::set_global_default(subscriber)?;
    Ok(())
}

/// Initialize TUI-compatible logging (minimal output)
pub fn init_tui_logging(log_path: &Path) -> Result<LoggingGuards> {
    let file_appender = rolling::daily(
        log_path.parent().unwrap_or_else(|| Path::new(".")),
        log_path.file_name().unwrap_or_else(|| "void-installer.log".as_ref())
    );

    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let file_layer = fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_file(true)
        .with_line_number(true)
        .json();

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,void_installer=debug"));

    let subscriber = Registry::default()
        .with(env_filter)
        .with(file_layer);

    tracing::subscriber::set_global_default(subscriber)?;
    
    Ok(LoggingGuards {
        _file_guard: Some(guard),
        _syslog_guard: None,
    })
}

/// Structured logging for installation events
pub mod events {
    use tracing::{info, warn, error, debug, instrument};
    use serde::Serialize;
    use std::time::Duration;

    #[derive(Serialize)]
    pub struct StepStarted {
        pub step_id: String,
        pub step_name: String,
        pub step_number: usize,
        pub total_steps: usize,
    }

    #[derive(Serialize)]
    pub struct StepCompleted {
        pub step_id: String,
        pub step_name: String,
        pub duration_ms: u64,
        pub success: bool,
    }

    #[derive(Serialize)]
    pub struct StepFailed {
        pub step_id: String,
        pub step_name: String,
        pub error: String,
        pub will_rollback: bool,
    }

    #[derive(Serialize)]
    pub struct RollbackStarted {
        pub checkpoint: String,
        pub reason: String,
    }

    #[derive(Serialize)]
    pub struct RollbackCompleted {
        pub checkpoint: String,
        pub success: bool,
    }

    #[derive(Serialize)]
    pub struct DiskOperation {
        pub operation: String,
        pub device: String,
        pub details: String,
    }

    #[derive(Serialize)]
    pub struct NetworkEvent {
        pub event: String,
        pub interface: String,
        pub details: String,
    }

    #[derive(Serialize)]
    pub struct PackageEvent {
        pub event: String,
        pub package: String,
        pub version: Option<String>,
    }

    #[derive(Serialize)]
    pub struct UserEvent {
        pub event: String,
        pub user: String,
        pub details: String,
    }

    #[instrument(skip_all)]
    pub fn log_step_started(event: StepStarted) {
        info!(step_id = %event.step_id, step_name = %event.step_name, step_number = event.step_number, total_steps = event.total_steps, "Step started");
    }

    #[instrument(skip_all)]
    pub fn log_step_completed(event: StepCompleted) {
        info!(step_id = %event.step_id, step_name = %event.step_name, duration_ms = event.duration_ms, success = event.success, "Step completed");
    }

    #[instrument(skip_all)]
    pub fn log_step_failed(event: StepFailed) {
        error!(step_id = %event.step_id, step_name = %event.step_name, error = %event.error, will_rollback = event.will_rollback, "Step failed");
    }

    #[instrument(skip_all)]
    pub fn log_rollback_started(event: RollbackStarted) {
        warn!(checkpoint = %event.checkpoint, reason = %event.reason, "Rollback started");
    }

    #[instrument(skip_all)]
    pub fn log_rollback_completed(event: RollbackCompleted) {
        info!(checkpoint = %event.checkpoint, success = event.success, "Rollback completed");
    }

    #[instrument(skip_all)]
    pub fn log_disk_operation(event: DiskOperation) {
        info!(operation = %event.operation, device = %event.device, details = %event.details, "Disk operation");
    }

    #[instrument(skip_all)]
    pub fn log_network_event(event: NetworkEvent) {
        info!(event = %event.event, interface = %event.interface, details = %event.details, "Network event");
    }

    #[instrument(skip_all)]
    pub fn log_package_event(event: PackageEvent) {
        info!(event = %event.event, package = %event.package, version = ?event.version, "Package event");
    }

    #[instrument(skip_all)]
    pub fn log_user_event(event: UserEvent) {
        info!(event = %event.event, user = %event.user, details = %event.details, "User event");
    }
}

/// Progress logging
pub mod progress {
    use tracing::{info, debug, instrument};
    use crate::config::ProgressInfo;

    #[instrument(skip_all)]
    pub fn log_progress(progress: &ProgressInfo) {
        info!(
            step = %progress.current_step,
            step_num = progress.step_number,
            total_steps = progress.total_steps,
            step_progress = progress.step_progress,
            overall_progress = progress.overall_progress,
            message = %progress.message,
            eta = ?progress.eta_seconds,
            "Installation progress"
        );
    }

    #[instrument(skip_all)]
    pub fn log_step_progress(step: &str, progress: f32, message: &str) {
        debug!(step = %step, progress = progress, message = %message, "Step progress");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_console_logging() {
        init_console_logging(true).unwrap();
        tracing::info!("Test log message");
    }
}