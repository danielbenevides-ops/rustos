use std::time::Instant;
use tracing::info;

use rustos_qemu_controller::QemuInstance;
use crate::{TestContext, TestResult};

pub struct BootTester {
    ctx: TestContext,
}

impl BootTester {
    pub fn new(ctx: TestContext) -> Self {
        Self { ctx }
    }

    pub async fn test_qemu_boots(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "qemu_boots";

        info!("Starting test: {}", test_name);

        let mut qemu = match QemuInstance::spawn(
            &self.ctx.iso_path,
            self.ctx.qemu_config.clone(),
            self.ctx.output_dir.clone(),
        )
        .await
        {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Failed to spawn QEMU: {}", e),
                );
            }
        };

        match qemu.wait_for_boot(self.ctx.boot_timeout.as_secs()).await {
            Ok(_) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::passed(test_name, duration)
                    .with_logs(logs)
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("Boot failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_runit_stage1(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "runit_stage1";

        info!("Starting test: {}", test_name);

        let mut qemu = match QemuInstance::spawn(
            &self.ctx.iso_path,
            self.ctx.qemu_config.clone(),
            self.ctx.output_dir.clone(),
        )
        .await
        {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Failed to spawn QEMU: {}", e),
                );
            }
        };

        match qemu.wait_for_boot(self.ctx.boot_timeout.as_secs()).await {
            Ok(_) => {
                let output = qemu.get_serial_output().await.unwrap_or_default();
                let combined = output.join("\n");

                let checks = vec![
                    ("runit stage 1", combined.contains("runit stage 1")),
                    ("runit-init", combined.contains("runit-init") || combined.contains("init: ")),
                    ("/etc/runit/1", combined.contains("/etc/runit/1") || combined.contains("stage 1")),
                ];

                let mut passed = true;
                let mut messages = Vec::new();

                for (name, check) in checks {
                    if check {
                        messages.push(format!("✓ {}", name));
                    } else {
                        passed = false;
                        messages.push(format!("✗ {}", name));
                    }
                }

                let _ = qemu.shutdown().await;

                if passed {
                    let logs = qemu.get_serial_output().await.unwrap_or_default();
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(logs)
                } else {
                    let logs = qemu.get_serial_output().await.unwrap_or_default();
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("Runit stage 1 checks failed: {}", messages.join(", ")),
                    )
                    .with_logs(logs)
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("Boot failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_services_start(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "services_start";

        info!("Starting test: {}", test_name);

        let mut qemu = match QemuInstance::spawn(
            &self.ctx.iso_path,
            self.ctx.qemu_config.clone(),
            self.ctx.output_dir.clone(),
        )
        .await
        {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Failed to spawn QEMU: {}", e),
                );
            }
        };

        match qemu.wait_for_boot(self.ctx.boot_timeout.as_secs()).await {
            Ok(_) => {
                let output = qemu.get_serial_output().await.unwrap_or_default();
                let combined = output.join("\n");

                let service_checks = vec![
                    ("udevd", combined.contains("udevd") || combined.contains("systemd-udevd")),
                    ("dhcpcd", combined.contains("dhcpcd") || combined.contains("DHCP client")),
                    ("runit services", combined.contains("runsvdir") || combined.contains("service/")),
                ];

                let mut passed = true;
                let mut messages = Vec::new();

                for (name, check) in service_checks {
                    if check {
                        messages.push(format!("✓ {}", name));
                    } else {
                        passed = false;
                        messages.push(format!("✗ {}", name));
                    }
                }

                let _ = qemu.shutdown().await;

                let logs = qemu.get_serial_output().await.unwrap_or_default();

                if passed {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(logs)
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("Service checks failed: {}", messages.join(", ")),
                    )
                    .with_logs(logs)
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("Boot failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_login_prompt(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "login_prompt";

        info!("Starting test: {}", test_name);

        let mut qemu = match QemuInstance::spawn(
            &self.ctx.iso_path,
            self.ctx.qemu_config.clone(),
            self.ctx.output_dir.clone(),
        )
        .await
        {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Failed to spawn QEMU: {}", e),
                );
            }
        };

        match qemu.wait_for_login_prompt(self.ctx.boot_timeout.as_secs()).await {
            Ok(_) => {
                let output = qemu.get_serial_output().await.unwrap_or_default();
                let combined = output.join("\n");

                let has_login = combined.contains("login:") || combined.contains("Login:") || combined.contains("RUSTOS login:");

                let _ = qemu.shutdown().await;

                let logs = qemu.get_serial_output().await.unwrap_or_default();

                if has_login {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(logs)
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        "Login prompt not found in output".to_string(),
                    )
                    .with_logs(logs)
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("Login prompt wait failed: {}", e))
                    .with_logs(logs)
            }
        }
    }
}