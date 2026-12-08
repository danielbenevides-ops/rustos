use anyhow::{Context, Result};
use rustos_qemu_controller::{QemuConfig as QemuCtrlConfig, QemuInstance};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{debug, info};

pub struct BenchmarkQemu {
    instance: QemuInstance,
    boot_start: std::time::Instant,
}

impl BenchmarkQemu {
    pub async fn spawn(
        iso_path: &PathBuf,
        memory_mb: usize,
        cpus: usize,
        kvm: bool,
        output_dir: &PathBuf,
        firmware: Option<PathBuf>,
    ) -> Result<Self> {
        let config = QemuCtrlConfig {
            memory_mb,
            cpus,
            kvm,
            enable_kvm: kvm,
            firmware,
            ..Default::default()
        };

        let instance = QemuInstance::spawn(iso_path, config, output_dir.clone())
            .await
            .context("Failed to spawn QEMU instance")?;

        Ok(Self {
            instance,
            boot_start: std::time::Instant::now(),
        })
    }

    pub async fn wait_for_grub(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("GRUB timeout after {} seconds", timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("GRUB") || combined.contains("grub>") {
                info!("GRUB detected");
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn wait_for_kernel(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("Kernel boot timeout after {} seconds", timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("Linux version") || combined.contains("Booting Linux") {
                info!("Kernel started");
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn wait_for_initramfs(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("Initramfs timeout after {} seconds", timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("initramfs") || combined.contains("init:") || combined.contains("Starting init") {
                info!("Initramfs started");
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn wait_for_runit_stage1(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("Runit stage 1 timeout after {} seconds", timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("runit stage 1") || combined.contains("runsvdir") {
                info!("Runit stage 1 started");
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn wait_for_service(&mut self, service: &str, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);
        let pattern = format!("Starting {} ", service);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("Service {} timeout after {} seconds", service, timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains(&pattern) || combined.contains(&format!("{} started", service)) {
                info!("Service {} started", service);
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn wait_for_login_prompt(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("Login prompt timeout after {} seconds", timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("login:") || combined.contains("Login:") || combined.contains("RUSTOS login:") {
                info!("Login prompt detected");
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn wait_for_desktop(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout {
                anyhow::bail!("Desktop timeout after {} seconds", timeout_secs);
            }

            let output = self.instance.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("niri") || combined.contains("waybar") || combined.contains("foot") || combined.contains("yamiwall") {
                info!("Desktop environment detected");
                return Ok(start.elapsed());
            }

            sleep(Duration::from_millis(500)).await;
        }
    }

    pub async fn login(&mut self, username: &str, password: Option<&str>) -> Result<()> {
        info!("Logging in as {}", username);
        self.instance.execute_command(&format!("{}\n", username), 10).await?;
        if let Some(pwd) = password {
            self.instance.execute_command(&format!("{}\n", pwd), 10).await?;
        } else {
            self.instance.execute_command("\n", 5).await?;
        }
        Ok(())
    }

    pub async fn execute_command(&mut self, cmd: &str, timeout_secs: u64) -> Result<String> {
        debug!("Executing: {}", cmd.trim());
        self.instance.execute_command(cmd, timeout_secs).await
    }

    pub async fn collect_memory_metrics(&mut self) -> Result<Option<u64>> {
        if let Ok(metrics) = self.instance.collect_performance_metrics().await {
            Ok(metrics.memory_usage_mb)
        } else {
            Ok(None)
        }
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        self.instance.shutdown().await
    }

    pub async fn reboot(&mut self) -> Result<Duration> {
        self.instance.reboot().await
    }
}

pub async fn check_kvm_available() -> bool {
    rustos_qemu_controller::check_kvm_available().await
}