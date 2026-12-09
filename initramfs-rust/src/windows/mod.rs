//! Windows-Compatible Build Support
//!
//! Provides Windows-compatible build environment for testing initramfs

#[cfg(target_os = "windows")]
use anyhow::{Context, Result};
#[cfg(target_os = "windows")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "windows")]
use std::process::Command;
#[cfg(target_os = "windows")]
use std::fs;
#[cfg(target_os = "windows")]
use tempfile::TempDir;

#[cfg(target_os = "windows")]
pub struct WindowsBuilder {
    work_dir: TempDir,
    wsl_distro: Option<String>,
    qemu_path: Option<PathBuf>,
}

#[cfg(target_os = "windows")]
impl WindowsBuilder {
    pub fn new() -> Result<Self> {
        let work_dir = TempDir::new().context("Failed to create temp directory")?;
        
        // Detect WSL distro
        let wsl_distro = Self::detect_wsl_distro();
        
        // Detect QEMU
        let qemu_path = Self::detect_qemu();

        Ok(Self {
            work_dir,
            wsl_distro,
            qemu_path,
        })
    }

    fn detect_wsl_distro() -> Option<String> {
        if let Ok(output) = Command::new("wsl").args(["-l", "-q"]).output() {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines() {
                let line = line.trim();
                if !line.is_empty() && line != "docker-desktop" && line != "docker-desktop-data" {
                    return Some(line.to_string());
                }
            }
        }
        None
    }

