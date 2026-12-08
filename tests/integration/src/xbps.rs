use anyhow::Result;
use std::time::Instant;
use tracing::info;

use rustos_qemu_controller::QemuInstance;
use crate::{TestContext, TestResult};

pub struct XbpsTester {
    ctx: TestContext,
}

impl XbpsTester {
    pub fn new(ctx: TestContext) -> Self {
        Self { ctx }
    }

    async fn boot_and_login(&self) -> Result<QemuInstance> {
        let mut qemu = QemuInstance::spawn(
            &self.ctx.iso_path,
            self.ctx.qemu_config.clone(),
            self.ctx.output_dir.clone(),
        )
        .await?;

        qemu.wait_for_boot(self.ctx.boot_timeout.as_secs()).await?;
        qemu.wait_for_login_prompt(self.ctx.boot_timeout.as_secs()).await?;

        qemu.execute_command("root\n", 10).await?;
        qemu.execute_command("\n", 5).await?;

        Ok(qemu)
    }

    pub async fn test_xbps_sync(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "xbps_sync";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        match qemu.execute_command("xbps-install -S\n", 60).await {
            Ok(output) => {
                let success = output.contains("Updating") || output.contains("already up to date") || output.contains("Repository");
                let _ = qemu.shutdown().await;

                if success {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("xbps-install -S did not succeed: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-install -S failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_xbps_install(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "xbps_install";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        qemu.execute_command("xbps-install -S\n", 60).await.ok();

        match qemu.execute_command("xbps-install -y curl\n", 120).await {
            Ok(output) => {
                let success = output.contains("curl") && (output.contains("installed") || output.contains("upgraded"));
                let _ = qemu.shutdown().await;

                if success {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("xbps-install curl did not succeed: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-install curl failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_xbps_remove(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "xbps_remove";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        qemu.execute_command("xbps-install -y curl\n", 120).await.ok();

        match qemu.execute_command("xbps-remove -y curl\n", 60).await {
            Ok(output) => {
                let success = output.contains("curl") && output.contains("removed");
                let _ = qemu.shutdown().await;

                if success {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("xbps-remove curl did not succeed: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-remove curl failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_xbps_query(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "xbps_query";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        match qemu.execute_command("xbps-query -l\n", 30).await {
            Ok(output) => {
                let lines: Vec<&str> = output.lines().collect();
                let pkg_count = lines.iter().filter(|l| l.starts_with("ii ")).count();
                let _ = qemu.shutdown().await;

                if pkg_count > 0 {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                        .with_screenshots(vec![])
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("xbps-query -l returned no packages (got {} lines)", lines.len()),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-query -l failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_xbps_pkgdb_check(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "xbps_pkgdb_check";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        match qemu.execute_command("xbps-pkgdb -a --checks files,dependencies\n", 120).await {
            Ok(output) => {
                let has_errors = output.contains("ERROR") || output.contains("error:");
                let has_warnings = output.contains("WARNING") || output.contains("warning:");
                let _ = qemu.shutdown().await;

                if !has_errors {
                    let msg = if has_warnings {
                        format!("pkgdb check passed with warnings: {}", output.lines().last().unwrap_or(""))
                    } else {
                        "pkgdb check passed cleanly".to_string()
                    };
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                        .with_logs(vec![msg])
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("pkgdb check found errors: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-pkgdb check failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_xbps_reconfigure(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "xbps_reconfigure";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        match qemu.execute_command("xbps-reconfigure -a -f\n", 120).await {
            Ok(output) => {
                let success = output.contains("reconfigured") || output.contains("done") || output.is_empty();
                let _ = qemu.shutdown().await;

                if success {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("xbps-reconfigure did not succeed: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-reconfigure failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_package_persists_after_reboot(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "package_persists_after_reboot";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        qemu.execute_command("xbps-install -S\n", 60).await.ok();
        qemu.execute_command("xbps-install -y vim\n", 120).await.ok();

        info!("Rebooting VM to test persistence...");
        match qemu.reboot().await {
            Ok(_) => {}
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, duration, format!("Reboot failed: {}", e))
                    .with_logs(logs);
            }
        }

        qemu.wait_for_login_prompt(self.ctx.boot_timeout.as_secs()).await.ok();
        qemu.execute_command("root\n", 10).await.ok();
        qemu.execute_command("\n", 5).await.ok();

        match qemu.execute_command("xbps-query vim\n", 30).await {
            Ok(output) => {
                let installed = output.contains("vim") && output.contains("ii");
                let _ = qemu.shutdown().await;

                if installed {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("Package vim not found after reboot: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("xbps-query after reboot failed: {}", e))
                    .with_logs(logs)
            }
        }
    }

    pub async fn test_config_persists_after_reboot(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "config_persists_after_reboot";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_and_login().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot/login failed: {}", e),
                );
            }
        };

        let test_config = "/etc/test-persistence.conf";
        let test_content = "RUSTOS_INTEGRATION_TEST=persisted\n";

        qemu.execute_command(&format!("echo '{}' > {}\n", test_content.trim(), test_config), 10).await.ok();
        qemu.execute_command(&format!("cat {}\n", test_config), 10).await.ok();

        info!("Rebooting VM to test config persistence...");
        match qemu.reboot().await {
            Ok(_) => {}
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, duration, format!("Reboot failed: {}", e))
                    .with_logs(logs);
            }
        }

        qemu.wait_for_login_prompt(self.ctx.boot_timeout.as_secs()).await.ok();
        qemu.execute_command("root\n", 10).await.ok();
        qemu.execute_command("\n", 5).await.ok();

        match qemu.execute_command(&format!("cat {}\n", test_config), 10).await {
            Ok(output) => {
                let persisted = output.contains("RUSTOS_INTEGRATION_TEST=persisted");
                let _ = qemu.shutdown().await;

                if persisted {
                    TestResult::passed(test_name, start.elapsed())
                        .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                } else {
                    TestResult::failed(
                        test_name,
                        start.elapsed(),
                        format!("Config not persisted after reboot: {}", output),
                    )
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default())
                }
            }
            Err(e) => {
                let duration = start.elapsed();
                let logs = qemu.get_serial_output().await.unwrap_or_default();
                let _ = qemu.shutdown().await;
                TestResult::failed(test_name, duration, format!("cat config after reboot failed: {}", e))
                    .with_logs(logs)
            }
        }
    }
}
