use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PciDevice {
    pub slot: String,
    pub class: String,
    pub vendor: String,
    pub device: String,
    pub subsystem_vendor: String,
    pub subsystem_device: String,
    pub rev: String,
    pub driver: String,
    pub modules: String,
}

pub struct PciManager;

impl PciManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_devices(&self) -> Result<Vec<PciDevice>> {
        let output = Command::new("lspci")
            .args(["-nn"])
            .output()
            .context("Failed to run lspci")?;

        if !output.status.success() {
            anyhow::bail!("lspci failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut devices = Vec::new();

        for line in stdout.lines() {
            // 00:00.0 Host bridge [0600]: Intel Corporation Device [8086:4641] (rev 02)
            if let Some(dev) = self.parse_lspci_line(line) {
                devices.push(dev);
            }
        }

        Ok(devices)
    }

    fn parse_lspci_line(&self, line: &str) -> Option<PciDevice> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            return None;
        }

        let slot = parts[0].to_string();
        let class = String::new();
        
        // Extract vendor/device IDs from [vendor:device] format
        let mut vendor = String::new();
        let mut device = String::new();
        let mut subsystem_vendor = String::new();
        let mut subsystem_device = String::new();
        let mut rev = String::new();
        let mut driver = String::new();
        let mut modules = String::new();

        // Parse the rest of the line for IDs
        let line_rest = parts[1..].join(" ");
        
        // Extract [vendor:device]
        if let Some(start) = line_rest.find('[') {
            if let Some(end) = line_rest[start..].find(']') {
                let ids = &line_rest[start+1..start+end];
                let id_parts: Vec<&str> = ids.split(':').collect();
                if id_parts.len() == 2 {
                    vendor = id_parts[0].to_string();
                    device = id_parts[1].to_string();
                }
            }
        }

        // Extract subsystem [subvendor:subdevice]
        if let Some(start) = line_rest.rfind('[') {
            if let Some(end) = line_rest[start..].find(']') {
                let ids = &line_rest[start+1..start+end];
                let id_parts: Vec<&str> = ids.split(':').collect();
                if id_parts.len() == 2 {
                    subsystem_vendor = id_parts[0].to_string();
                    subsystem_device = id_parts[1].to_string();
                }
            }
        }

        // Extract rev
        if let Some(pos) = line_rest.find("(rev") {
            let rev_str = &line_rest[pos+5..];
            if let Some(end) = rev_str.find(')') {
                rev = rev_str[..end].to_string();
            }
        }

        Some(PciDevice {
            slot,
            class,
            vendor,
            device,
            subsystem_vendor,
            subsystem_device,
            rev,
            driver,
            modules,
        })
    }

    pub fn list_devices_verbose(&self) -> Result<Vec<PciDevice>> {
        let output = Command::new("lspci")
            .args(["-vnn"])
            .output()
            .context("Failed to run lspci -v")?;

        if !output.status.success() {
            anyhow::bail!("lspci -v failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut devices = Vec::new();
        let mut current_dev: Option<PciDevice> = None;

        for line in stdout.lines() {
            if line.starts_with('\t') {
                // Continuation of previous device
                if let Some(ref mut dev) = current_dev {
                    let line = line.trim();
                    if line.starts_with("Subsystem:") {
                        // Already parsed
                    } else if line.starts_with("Kernel driver in use:") {
                        dev.driver = line["Kernel driver in use:".len()..].trim().to_string();
                    } else if line.starts_with("Kernel modules:") {
                        dev.modules = line["Kernel modules:".len()..].trim().to_string();
                    }
                }
            } else if !line.trim().is_empty() {
                if let Some(dev) = current_dev.take() {
                    devices.push(dev);
                }
                current_dev = self.parse_lspci_line(line);
            }
        }

        if let Some(dev) = current_dev {
            devices.push(dev);
        }

        Ok(devices)
    }

    pub fn get_device(&self, slot: &str) -> Result<PciDevice> {
        let output = Command::new("lspci")
            .args(["-vnn", "-s", slot])
            .output()
            .context("Failed to run lspci -s")?;

        if !output.status.success() {
            anyhow::bail!("lspci -s failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut device = None;
        let mut driver = String::new();
        let mut modules = String::new();

        for line in stdout.lines() {
            if device.is_none() {
                device = self.parse_lspci_line(line);
            } else {
                let line = line.trim();
                if line.starts_with("Kernel driver in use:") {
                    driver = line["Kernel driver in use:".len()..].trim().to_string();
                } else if line.starts_with("Kernel modules:") {
                    modules = line["Kernel modules:".len()..].trim().to_string();
                }
            }
        }

        let mut dev = device.context(format!("Device {} not found", slot))?;
        dev.driver = driver;
        dev.modules = modules;
        Ok(dev)
    }

    pub fn get_tree(&self) -> Result<String> {
        let output = Command::new("lspci")
            .args(["-t"])
            .output()
            .context("Failed to run lspci -t")?;

        if !output.status.success() {
            anyhow::bail!("lspci -t failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl fmt::Display for PciDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<10} [{}:{}] [{}:{}] {}", 
            self.slot, self.vendor, self.device, self.subsystem_vendor, self.subsystem_device, self.driver)
    }
}

impl PciDevice {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Slot:              {}\n", self.slot));
        out.push_str(&format!("Class:             {}\n", self.class));
        out.push_str(&format!("Vendor ID:         {}\n", self.vendor));
        out.push_str(&format!("Device ID:         {}\n", self.device));
        out.push_str(&format!("Subsystem Vendor:  {}\n", self.subsystem_vendor));
        out.push_str(&format!("Subsystem Device:  {}\n", self.subsystem_device));
        out.push_str(&format!("Revision:          {}\n", self.rev));
        out.push_str(&format!("Driver:            {}\n", self.driver));
        out.push_str(&format!("Modules:           {}\n", self.modules));
        out
    }
}

use std::fmt;