    fn detect_qemu() -> Option<PathBuf> {
        // Check common QEMU installation paths on Windows
        let candidates = [
            r"C:\Program Files\qemu\qemu-system-x86_64.exe",
            r"C:\Program Files (x86)\qemu\qemu-system-x86_64.exe",
            r"C:\QEMU\qemu-system-x86_64.exe",
        ];

        for candidate in &candidates {
            let path = PathBuf::from(candidate);
            if path.exists() {
                return Some(path);
            }
        }

        // Check PATH
        if let Ok(output) = Command::new("where").arg("qemu-system-x86_64.exe").output() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str.lines().next().unwrap()));
            }
        }

        None
    }

    pub fn get_work_dir(&self) -> &Path {
        self.work_dir.path()
    }

    pub fn has_wsl(&self) -> bool {
        self.wsl_distro.is_some()
    }

    pub fn has_qemu(&self) -> bool {
        self.qemu_path.is_some()
    }

    pub fn get_qemu_path(&self) -> Option<&PathBuf> {
        self.qemu_path.as_ref()
    }

    // Build initramfs using WSL
    pub async fn build_in_wsl(&self, profile: &str, output: &Path) -> Result<()> {
        let distro = self.wsl_distro.as_ref()
            .context("WSL not available")?;

        // Copy profile and sources to WSL
        let wsl_work = format!("wsl -d {} -- ", distro);
        
        // Create build script
        let script = format!(r#"
set -e
cd /tmp/initramfs-build
cargo build --release --bin initramfs-gen
./target/release/initramfs-gen build {} -o {}
"#, profile, output.display());

        let script_path = self.work_dir.path().join("build.sh");
        fs::write(&script_path, script)?;

        // Run in WSL
        let mut cmd = Command::new("wsl");
        cmd.args(["-d", distro, "bash", "/tmp/initramfs-build/build.sh"]);
        
        let output = cmd.output().context("Failed to execute WSL build")?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("WSL build failed: {}", stderr);
        }

        Ok(())
    }

    // Test initramfs in QEMU
    pub async fn test_in_qemu(&self, initramfs: &Path, kernel: &Path, memory: u32) -> Result<()> {
        let qemu = self.qemu_path.as_ref()
            .context("QEMU not found. Install QEMU for Windows or use WSL.")?;

        let mut cmd = Command::new(qemu);
        cmd.args([
            "-machine", "q35,accel=whpx",
            "-cpu", "host",
            "-m", &format!("{}M", memory),
            "-kernel", kernel.to_str().unwrap(),
            "-initrd", initramfs.to_str().unwrap(),
            "-nographic",
            "-serial", "stdio",
            "-append", "console=ttyS0 earlyprintk=serial",
        ]);

        tracing::info!("Starting QEMU: {}", cmd.get_program().to_string_lossy());
        
        let mut child = cmd.spawn().context("Failed to start QEMU")?;
        
        // Wait for a bit then kill (for automated testing)
        std::thread::sleep(std::time::Duration::from_secs(10));
        child.kill().context("Failed to kill QEMU")?;
        
        let output = child.wait_with_output().context("Failed to wait for QEMU")?;
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        tracing::info!("QEMU output:\n{}", stdout);
        
        if stdout.contains("Kernel panic") || stdout.contains("PID: 0") {
            anyhow::bail!("Kernel panic detected in QEMU test");
        }

        Ok(())
    }

    // Cross-compile for Linux from Windows
    pub fn setup_cross_compile(&self) -> Result<()> {
        // Add musl target for static Linux binaries
        let output = Command::new("rustup")
            .args(["target", "add", "x86_64-unknown-linux-musl"])
            .output()?;
        
        if !output.status.success() {
            tracing::warn!("Failed to add musl target: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Check for musl-gcc
        if Command::new("where").arg("musl-gcc").output().is_err() {
            tracing::warn!("musl-gcc not found. Install musl-tools for static linking.");
        }

        Ok(())
    }

    // Create a portable build environment
    pub fn create_portable_env(&self, output_dir: &Path) -> Result<()> {
        fs::create_dir_all(output_dir)?;

        // Copy Rust toolchain config
        let rust_toolchain = r#"[toolchain]
channel = "stable"
components = ["rust-src", "rustfmt", "clippy"]
targets = ["x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc"]
profile = "minimal"
"#;
        fs::write(output_dir.join("rust-toolchain.toml"), rust_toolchain)?;

        // Create build script
        let build_script = r#"@echo off
REM Build initramfs-rust for Linux from Windows
REM Requires: rustup target add x86_64-unknown-linux-musl
REM           musl-gcc (from musl-tools or chocolatey)

cargo build --release --target x86_64-unknown-linux-musl --bin initramfs-gen
if %ERRORLEVEL% NEQ 0 exit /b %ERRORLEVEL%

echo Build successful!
echo Output: target\x86_64-unknown-linux-musl\release\initramfs-gen.exe
"#;
        fs::write(output_dir.join("build-windows.bat"), build_script)?;

        // Create PowerShell build script
        let ps_script = r#"# Build initramfs-rust for Linux from Windows
# Requires: rustup target add x86_64-unknown-linux-musl

$target = "x86_64-unknown-linux-musl"
cargo build --release --target $target --bin initramfs-gen
if ($LASTEXITCODE -ne 0) {
    Write-Error "Build failed"
    exit $LASTEXITCODE
}

Write-Host "Build successful!"
Write-Host "Output: target\$target\release\initramfs-gen.exe"
"#;
        fs::write(output_dir.join("build-windows.ps1"), ps_script)?;

        // Create cross-compile config
        let cargo_config = r#"
[target.x86_64-unknown-linux-musl]
linker = "musl-gcc"
runner = "qemu-x86_64"

[build]
target = "x86_64-unknown-linux-musl"
"#;
        fs::create_dir_all(output_dir.join(".cargo"))?;
        fs::write(output_dir.join(".cargo/config.toml"), cargo_config)?;

        Ok(())
    }
}

#[cfg(target_os = "windows")]
impl Default for WindowsBuilder {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

// Cross-platform test function
#[cfg(target_os = "windows")]
pub async fn test_in_qemu(initramfs: &str, kernel: &str, memory: u32) -> Result<()> {
    let builder = WindowsBuilder::new()?;
    builder.test_in_qemu(Path::new(initramfs), Path::new(kernel), memory).await
}

// Stub for non-Windows
#[cfg(not(target_os = "windows"))]
pub async fn test_in_qemu(_initramfs: &str, _kernel: &str, _memory: u32) -> anyhow::Result<()> {
    anyhow::bail!("QEMU testing only supported on Windows")
}

#[cfg(not(target_os = "windows"))]
pub struct WindowsBuilder;

#[cfg(not(target_os = "windows"))]
impl WindowsBuilder {
    pub fn new() -> anyhow::Result<Self> {
        anyhow::bail!("WindowsBuilder only available on Windows")
    }
}

#[cfg(test)]
mod tests {
    use super::WindowsBuilder;
    
    #[cfg(target_os = "windows")]
    #[test]
    fn test_windows_builder() {
        let builder = WindowsBuilder::new().unwrap();
        // Just verify it creates
        let _work_dir = builder.get_work_dir();
    }
}