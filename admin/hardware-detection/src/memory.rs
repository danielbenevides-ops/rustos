use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total: u64,
    pub available: u64,
    pub used: u64,
    pub free: u64,
    pub buffers: u64,
    pub cached: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub swap_free: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySlot {
    pub locator: String,
    pub size: String,
    pub type_: String,
    pub speed: String,
    pub manufacturer: String,
    pub part_number: String,
    pub serial_number: String,
}

pub struct MemoryManager;

impl MemoryManager {
    pub fn new() -> Self {
        Self
    }

    pub fn get_info(&self) -> Result<String> {
        let sys = System::new_all();
        
        let mut out = String::new();
        out.push_str(&format!("Total Memory:     {}\n", format_bytes(sys.total_memory())));
        out.push_str(&format!("Used Memory:      {}\n", format_bytes(sys.used_memory())));
        out.push_str(&format!("Free Memory:      {}\n", format_bytes(sys.free_memory())));
        out.push_str(&format!("Available Memory: {}\n", format_bytes(sys.available_memory())));
        out.push_str(&format!("Total Swap:       {}\n", format_bytes(sys.total_swap())));
        out.push_str(&format!("Used Swap:        {}\n", format_bytes(sys.used_swap())));
        out.push_str(&format!("Free Swap:        {}\n", format_bytes(sys.free_swap())));

        // Read from /proc/meminfo for more details
        if let Ok(content) = fs::read_to_string("/proc/meminfo") {
            for line in content.lines() {
                if line.starts_with("Buffers:") || line.starts_with("Cached:") 
                    || line.starts_with("SwapCached:") || line.starts_with("Active:") 
                    || line.starts_with("Inactive:") {
                    out.push_str(&format!("{}\n", line));
                }
            }
        }

        Ok(out)
    }

    pub fn get_slots(&self) -> Result<Vec<MemorySlot>> {
        // Use dmidecode for memory slot info (requires root)
        let output = Command::new("dmidecode")
            .args(["-t", "memory"])
            .output()
            .context("Failed to run dmidecode")?;

        if !output.status.success() {
            // Try with sudo
            let output = Command::new("sudo")
                .args(["dmidecode", "-t", "memory"])
                .output()
                .context("Failed to run sudo dmidecode")?;
            
            if !output.status.success() {
                return Ok(Vec::new());
            }
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut slots = Vec::new();
        let mut current_slot: Option<MemorySlot> = None;

        for line in stdout.lines() {
            let line = line.trim();
            if line.starts_with("Memory Device") {
                if let Some(slot) = current_slot.take() {
                    if slot.size != "No Module Installed" {
                        slots.push(slot);
                    }
                }
                current_slot = Some(MemorySlot {
                    locator: String::new(),
                    size: String::new(),
                    type_: String::new(),
                    speed: String::new(),
                    manufacturer: String::new(),
                    part_number: String::new(),
                    serial_number: String::new(),
                });
            } else if let Some(ref mut slot) = current_slot {
                if line.starts_with("Locator:") {
                    slot.locator = line["Locator:".len()..].trim().to_string();
                } else if line.starts_with("Size:") {
                    slot.size = line["Size:".len()..].trim().to_string();
                } else if line.starts_with("Type:") {
                    slot.type_ = line["Type:".len()..].trim().to_string();
                } else if line.starts_with("Speed:") {
                    slot.speed = line["Speed:".len()..].trim().to_string();
                } else if line.starts_with("Manufacturer:") {
                    slot.manufacturer = line["Manufacturer:".len()..].trim().to_string();
                } else if line.starts_with("Part Number:") {
                    slot.part_number = line["Part Number:".len()..].trim().to_string();
                } else if line.starts_with("Serial Number:") {
                    slot.serial_number = line["Serial Number:".len()..].trim().to_string();
                }
            }
        }

        if let Some(slot) = current_slot {
            if slot.size != "No Module Installed" {
                slots.push(slot);
            }
        }

        Ok(slots)
    }

    pub fn get_usage(&self) -> Result<String> {
        let sys = System::new_all();
        
        let total = sys.total_memory();
        let used = sys.used_memory();
        let free = sys.free_memory();
        let available = sys.available_memory();
        let swap_total = sys.total_swap();
        let swap_used = sys.used_swap();
        let swap_free = sys.free_swap();

        let mem_usage = if total > 0 { (used as f64 / total as f64) * 100.0 } else { 0.0 };
        let swap_usage = if swap_total > 0 { (swap_used as f64 / swap_total as f64) * 100.0 } else { 0.0 };

        let mut out = String::new();
        out.push_str(&format!("Memory Usage: {:.1}%\n", mem_usage));
        out.push_str(&format!("  Total:     {}\n", format_bytes(total)));
        out.push_str(&format!("  Used:      {}\n", format_bytes(used)));
        out.push_str(&format!("  Free:      {}\n", format_bytes(free)));
        out.push_str(&format!("  Available: {}\n", format_bytes(available)));
        out.push_str(&format!("Swap Usage:  {:.1}%\n", swap_usage));
        out.push_str(&format!("  Total:     {}\n", format_bytes(swap_total)));
        out.push_str(&format!("  Used:      {}\n", format_bytes(swap_used)));
        out.push_str(&format!("  Free:      {}\n", format_bytes(swap_free)));

        Ok(out)
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0}{}", size, UNITS[unit])
    } else {
        format!("{:.1}{}", size, UNITS[unit])
    }
}

impl fmt::Display for MemoryInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Total: {} Used: {} Free: {}", 
            format_bytes(self.total), format_bytes(self.used), format_bytes(self.free))
    }
}

impl fmt::Display for MemorySlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<20} {:<10} {:<10} {:<10} {}", 
            self.locator, self.size, self.type_, self.speed, self.manufacturer)
    }
}

use std::fmt;