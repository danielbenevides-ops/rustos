use anyhow::Result;
use std::time::Instant;
use tracing::info;

use rustos_qemu_controller::QemuInstance;
use crate::{TestContext, TestResult};

pub struct NetworkTester {
    ctx: TestContext,
}

impl NetworkTester {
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

    pub async fn test_dhcpcd_gets_ip(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "dhcpcd_gets_ip";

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

        let output = match qemu.execute_command("ip addr show eth0\n", 30).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("ip addr failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let has_ip = output.contains("inet ") && !output.contains("127.0.0.1");

        let dhcpcd_output = match qemu.execute_command("ps aux | grep dhcpcd\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };
        let dhcpcd_running = dhcpcd_output.contains("dhcpcd");

        let _ = qemu.shutdown().await;

        if has_ip && dhcpcd_running {
            TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        } else {
            let mut msg = Vec::new();
            if !has_ip {
                msg.push("No IP address assigned to eth0");
            }
            if !dhcpcd_running {
                msg.push("dhcpcd not running");
            }
            TestResult::failed(test_name, start.elapsed(), msg.join("; "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_dns_resolution(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "dns_resolution";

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

        qemu.execute_command("sleep 5\n", 10).await.ok();

        let output = match qemu.execute_command("getent hosts google.com\n", 30).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("getent hosts failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let resolved = output.contains("google.com") && !output.trim().is_empty();

        let resolv_output = match qemu.execute_command("cat /etc/resolv.conf\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };
        let has_nameserver = resolv_output.contains("nameserver");

        let _ = qemu.shutdown().await;

        if resolved && has_nameserver {
            TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        } else {
            let mut msg = Vec::new();
            if !resolved {
                msg.push("DNS resolution failed for google.com");
            }
            if !has_nameserver {
                msg.push("No nameserver in /etc/resolv.conf");
            }
            TestResult::failed(test_name, start.elapsed(), msg.join("; "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_http_fetch(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "http_fetch";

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
        qemu.execute_command("xbps-install -y curl\n", 120).await.ok();

        let output = match qemu.execute_command(
            "curl -s -o /dev/null -w '%{http_code}' --max-time 30 http://httpbin.org/get\n",
            60,
        ).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("curl failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let status_code = output.trim().parse::<u16>().unwrap_or(0);
        let success = status_code == 200;

        let https_output = match qemu.execute_command(
            "curl -s -o /dev/null -w '%{http_code}' --max-time 30 https://httpbin.org/get\n",
            60,
        ).await {
            Ok(o) => o.trim().parse::<u16>().unwrap_or(0),
            Err(_) => 0,
        };
        let https_success = https_output == 200;

        let _ = qemu.shutdown().await;

        if success {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if https_success {
                result.logs.push("HTTPS also works".to_string());
            } else {
                result.logs.push("HTTPS failed (may be expected)".to_string());
            }
            result
        } else {
            TestResult::failed(
                test_name,
                start.elapsed(),
                format!("HTTP fetch failed with status {}", status_code),
            )
            .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }
}