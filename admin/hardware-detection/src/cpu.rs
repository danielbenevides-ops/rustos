use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    pub vendor: String,
    pub model: String,
    pub cores: usize,
    pub threads: usize,
    pub frequency: u64,
    pub max_frequency: u64,
    pub cache: Vec<CacheInfo>,
    pub flags: Vec<String>,
    pub microcode: String,
    pub bogomips: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheInfo {
    pub level: u32,
    pub type_: String,
    pub size: String,
    pub ways: u32,
    pub line_size: u32,
    pub sets: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuTopology {
    pub packages: usize,
    pub cores_per_package: usize,
    pub threads_per_core: usize,
    pub topology: Vec<CpuCore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuCore {
    pub cpu: usize,
    pub core: usize,
    pub package: usize,
    pub thread: usize,
}

pub struct CpuManager;

impl CpuManager {
    pub fn new() -> Self {
        Self
    }

    pub fn get_info(&self) -> Result<String> {
        let sys = System::new_all();
        let cpus = sys.cpus();
        
        if cpus.is_empty() {
            return Ok("No CPU info available".to_string());
        }

        let cpu = &cpus[0];
        let mut out = String::new();
        
        out.push_str(&format!("Vendor:       {}\n", cpu.vendor_id()));
        out.push_str(&format!("Model:        {}\n", cpu.brand()));
        out.push_str(&format!("Cores:        {}\n", cpus.len()));
        out.push_str(&format!("Frequency:    {} MHz\n", cpu.frequency()));
        out.push_str(&format!("Max Frequency: {} MHz\n", sys.cpus().iter().map(|c| c.frequency()).max().unwrap_or(0)));

        // Read from /proc/cpuinfo for more details
        if let Ok(content) = fs::read_to_string("/proc/cpuinfo") {
            for line in content.lines() {
                if line.starts_with("flags") {
                    let flags: Vec<&str> = line.split(':').nth(1).unwrap_or("").split_whitespace().collect();
                    out.push_str(&format!("Flags:        {}\n", flags.join(" ")));
                } else if line.starts_with("cache size") {
                    out.push_str(&format!("Cache:        {}\n", line.split(':').nth(1).unwrap_or("").trim()));
                } else if line.starts_with("microcode") {
                    out.push_str(&format!("Microcode:    {}\n", line.split(':').nth(1).unwrap_or("").trim()));
                } else if line.starts_with("bogomips") {
                    out.push_str(&format!("Bogomips:     {}\n", line.split(':').nth(1).unwrap_or("").trim()));
                }
            }
        }

        Ok(out)
    }

    pub fn get_topology(&self) -> Result<String> {
        let output = Command::new("lscpu")
            .args(["-e=CPU,CORE,SOCKET,BOOK,DRAWER,NODE"])
            .output()
            .context("Failed to run lscpu")?;

        if !output.status.success() {
            anyhow::bail!("lscpu failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn get_cache(&self) -> Result<String> {
        let output = Command::new("lscpu")
            .args(["-C"])
            .output()
            .context("Failed to run lscpu -C")?;

        if !output.status.success() {
            anyhow::bail!("lscpu -C failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn get_frequency(&self) -> Result<String> {
        let output = Command::new("lscpu")
            .args(["-f"])
            .output()
            .context("Failed to run lscpu -f")?;

        if !output.status.success() {
            anyhow::bail!("lscpu -f failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl fmt::Display for CpuInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} ({} cores, {} threads) @ {} MHz", 
            self.vendor, self.model, self.cores, self.threads, self.frequency)
    }
}

impl fmt::Display for CpuTopology {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Packages: {}, Cores per package: {}, Threads per core: {}", 
            self.packages, self.cores_per_package, self.threads_per_core)
    }
}

use std::fmt;