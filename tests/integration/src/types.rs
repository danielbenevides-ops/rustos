use rustos_qemu_controller::QemuConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestContext {
    pub iso_path: PathBuf,
    pub output_dir: PathBuf,
    pub kvm: bool,
    pub memory_mb: usize,
    pub cpus: usize,
    pub boot_timeout: Duration,
    pub test_timeout: Duration,
    pub qemu_config: QemuConfig,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub duration: Duration,
    pub message: Option<String>,
    pub screenshots: Vec<PathBuf>,
    pub logs: Vec<String>,
}

impl TestResult {
    pub fn passed(name: &str, duration: Duration) -> Self {
        Self {
            name: name.to_string(),
            passed: true,
            duration,
            message: None,
            screenshots: vec![],
            logs: vec![],
        }
    }

    pub fn failed(name: &str, duration: Duration, message: String) -> Self {
        Self {
            name: name.to_string(),
            passed: false,
            duration,
            message: Some(message),
            screenshots: vec![],
            logs: vec![],
        }
    }

    pub fn with_logs(mut self, logs: Vec<String>) -> Self {
        self.logs = logs;
        self
    }

    pub fn with_screenshots(mut self, screenshots: Vec<PathBuf>) -> Self {
        self.screenshots = screenshots;
        self
    }
}