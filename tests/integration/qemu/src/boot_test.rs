use anyhow::{Context, Result};
use async_process::Command;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::sleep;
use tracing::{debug, info, warn};

use crate::{QemuConfig, QemuInstance};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestProfile {
    pub name: String,
    pub description: String,
    pub iso_path: PathBuf,
    pub expected_packages: usize,
    pub verify_desktop: bool,
    pub test_commands: Vec<TestCommand>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCommand {
    pub command: String,
    pub expected_output: Option<String>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootTestResult {
    pub profile_name: String,
    pub test_name: String,
    pub success: bool,
    pub duration_ms: u64,
    pub message: String,
    pub output: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSuiteResult {
    pub name: String,
    pub timestamp: String,
    pub hostname: String,
    pub kvm_available: bool,
    pub qemu_version: String,
    pub tests: Vec<BootTestResult>,
    pub total_duration_ms: u64,
    pub passed: usize,
    pub failed: usize,
}

impl TestProfile {
    pub fn test_minimal(iso_path: PathBuf) -> Self {
        Self {
            name: "test-minimal".to_string(),
            description: "Minimal test profile (1 package)".to_string(),
            iso_path,
            expected_packages: 1,
            verify_desktop: false,
            test_commands: vec![
                TestCommand {
                    command: "uname -a".to_string(),
                    expected_output: Some("Linux".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ls /".to_string(),
                    expected_output: Some("bin".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "xbps-query -l".to_string(),
                    expected_output: None,
                    timeout_secs: 30,
                },
            ],
        }
    }

    pub fn base(iso_path: PathBuf) -> Self {
        Self {
            name: "base".to_string(),
            description: "Base RUSTOS system (23 packages)".to_string(),
            iso_path,
            expected_packages: 23,
            verify_desktop: false,
            test_commands: vec![
                TestCommand {
                    command: "uname -a".to_string(),
                    expected_output: Some("Linux".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ls /".to_string(),
                    expected_output: Some("bin".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "xbps-query -l".to_string(),
                    expected_output: None,
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "rc-status".to_string(),
                    expected_output: Some("runit".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep udevd".to_string(),
                    expected_output: Some("udevd".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep dhcpcd".to_string(),
                    expected_output: Some("dhcpcd".to_string()),
                    timeout_secs: 30,
                },
            ],
        }
    }

    pub fn desktop(iso_path: PathBuf) -> Self {
        Self {
            name: "desktop".to_string(),
            description: "Desktop RUSTOS with niri/waybar (49 packages)".to_string(),
            iso_path,
            expected_packages: 49,
            verify_desktop: true,
            test_commands: vec![
                TestCommand {
                    command: "uname -a".to_string(),
                    expected_output: Some("Linux".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ls /".to_string(),
                    expected_output: Some("bin".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "xbps-query -l".to_string(),
                    expected_output: None,
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "rc-status".to_string(),
                    expected_output: Some("runit".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep udevd".to_string(),
                    expected_output: Some("udevd".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep dhcpcd".to_string(),
                    expected_output: Some("dhcpcd".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep niri".to_string(),
                    expected_output: Some("niri".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep waybar".to_string(),
                    expected_output: Some("waybar".to_string()),
                    timeout_secs: 30,
                },
                TestCommand {
                    command: "ps aux | grep pipewire".to_string(),
                    expected_output: Some("pipewire".to_string()),
                    timeout_secs: 30,
                },
            ],
        }
    }
}

pub struct BootTester {
    pub instance: QemuInstance,
    pub profile: TestProfile,
    pub results: Vec<BootTestResult>,
    pub start_time: std::time::Instant,
}

impl BootTester {
    pub async fn new(profile: TestProfile, config: QemuConfig, screenshot_dir: PathBuf) -> Result<Self> {
        let instance = QemuInstance::spawn(&profile.iso_path, config, screenshot_dir).await?;
        Ok(Self {
            instance,
            profile,
            results: Vec::new(),
            start_time: std::time::Instant::now(),
        })
    }

    pub async fn run_all_tests(&mut self) -> Result<TestSuiteResult> {
        let test_start = std::time::Instant::now();

        info!("Starting boot test for profile: {}", self.profile.name);

        self.wait_for_boot_sequence().await?;
        self.wait_for_login().await?;
        self.run_test_commands().await?;

        if self.profile.verify_desktop {
            self.verify_desktop_components().await?;
        }

        self.capture_final_screenshot().await?;

        let total_duration = test_start.elapsed().as_millis() as u64;

        let passed = self.results.iter().filter(|r| r.success).count();
        let failed = self.results.iter().filter(|r| !r.success).count();

        let suite_result = TestSuiteResult {
            name: format!("RUSTOS Boot Test - {}", self.profile.name),
            timestamp: chrono::Utc::now().to_rfc3339(),
            hostname: hostname::get().unwrap_or_default().to_string_lossy().to_string(),
            kvm_available: self.instance.config.enable_kvm && cfg!(target_os = "linux"),
            qemu_version: crate::get_qemu_version().await.unwrap_or_default(),
            tests: self.results.clone(),
            total_duration_ms: total_duration,
            passed,
            failed,
        };

        Ok(suite_result)
    }

    async fn wait_for_boot_sequence(&mut self) -> Result<()> {
        let start = std::time::Instant::now();

        info!("Waiting for kernel boot...");
        let boot_time = self.instance.wait_for_boot(120).await?;
        self.record_result(
            "kernel_boot",
            "Kernel boot and initramfs",
            true,
            boot_time.as_millis() as u64,
            Some("Kernel booted successfully".to_string()),
        )?;

        info!("Checking for runit stage 1...");
        self.instance.wait_for_pattern("runit stage 1", 60).await?;
        self.record_result(
            "runit_stage1",
            "runit stage 1 initialization",
            true,
            start.elapsed().as_millis() as u64,
            Some("runit stage 1 reached".to_string()),
        )?;

        info!("Checking for udevd...");
        self.instance.wait_for_pattern("udevd", 60).await?;
        self.record_result(
            "udevd_start",
            "udevd daemon started",
            true,
            start.elapsed().as_millis() as u64,
            Some("udevd detected".to_string()),
        )?;

        info!("Checking for dhcpcd...");
        self.instance.wait_for_pattern("dhcpcd", 60).await?;
        self.record_result(
            "dhcpcd_start",
            "dhcpcd daemon started",
            true,
            start.elapsed().as_millis() as u64,
            Some("dhcpcd detected".to_string()),
        )?;

        Ok(())
    }

    async fn wait_for_login(&mut self) -> Result<()> {
        info!("Waiting for login prompt...");
        let start = std::time::Instant::now();
        self.instance.wait_for_login_prompt(60).await?;
        self.record_result(
            "login_prompt",
            "Login prompt appeared",
            true,
            start.elapsed().as_millis() as u64,
            Some("Login prompt detected".to_string()),
        )?;
        Ok(())
    }

    async fn run_test_commands(&mut self) -> Result<()> {
        // Clone test commands to avoid borrow checker issues
        let test_commands = self.profile.test_commands.clone();
        
        for (idx, test_cmd) in test_commands.iter().enumerate() {
            let test_name = format!("cmd_{}", idx);
            info!("Running test command: {}", test_cmd.command);

            let start = std::time::Instant::now();
            match self.instance.execute_command(&test_cmd.command, test_cmd.timeout_secs).await {
                Ok(output) => {
                    let success = if let Some(expected) = &test_cmd.expected_output {
                        output.contains(expected)
                    } else {
                        true
                    };

                    self.record_result(
                        &test_name,
                        &format!("Command: {}", test_cmd.command),
                        success,
                        start.elapsed().as_millis() as u64,
                        Some(output),
                    )?;
                }
                Err(e) => {
                    self.record_result(
                        &test_name,
                        &format!("Command: {}", test_cmd.command),
                        false,
                        start.elapsed().as_millis() as u64,
                        Some(e.to_string()),
                    )?;
                }
            }
        }
        Ok(())
    }

    async fn verify_desktop_components(&mut self) -> Result<()> {
        info!("Verifying desktop components...");

        let checks = vec![
            ("niri_process", "ps aux | grep niri", "niri"),
            ("waybar_process", "ps aux | grep waybar", "waybar"),
            ("pipewire_process", "ps aux | grep pipewire", "pipewire"),
            ("seatd_process", "ps aux | grep seatd", "seatd"),
            ("dbus_process", "ps aux | grep dbus-daemon", "dbus-daemon"),
        ];

        for (name, cmd, expected) in checks {
            let start = std::time::Instant::now();
            match self.instance.execute_command(cmd, 30).await {
                Ok(output) => {
                    let success = output.contains(expected);
                    self.record_result(
                        name,
                        &format!("Desktop component: {}", expected),
                        success,
                        start.elapsed().as_millis() as u64,
                        Some(output),
                    )?;
                }
                Err(e) => {
                    self.record_result(
                        name,
                        &format!("Desktop component: {}", expected),
                        false,
                        start.elapsed().as_millis() as u64,
                        Some(e.to_string()),
                    )?;
                }
            }
        }
        Ok(())
    }

    async fn capture_final_screenshot(&mut self) -> Result<()> {
        if self.instance.config.enable_vnc {
            info!("Capturing final screenshot...");
            let start = std::time::Instant::now();
            match self.instance.screenshot_png("final").await {
                Ok(path) => {
                    self.record_result(
                        "screenshot",
                        "Final screenshot capture",
                        true,
                        start.elapsed().as_millis() as u64,
                        Some(format!("Screenshot saved to {}", path.display())),
                    )?;
                }
                Err(e) => {
                    self.record_result(
                        "screenshot",
                        "Final screenshot capture",
                        false,
                        start.elapsed().as_millis() as u64,
                        Some(e.to_string()),
                    )?;
                }
            }
        }
        Ok(())
    }

    fn record_result(
        &mut self,
        test_name: &str,
        description: &str,
        success: bool,
        duration_ms: u64,
        output: Option<String>,
    ) -> Result<()> {
        let result = BootTestResult {
            profile_name: self.profile.name.clone(),
            test_name: test_name.to_string(),
            success,
            duration_ms,
            message: description.to_string(),
            output,
        };
        self.results.push(result);
        Ok(())
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        self.instance.shutdown().await
    }
}

impl TestSuiteResult {
    pub fn to_junit_xml(&self) -> String {
        let mut xml = String::new();
        xml.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        xml.push_str("\n");
        xml.push_str(&format!(
            r#"<testsuite name="{}" tests="{}" failures="{}" errors="0" skipped="0" time="{:.3}" timestamp="{}">"#,
            self.name,
            self.tests.len(),
            self.failed,
            self.total_duration_ms as f64 / 1000.0,
            self.timestamp
        ));
        xml.push_str("\n");

        xml.push_str(&format!(
            r#"  <properties><property name="hostname" value="{}"/><property name="kvm_available" value="{}"/><property name="qemu_version" value="{}"/></properties>"#,
            self.hostname, self.kvm_available, self.qemu_version
        ));
        xml.push_str("\n");

        for test in &self.tests {
            xml.push_str(&format!(
                r#"  <testcase name="{}" classname="{}" time="{:.3}">"#,
                test.test_name,
                test.profile_name,
                test.duration_ms as f64 / 1000.0
            ));
            xml.push_str("\n");

            if !test.success {
                xml.push_str(&format!(
                    r#"    <failure message="{}">{}</failure>"#,
                    test.message,
                    test.output.as_deref().unwrap_or("No output")
                ));
                xml.push_str("\n");
            }

            if let Some(output) = &test.output {
                xml.push_str(&format!(
                    r#"    <system-out><![CDATA[{}]]></system-out>"#,
                    output
                ));
                xml.push_str("\n");
            }

            xml.push_str("  </testcase>\n");
        }

        xml.push_str("</testsuite>\n");
        xml
    }

    pub fn save_junit_xml(&self, path: &Path) -> Result<()> {
        let xml = self.to_junit_xml();
        std::fs::write(path, xml).context("Failed to write JUnit XML")?;
        Ok(())
    }
}

pub async fn check_kvm_available() -> bool {
    Path::new("/dev/kvm").exists()
}

pub fn get_host_limitation_note() -> String {
    if cfg!(target_os = "windows") {
        "WARNING: Running on Windows. KVM acceleration is NOT available on Windows hosts. 
QEMU will fall back to TCG (software emulation) which is significantly slower.
For full testing with KVM acceleration, run on a Linux host with KVM support (/dev/kvm).
See: https://www.linux-kvm.org/page/FAQ#Does_KVM_run_on_Windows.3F".to_string()
    } else if !Path::new("/dev/kvm").exists() {
        "WARNING: KVM device (/dev/kvm) not found. 
QEMU will fall back to TCG (software emulation) which is significantly slower.
Ensure KVM is installed and the user has permission to access /dev/kvm.
On most distributions: sudo apt-get install qemu-kvm libvirt-daemon-system
Then: sudo usermod -aG kvm $USER".to_string()
    } else {
        "KVM acceleration available (/dev/kvm found). Full hardware virtualization enabled.".to_string()
    }
}