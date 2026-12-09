use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsbDevice {
    pub bus: String,
    pub device: String,
    pub id: String,
    pub vendor: String,
    pub product: String,
    pub class: String,
    pub subclass: String,
    pub protocol: String,
    pub speed: String,
    pub driver: String,
}

pub struct UsbManager;

impl UsbManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_devices(&self) -> Result<Vec<UsbDevice>> {
        let output = Command::new("lsusb")
            .args(["-t"])
            .output()
            .context("Failed to run lsusb -t")?;

        if !output.status.success() {
            anyhow::bail!("lsusb -t failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut devices = Vec::new();

        for line in stdout.lines() {
            // /:  Bus 01.Port 1: Dev 1, Class=root_hub, Driver=ehci-pci/4p, 480M
            if let Some(dev) = self.parse_lsusb_tree_line(line) {
                devices.push(dev);
            }
        }

        Ok(devices)
    }

    fn parse_lsusb_tree_line(&self, line: &str) -> Option<UsbDevice> {
        let line = line.trim();
        if !line.starts_with("/:") && !line.contains("Dev") {
            return None;
        }

        // Extract bus number
        let bus = if let Some(pos) = line.find("Bus ") {
            let bus_str = &line[pos+4..];
            let end = bus_str.find('.').unwrap_or(bus_str.len());
            bus_str[..end].to_string()
        } else {
            String::new()
        };

        // Extract device number
        let device = if let Some(pos) = line.find("Dev ") {
            let dev_str = &line[pos+4..];
            let end = dev_str.find(',').unwrap_or(dev_str.len());
            dev_str[..end].to_string()
        } else {
            String::new()
        };

        // Extract class
        let class = if let Some(pos) = line.find("Class=") {
            let class_str = &line[pos+6..];
            let end = class_str.find(',').unwrap_or(class_str.len());
            class_str[..end].to_string()
        } else {
            String::new()
        };

        // Extract driver
        let driver = if let Some(pos) = line.find("Driver=") {
            let driver_str = &line[pos+7..];
            let end = driver_str.find(',').unwrap_or(driver_str.len());
            driver_str[..end].to_string()
        } else {
            String::new()
        };

        // Extract speed
        let speed = if let Some(pos) = line.rfind(',') {
            line[pos+1..].trim().to_string()
        } else {
            String::new()
        };

        // Get vendor/product from lsusb
        let (vendor, product) = self.get_vendor_product(&bus, &device).unwrap_or((String::new(), String::new()));
        
        let id = format!("{}:{}", bus, device);

        Some(UsbDevice {
            bus,
            device,
            id,
            vendor,
            product,
            class,
            subclass: String::new(),
            protocol: String::new(),
            speed,
            driver,
        })
    }

    fn get_vendor_product(&self, bus: &str, device: &str) -> Option<(String, String)> {
        let output = Command::new("lsusb")
            .args(["-s", &format!("{}:{}", bus, device)])
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        // Bus 001 Device 002: ID 8087:0024 Intel Corp. Integrated Rate Matching Hub
        for line in stdout.lines() {
            if let Some(pos) = line.find("ID ") {
                let id_str = &line[pos+3..];
                let parts: Vec<&str> = id_str.split_whitespace().collect();
                if parts.len() >= 2 {
                    let id_parts: Vec<&str> = parts[0].split(':').collect();
                    if id_parts.len() == 2 {
                        let vendor = id_parts[0].to_string();
                        let product = parts[1..].join(" ");
                        return Some((vendor, product));
                    }
                }
            }
        }
        None
    }

    pub fn list_devices_verbose(&self) -> Result<Vec<UsbDevice>> {
        let output = Command::new("lsusb")
            .args(["-v"])
            .output()
            .context("Failed to run lsusb -v")?;

        if !output.status.success() {
            anyhow::bail!("lsusb -v failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut devices = Vec::new();
        let mut current_dev: Option<UsbDevice> = None;

        for line in stdout.lines() {
            if line.starts_with("Bus ") && line.contains("Device ") && line.contains("ID ") {
                if let Some(dev) = current_dev.take() {
                    devices.push(dev);
                }
                // Parse bus/device line
                current_dev = self.parse_bus_device_line(line);
            } else if line.trim().starts_with("bDeviceClass") {
                if let Some(ref mut dev) = current_dev {
                    dev.class = line.split_whitespace().nth(1).unwrap_or("").to_string();
                }
            } else if line.trim().starts_with("bDeviceSubClass") {
                if let Some(ref mut dev) = current_dev {
                    dev.subclass = line.split_whitespace().nth(1).unwrap_or("").to_string();
                }
            } else if line.trim().starts_with("bDeviceProtocol") {
                if let Some(ref mut dev) = current_dev {
                    dev.protocol = line.split_whitespace().nth(1).unwrap_or("").to_string();
                }
            } else if line.trim().starts_with("bMaxPacketSize0") {
                // Speed info
            }
        }

        if let Some(dev) = current_dev {
            devices.push(dev);
        }

        Ok(devices)
    }

    fn parse_bus_device_line(&self, line: &str) -> Option<UsbDevice> {
        // Bus 001 Device 002: ID 8087:0024 Intel Corp. Integrated Rate Matching Hub
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 6 {
            return None;
        }

        let bus = parts[1].to_string();
        let device = parts[3].trim_end_matches(':').to_string();
        
        let id_parts: Vec<&str> = parts[5].split(':').collect();
        let vendor = id_parts.get(0).unwrap_or(&"").to_string();
        let product = parts[6..].join(" ");

        Some(UsbDevice {
            bus,
            device,
            id: format!("{}:{}", bus, device),
            vendor,
            product,
            class: String::new(),
            subclass: String::new(),
            protocol: String::new(),
            speed: String::new(),
            driver: String::new(),
        })
    }

    pub fn get_device(&self, id: &str) -> Result<UsbDevice> {
        let parts: Vec<&str> = id.split(':').collect();
        if parts.len() != 2 {
            anyhow::bail!("Invalid device ID format, expected bus:device");
        }

        let output = Command::new("lsusb")
            .args(["-v", "-s", &format!("{}:{}", parts[0], parts[1])])
            .output()
            .context("Failed to run lsusb -v -s")?;

        if !output.status.success() {
            anyhow::bail!("lsusb -v -s failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut device = self.parse_bus_device_line(stdout.lines().next().ok_or_else(|| anyhow::anyhow!("No output from lsusb"))?)?;

        for line in stdout.lines() {
            let line = line.trim();
            if line.starts_with("bDeviceClass") {
                device.class = line.split_whitespace().nth(1).unwrap_or("").to_string();
            } else if line.starts_with("bDeviceSubClass") {
                device.subclass = line.split_whitespace().nth(1).unwrap_or("").to_string();
            } else if line.starts_with("bDeviceProtocol") {
                device.protocol = line.split_whitespace().nth(1).unwrap_or("").to_string();
            }
        }

        Ok(device)
    }

    pub fn get_tree(&self) -> Result<String> {
        let output = Command::new("lsusb")
            .args(["-t"])
            .output()
            .context("Failed to run lsusb -t")?;

        if !output.status.success() {
            anyhow::bail!("lsusb -t failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl fmt::Display for UsbDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}  {:<20} {:<40} {:<15} {}", 
            self.bus, self.device, self.id, self.product, self.class, self.speed)
    }
}

impl UsbDevice {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Bus:        {}\n", self.bus));
        out.push_str(&format!("Device:     {}\n", self.device));
        out.push_str(&format!("ID:         {}\n", self.id));
        out.push_str(&format!("Vendor:     {}\n", self.vendor));
        out.push_str(&format!("Product:    {}\n", self.product));
        out.push_str(&format!("Class:      {}\n", self.class));
        out.push_str(&format!("Subclass:   {}\n", self.subclass));
        out.push_str(&format!("Protocol:   {}\n", self.protocol));
        out.push_str(&format!("Speed:      {}\n", self.speed));
        out.push_str(&format!("Driver:     {}\n", self.driver));
        out
    }
}

use std::fmt;