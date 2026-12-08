use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use toml;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkConfig {
    pub profiles: Vec<ProfileConfig>,
    pub iterations: usize,
    pub qemu: QemuConfig,
    pub output: OutputConfig,
    pub benchmarks: BenchmarkSelection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub name: String,
    pub iso_path: PathBuf,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QemuConfig {
    pub memory_mb: usize,
    pub cpus: usize,
    pub kvm: bool,
    pub timeout_secs: u64,
    pub firmware: Option<PathBuf>,
}

impl Default for QemuConfig {
    fn default() -> Self {
        Self {
            memory_mb: 4096,
            cpus: 4,
            kvm: true,
            timeout_secs: 300,
            firmware: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    pub directory: PathBuf,
    pub json: bool,
    pub csv: bool,
    pub markdown: bool,
    pub charts: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            directory: PathBuf::from("/h/rustos/benchmarks/results"),
            json: true,
            csv: true,
            markdown: true,
            charts: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkSelection {
    pub boot_time: bool,
    pub package_mgmt: bool,
    pub memory_usage: bool,
    pub disk_io: bool,
    pub all: bool,
}

impl Default for BenchmarkSelection {
    fn default() -> Self {
        Self {
            boot_time: true,
            package_mgmt: true,
            memory_usage: true,
            disk_io: true,
            all: false,
        }
    }
}

impl BenchmarkConfig {
    pub fn default_profiles() -> Vec<ProfileConfig> {
        vec![
            ProfileConfig {
                name: "test-minimal".to_string(),
                iso_path: PathBuf::from("/h/rustos/build/iso/rustos-live-test-minimal.iso"),
                description: "Minimal test profile".to_string(),
            },
            ProfileConfig {
                name: "base".to_string(),
                iso_path: PathBuf::from("/h/rustos/build/iso/rustos-live-base.iso"),
                description: "Base RUSTOS system with runit".to_string(),
            },
            ProfileConfig {
                name: "desktop".to_string(),
                iso_path: PathBuf::from("/h/rustos/build/iso/rustos-live-desktop.iso"),
                description: "RUSTOS with niri, waybar, foot".to_string(),
            },
            ProfileConfig {
                name: "dev".to_string(),
                iso_path: PathBuf::from("/h/rustos/build/iso/rustos-live-dev.iso"),
                description: "RUSTOS development profile with build tools".to_string(),
            },
        ]
    }

    pub fn load_or_default(path: Option<&PathBuf>) -> Result<Self> {
        if let Some(p) = path {
            if p.exists() {
                let content = std::fs::read_to_string(p)?;
                return Ok(toml::from_str(&content)?);
            }
        }
        Ok(Self::default())
    }

    pub fn default() -> Self {
        Self {
            profiles: Self::default_profiles(),
            iterations: 5,
            qemu: QemuConfig::default(),
            output: OutputConfig::default(),
            benchmarks: BenchmarkSelection::default(),
        }
    }
}