use anyhow::{Context, Result};
use async_process::Command;
use futures::AsyncReadExt;
use image::GenericImageView;
use qmp::{Client, Endpoint};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{debug, info, warn};
use uuid::Uuid;

pub mod boot_test;
pub use boot_test::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QemuConfig {
    pub kvm: bool,
    pub memory_mb: usize,
    pub cpus: usize,
    pub monitor_socket: Option<PathBuf>,
    pub serial_port: Option<u16>,
    pub vnc_port: Option<u16>,
    pub extra_args: Vec<String>,
    pub firmware: Option<PathBuf>,
    pub disk_image: Option<PathBuf>,
    pub enable_vnc: bool,
    pub enable_kvm: bool,
}

impl Default for QemuConfig {
    fn default() -> Self {
        Self {
            kvm: true,
            memory_mb: 2048,
            cpus: 2,
            monitor_socket: None,
            serial_port: None,
            vnc_port: None,
            extra_args: vec![],
            firmware: None,
            disk_image: None,
            enable_vnc: false,
            enable_kvm: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmState {
    pub id: Uuid,
    pub status: VmStatus,
    pub pid: Option<u32>,
    pub monitor_path: PathBuf,
    pub serial_log: PathBuf,
    pub screenshot_dir: PathBuf,
    pub start_time: std::time::SystemTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum VmStatus {
    Starting,
    Running,
    Stopped,
    Error(String),
}

#[derive(Debug)]
pub struct QemuInstance {
    pub state: VmState,
    pub process: Option<async_process::Child>,
    pub monitor: Option<Client>,
    pub config: QemuConfig,
    pub serial_buffer: Vec<String>,
    pub performance_metrics: PerformanceMetrics,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PerformanceMetrics {
    pub boot_time_ms: Option<u64>,
    pub memory_usage_mb: Option<u64>,
    pub cpu_usage_percent: Option<f64>,
    pub disk_read_mb: Option<u64>,
    pub disk_write_mb: Option<u64>,
    pub network_rx_mb: Option<u64>,
    pub network_tx_mb: Option<u64>,
}

impl QemuInstance {
    pub async fn spawn(
        iso_path: &Path,
        config: QemuConfig,
        screenshot_dir: PathBuf,
    ) -> Result<Self> {
        let id = Uuid::new_v4();
        let monitor_socket = config.monitor_socket.clone().unwrap_or_else(|| {
            std::env::temp_dir().join(format!("qemu-monitor-{}.sock", id))
        });

        let serial_file = screenshot_dir.join(format!("serial-{}.log", id));
        let pid_file = screenshot_dir.join(format!("qemu-{}.pid", id));

        std::fs::create_dir_all(&screenshot_dir).context("Failed to create screenshot directory")?;

        let mut args = vec![
            "-machine".to_string(),
            "q35,accel=kvm:tcg".to_string(),
            "-cpu".to_string(),
            "host".to_string(),
            "-m".to_string(),
            config.memory_mb.to_string(),
            "-smp".to_string(),
            config.cpus.to_string(),
            "-drive".to_string(),
            format!("file={},format=raw,if=virtio", iso_path.display()),
            "-netdev".to_string(),
            "user,id=net0,hostfwd=tcp::2222-:22".to_string(),
            "-device".to_string(),
            "virtio-net-pci,netdev=net0".to_string(),
            "-monitor".to_string(),
            format!("unix:{},server=on,wait=off", monitor_socket.display()),
            "-serial".to_string(),
            format!("file:{}", serial_file.display()),
            "-pidfile".to_string(),
            pid_file.display().to_string(),
            "-display".to_string(),
            "none".to_string(),
            "-no-reboot".to_string(),
            "-daemonize".to_string(),
        ];

        if config.enable_kvm && cfg!(target_os = "linux") {
            args[1] = "kvm".to_string();
        } else {
            args[1] = "tcg".to_string();
        }

        if config.enable_vnc {
            let vnc_port = config.vnc_port.unwrap_or(5900);
            args.push("-vnc".to_string());
            args.push(format!(":{vnc_port}"));
        }

        if let Some(firmware) = &config.firmware {
            args.push("-bios".to_string());
            args.push(firmware.display().to_string());
        }

        args.extend(config.extra_args.clone());

        info!("Starting QEMU with args: {:?}", args);

        let mut cmd = Command::new("qemu-system-x86_64");
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().context("Failed to spawn QEMU")?;

        sleep(Duration::from_millis(500)).await;

        let mut stderr = child.stderr.take().context("No stderr")?;
        let mut stderr_lines = Vec::new();
        let mut buf = Vec::new();
        stderr.read_to_end(&mut buf).await?;
        for line in String::from_utf8_lossy(&buf).lines() {
            stderr_lines.push(line.trim().to_string());
        }
        if !stderr_lines.is_empty() {
            warn!("QEMU stderr: {:?}", stderr_lines);
        }

        let endpoint = Endpoint::unix(&monitor_socket);
        let monitor = Client::connect(endpoint)
            .await
            .context("Failed to connect to QMP monitor")?;

        monitor
            .execute::<_, ()>("qmp_capabilities", Option::<Value>::None)
            .await
            .context("QMP capabilities handshake failed")?;

        let state = VmState {
            id,
            status: VmStatus::Running,
            pid: Some(child.id()),
            monitor_path: monitor_socket,
            serial_log: serial_file.clone(),
            screenshot_dir: screenshot_dir.clone(),
            start_time: std::time::SystemTime::now(),
        };

        info!("QEMU started with ID: {}", id);

        Ok(Self {
            state,
            process: Some(child),
            monitor: Some(monitor),
            config,
            serial_buffer: Vec::new(),
            performance_metrics: PerformanceMetrics::default(),
        })
    }

    pub async fn send_monitor_command(&mut self, command: &str, args: Option<Value>) -> Result<Value> {
        if let Some(monitor) = &mut self.monitor {
            let result = monitor.execute(command, args).await?;
            Ok(result)
        } else {
            anyhow::bail!("QMP monitor not connected")
        }
    }

    pub async fn screenshot(&mut self, name: &str) -> Result<PathBuf> {
        let path = self.state.screenshot_dir.join(format!("{}-{}.ppm", self.state.id, name));
        self.send_monitor_command("screendump", Some(serde_json::json!({ "filename": path.display().to_string() })))
            .await?;
        Ok(path)
    }

    pub async fn screenshot_png(&mut self, name: &str) -> Result<PathBuf> {
        let ppm_path = self.screenshot(name).await?;
        let png_path = ppm_path.with_extension("png");

        let img = image::open(&ppm_path)?;
        img.save(&png_path)?;

        std::fs::remove_file(&ppm_path).ok();

        Ok(png_path)
    }

    pub async fn compare_screenshot(
        &mut self,
        name: &str,
        expected_path: &Path,
        threshold: f32,
    ) -> Result<bool> {
        let actual_path = self.screenshot_png(name).await?;

        let expected_img = image::open(expected_path)?;
        let actual_img = image::open(&actual_path)?;

        if expected_img.dimensions() != actual_img.dimensions() {
            warn!("Screenshot dimensions differ: expected {:?}, actual {:?}",
                expected_img.dimensions(), actual_img.dimensions());
            return Ok(false);
        }

        let expected_rgb = expected_img.to_rgb8();
        let actual_rgb = actual_img.to_rgb8();

        let mut diff_pixels = 0u64;
        let total_pixels = (expected_rgb.width() * expected_rgb.height()) as u64;

        for (expected_pixel, actual_pixel) in expected_rgb.pixels().zip(actual_rgb.pixels()) {
            let dr = (expected_pixel[0] as i16 - actual_pixel[0] as i16).abs() as u16;
            let dg = (expected_pixel[1] as i16 - actual_pixel[1] as i16).abs() as u16;
            let db = (expected_pixel[2] as i16 - actual_pixel[2] as i16).abs() as u16;

            let diff = ((dr as u32 + dg as u32 + db as u32) / 3) as u8;
            if diff > (255.0 * threshold) as u8 {
                diff_pixels += 1;
            }
        }

        let diff_ratio = diff_pixels as f32 / total_pixels as f32;
        Ok(diff_ratio < threshold)
    }

    pub async fn get_serial_output(&mut self) -> Result<Vec<String>> {
        let serial_file = &self.state.serial_log;
        if serial_file.exists() {
            let content = tokio::fs::read_to_string(serial_file).await?;
            self.serial_buffer = content.lines().map(|s| s.to_string()).collect();
        }
        Ok(self.serial_buffer.clone())
    }

    pub async fn tail_serial(&mut self, lines: usize) -> Result<Vec<String>> {
        let output = self.get_serial_output().await?;
        Ok(output.into_iter().rev().take(lines).rev().collect())
    }

    pub async fn wait_for_boot(&mut self, timeout_secs: u64) -> Result<Duration> {
        let start = std::time::Instant::now();
        let timeout_duration = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout_duration {
                anyhow::bail!("Boot timeout after {} seconds", timeout_secs);
            }

            let output = self.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("runit stage 1") || combined.contains("Welcome to RUSTOS") {
                info!("Boot detected: runit stage 1 reached");
                self.performance_metrics.boot_time_ms = Some(start.elapsed().as_millis() as u64);
                return Ok(start.elapsed());
            }

            if combined.contains("Kernel panic") || combined.contains("panic:") {
                anyhow::bail!("Kernel panic detected during boot");
            }

            sleep(Duration::from_millis(500)).await;
        }
    }

    pub async fn wait_for_login_prompt(&mut self, timeout_secs: u64) -> Result<()> {
        let start = std::time::Instant::now();
        let timeout_duration = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout_duration {
                anyhow::bail!("Login prompt timeout after {} seconds", timeout_secs);
            }

            let output = self.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains("login:") || combined.contains("Login:") || combined.contains("RUSTOS login:") {
                info!("Login prompt detected");
                return Ok(());
            }

            sleep(Duration::from_millis(500)).await;
        }
    }

    pub async fn wait_for_pattern(&mut self, pattern: &str, timeout_secs: u64) -> Result<()> {
        let start = std::time::Instant::now();
        let timeout_duration = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout_duration {
                anyhow::bail!("Pattern '{}' not found within {} seconds", pattern, timeout_secs);
            }

            let output = self.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.contains(pattern) {
                debug!("Pattern '{}' found", pattern);
                return Ok(());
            }

            sleep(Duration::from_millis(500)).await;
        }
    }

    pub async fn execute_command(&mut self, cmd: &str, timeout_secs: u64) -> Result<String> {
        let serial_file = &self.state.serial_log;
        let _initial_size = serial_file.metadata().map(|m| m.len()).unwrap_or(0);

        self.send_keys(cmd).await?;

        sleep(Duration::from_millis(100)).await;

        let mut last_output = String::new();
        let start = std::time::Instant::now();
        let timeout_duration = Duration::from_secs(timeout_secs);

        loop {
            if start.elapsed() > timeout_duration {
                anyhow::bail!("Command timeout after {} seconds", timeout_secs);
            }

            let output = self.get_serial_output().await?;
            let combined = output.join("\n");

            if combined.len() > last_output.len() {
                let new_output = &combined[last_output.len()..];
                if new_output.contains("$ ") || new_output.contains("# ") || new_output.contains("> ") {
                    return Ok(combined);
                }
                last_output = combined;
            }

            sleep(Duration::from_millis(200)).await
        }
    }

    pub async fn send_keys(&mut self, keys: &str) -> Result<()> {
        let key_sequence: Vec<String> = keys.chars().map(|c| c.to_string()).collect();
        self.send_monitor_command("send-key", Some(serde_json::json!({ "keys": key_sequence })))
            .await?;
        Ok(())
    }

    pub async fn send_key(&mut self, key: &str) -> Result<()> {
        self.send_monitor_command("send-key", Some(serde_json::json!({ "keys": [key] })))
            .await?;
        Ok(())
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        info!("Shutting down QEMU instance {}", self.state.id);

        if let Some(monitor) = &mut self.monitor {
            let _: () = monitor.execute("quit", Option::<Value>::None).await.unwrap_or(());
        }

        if let Some(mut process) = self.process.take() {
            let _ = process.kill();
            let _ = process.status().await;
        }

        self.state.status = VmStatus::Stopped;
        Ok(())
    }

    pub async fn reboot(&mut self) -> Result<Duration> {
        info!("Rebooting QEMU instance {}", self.state.id);

        if let Some(monitor) = &mut self.monitor {
            let _: () = monitor.execute("system_reset", Option::<Value>::None).await.unwrap_or(());
        }

        sleep(Duration::from_secs(2)).await;

        self.state.start_time = std::time::SystemTime::now();
        self.wait_for_boot(120).await
    }

    pub async fn get_vm_info(&mut self) -> Result<VmInfo> {
        let version: Value = self.send_monitor_command("query-version", None).await?;
        let status: Value = self.send_monitor_command("query-status", None).await?;
        let kvm: Value = self.send_monitor_command("query-kvm", None).await?;
        let mem: Value = self.send_monitor_command("query-memory-size-summary", None).await?;

        Ok(VmInfo {
            version: serde_json::from_value(version).unwrap_or_default(),
            status: serde_json::from_value(status).unwrap_or_default(),
            kvm_enabled: serde_json::from_value(kvm).unwrap_or_default(),
            memory: serde_json::from_value(mem).unwrap_or_default(),
        })
    }

    pub async fn collect_performance_metrics(&mut self) -> Result<PerformanceMetrics> {
        let mut metrics = self.performance_metrics.clone();

        if let Ok(info) = self.get_vm_info().await {
            if let Some(mem) = info.memory.get("memory").and_then(|v| v.as_u64()) {
                metrics.memory_usage_mb = Some(mem / 1024 / 1024);
            }
        }

        self.performance_metrics = metrics.clone();
        Ok(metrics)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VmInfo {
    pub version: QemuVersion,
    pub status: QemuStatus,
    pub kvm_enabled: bool,
    pub memory: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QemuVersion {
    pub qemu: VersionInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionInfo {
    pub major: u32,
    pub minor: u32,
    pub micro: u32,
    pub package: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QemuStatus {
    pub running: bool,
    pub singlestep: bool,
    pub status: String,
}

impl Drop for QemuInstance {
    fn drop(&mut self) {
        if self.process.is_some() {
            let _ = tokio::runtime::Handle::try_current().map(|h| {
                h.block_on(async {
                    let _ = self.shutdown().await;
                })
            });
        }
    }
}

pub async fn check_kvm_available() -> bool {
    Path::new("/dev/kvm").exists()
}

pub async fn get_qemu_version() -> Result<String> {
    let output = Command::new("qemu-system-x86_64")
        .arg("--version")
        .output()
        .await?;
    Ok(String::from_utf8_lossy(&output.stdout).lines().next().unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_qemu_config_default() {
        let config = QemuConfig::default();
        assert_eq!(config.memory_mb, 2048);
        assert_eq!(config.cpus, 2);
        assert!(config.kvm);
    }
}