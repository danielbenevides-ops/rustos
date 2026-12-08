use anyhow::Result;
use std::path::PathBuf;
use tracing::info;

pub fn init_logging(level: &str) {
    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(level))
        .unwrap();

    fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}

pub fn ensure_output_dir(path: &PathBuf) -> Result<()> {
    if !path.exists() {
        std::fs::create_dir_all(path)?;
        info!("Created output directory: {}", path.display());
    }
    Ok(())
}

pub fn validate_iso(iso_path: &PathBuf) -> Result<()> {
    if !iso_path.exists() {
        anyhow::bail!("ISO not found at: {}", iso_path.display());
    }

    let metadata = std::fs::metadata(iso_path)?;
    if metadata.len() == 0 {
        anyhow::bail!("ISO file is empty: {}", iso_path.display());
    }

    info!("Validated ISO: {} ({} MB)", iso_path.display(), metadata.len() / 1024 / 1024);
    Ok(())
}

pub fn check_qemu_available() -> Result<()> {
    let output = std::process::Command::new("qemu-system-x86_64")
        .arg("--version")
        .output()?;

    if !output.status.success() {
        anyhow::bail!("qemu-system-x86_64 not found or failed to execute");
    }

    let version = String::from_utf8_lossy(&output.stdout);
    info!("QEMU version: {}", version.lines().next().unwrap_or("unknown"));
    Ok(())
}

pub fn check_kvm_available() -> bool {
    std::path::Path::new("/dev/kvm").exists()
}

pub fn format_duration_ms(ms: f64) -> String {
    if ms < 1000.0 {
        format!("{:.2} ms", ms)
    } else if ms < 60000.0 {
        format!("{:.2} s", ms / 1000.0)
    } else {
        format!("{:.2} min", ms / 60000.0)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub async fn wait_for_ssh(port: u16, timeout_secs: u64) -> Result<()> {
    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(timeout_secs);

    loop {
        if start.elapsed() > timeout {
            anyhow::bail!("SSH connection timeout after {} seconds", timeout_secs);
        }

        // Try to connect to SSH port
        if let Ok(_) = tokio::net::TcpStream::connect(format!("127.0.0.1:{}", port)).await {
            return Ok(());
        }

        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}