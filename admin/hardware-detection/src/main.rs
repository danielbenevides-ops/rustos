use anyhow::{Context, Result};
use clap::{Parser, Subcommand, Args};
use goblin::elf::Elf;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table, TableState, Wrap},
    Frame, Terminal,
};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use sysinfo::{System, SystemExt, CpuExt, DiskExt, NetworkExt, ComponentExt, ProcessorExt};
use tracing::{info, warn, error};

#[derive(Parser)]
#[command(name = "hardware-detection")]
#[command(about = "Hardware detection (lspci, lsusb, sensors)")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[arg(short, long)]
    tui: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// PCI devices
    Pci(PciArgs),
    /// USB devices
    Usb(UsbArgs),
    /// Sensors (temperature, voltage, fan)
    Sensors,
    /// CPU information
    Cpu,
    /// Memory information
    Memory,
    /// Disk information
    Disk,
    /// Network interfaces
    Network,
    /// All hardware summary
    Summary,
    /// Detect kernel modules needed
    Modules,
    /// Export to JSON
    Export { output: PathBuf },
}

#[derive(Args)]
struct PciArgs {
    #[arg(short, long)]
    verbose: bool,
    #[arg(short, long)]
    numeric: bool,
    #[arg(short, long)]
    class: Option<String>,
}

#[derive(Args)]
struct UsbArgs {
    #[arg(short, long)]
    verbose: bool,
    #[arg(short, long)]
    tree: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PciDevice {
    slot: String,
    class: String,
    vendor_id: String,
    device_id: String,
    vendor_name: String,
    device_name: String,
    driver: Option<String>,
    kernel_module: Option<String>,
    numa_node: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UsbDevice {
    bus: String,
    device: String,
    vendor_id: String,
    product_id: String,
    vendor_name: String,
    product_name: String,
    class: String,
    driver: Option<String>,
    speed: String,
    ports: Vec<UsbDevice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SensorData {
    name: String,
    label: String,
    value: f64,
    unit: String,
    high: Option<f64>,
    critical: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CpuInfo {
    name: String,
    vendor: String,
    cores: usize,
    threads: usize,
    frequency: u64,
    max_frequency: u64,
    cache_l1: u64,
    cache_l2: u64,
    cache_l3: u64,
    features: Vec<String>,
    temperature: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MemoryInfo {
    total: u64,
    used: u64,
    available: u64,
    swap_total: u64,
    swap_used: u64,
    swap_free: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DiskInfo {
    name: String,
    mountpoint: String,
    total: u64,
    used: u64,
    free: u64,
    fs_type: String,
    is_removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NetworkInterfaceInfo {
    name: String,
    ip_addresses: Vec<String>,
    mac_address: String,
    speed: u64,
    duplex: String,
    state: String,
    rx_bytes: u64,
    tx_bytes: u64,
}

struct HardwareDetector {
    sys: System,
    pci_devices: Vec<PciDevice>,
    usb_devices: Vec<UsbDevice>,
    sensors: Vec<SensorData>,
    cpu_info: Option<CpuInfo>,
    memory_info: Option<MemoryInfo>,
    disks: Vec<DiskInfo>,
    networks: Vec<NetworkInterfaceInfo>,
}

impl HardwareDetector {
    fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        
        Self {
            sys,
            pci_devices: Vec::new(),
            usb_devices: Vec::new(),
            sensors: Vec::new(),
            cpu_info: None,
            memory_info: None,
            disks: Vec::new(),
            networks: Vec::new(),
        }
    }

    fn detect_all(&mut self) -> Result<()> {
        self.detect_pci()?;
        self.detect_usb()?;
        self.detect_sensors()?;
        self.detect_cpu()?;
        self.detect_memory()?;
        self.detect_disks()?;
        self.detect_network()?;
        Ok(())
    }

    fn run_cmd(&self, cmd: &str, args: &[&str]) -> Result<String> {
        let output = Command::new(cmd)
            .args(args)
            .output()?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Command failed: {} {}", cmd, stderr);
        }
        
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    fn detect_pci(&mut self) -> Result<()> {
        let output = self.run_cmd("lspci", &["-vmm", "-k"])?;
        
        let mut current: Option<PciDevice> = None;
        for line in output.lines() {
            if line.is_empty() {
                if let Some(dev) = current.take() {
                    self.pci_devices.push(dev);
                }
                continue;
            }
            
            if let Some(colon_pos) = line.find(':') {
                let key = line[..colon_pos].trim();
                let value = line[colon_pos+1..].trim();
                
                if key == "Slot" {
                    if let Some(dev) = current.take() {
                        self.pci_devices.push(dev);
                    }
                    current = Some(PciDevice {
                        slot: value.to_string(),
                        class: String::new(),
                        vendor_id: String::new(),
                        device_id: String::new(),
                        vendor_name: String::new(),
                        device_name: String::new(),
                        driver: None,
                        kernel_module: None,
                        numa_node: None,
                    });
                } else if let Some(dev) = &mut current {
                    match key {
                        "Class" => dev.class = value.to_string(),
                        "Vendor" => {
                            if let Some(paren) = value.find('[') {
                                dev.vendor_name = value[..paren].trim().to_string();
                                dev.vendor_id = value[paren+1..value.len()-1].to_string();
                            } else {
                                dev.vendor_name = value.to_string();
                            }
                        }
                        "Device" => {
                            if let Some(paren) = value.find('[') {
                                dev.device_name = value[..paren].trim().to_string();
                                dev.device_id = value[paren+1..value.len()-1].to_string();
                            } else {
                                dev.device_name = value.to_string();
                            }
                        }
                        "Driver" => dev.driver = Some(value.to_string()),
                        "Module" => dev.kernel_module = Some(value.to_string()),
                        "NUMANode" => dev.numa_node = value.parse().ok(),
                        _ => {}
                    }
                }
            }
        }
        if let Some(dev) = current {
            self.pci_devices.push(dev);
        }
        
        Ok(())
    }

    fn detect_usb(&mut self) -> Result<()> {
        let output = self.run_cmd("lsusb", &["-t"])?;
        
        // Parse USB tree output
        for line in output.lines() {
            if line.starts_with("/") || line.starts_with(" ") {
                // Parse tree format
                // This is simplified - real parsing would be more complex
            }
        }
        
        // Also get detailed device list
        let output = self.run_cmd("lsusb", &["-v"])?;
        let mut current: Option<UsbDevice> = None;
        
        for line in output.lines() {
            if line.starts_with("Bus ") {
                if let Some(dev) = current.take() {
                    self.usb_devices.push(dev);
                }
                
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 6 {
                    let bus = parts[1].trim_end_matches(':');
                    let device = parts[3].trim_end_matches(':');
                    let id_part = parts[5];
                    let (vid, pid) = if let Some(colon) = id_part.find(':') {
                        (&id_part[..colon], &id_part[colon+1..])
                    } else { ("", "") };
                    
                    current = Some(UsbDevice {
                        bus: bus.to_string(),
                        device: device.to_string(),
                        vendor_id: vid.to_string(),
                        product_id: pid.to_string(),
                        vendor_name: String::new(),
                        product_name: String::new(),
                        class: String::new(),
                        driver: None,
                        speed: String::new(),
                        ports: Vec::new(),
                    });
                }
            } else if let Some(dev) = &mut current {
                if line.contains("iManufacturer") {
                    dev.vendor_name = line.split_whitespace().nth(2).unwrap_or("").to_string();
                } else if line.contains("iProduct") {
                    dev.product_name = line.split_whitespace().nth(2).unwrap_or("").to_string();
                } else if line.contains("bDeviceClass") {
                    dev.class = line.split_whitespace().nth(1).unwrap_or("").to_string();
                } else if line.contains("bMaxPacketSize0") {
                    // Could parse speed from this
                }
            }
        }
        if let Some(dev) = current {
            self.usb_devices.push(dev);
        }
        
        Ok(())
    }

    fn detect_sensors(&mut self) -> Result<()> {
        // Try sensors command first
        if let Ok(output) = self.run_cmd("sensors", &["-j"]) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&output) {
                for (chip_name, chip_data) in json.as_object().unwrap_or(&serde_json::Map::new()) {
                    if let Some(adapters) = chip_data.as_object() {
                        for (adapter_name, adapter_data) in adapters {
                            if let Some(sensors) = adapter_data.as_object() {
                                for (sensor_name, sensor_data) in sensors {
                                    if let Some(sensor_obj) = sensor_data.as_object() {
                                        let mut label = sensor_name.clone();
                                        let mut value = 0.0;
                                        let mut unit = String::new();
                                        let mut high = None;
                                        let mut critical = None;
                                        
                                        for (key, val) in sensor_obj {
                                            match key.as_str() {
                                                "label" => label = val.as_str().unwrap_or(&label).to_string(),
                                                "input" => value = val.as_f64().unwrap_or(0.0),
                                                "unit" => unit = val.as_str().unwrap_or("").to_string(),
                                                "max" => high = val.as_f64(),
                                                "crit" => critical = val.as_f64(),
                                                _ => {}
                                            }
                                        }
                                        
                                        self.sensors.push(SensorData {
                                            name: format!("{}/{}", chip_name, adapter_name),
                                            label,
                                            value,
                                            unit,
                                            high,
                                            critical,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            // Fallback to sysfs
            self.detect_sensors_sysfs()?;
        }
        
        Ok(())
    }

    fn detect_sensors_sysfs(&mut self) -> Result<()> {
        let hwmon_path = Path::new("/sys/class/hwmon");
        if hwmon_path.exists() {
            for entry in fs::read_dir(hwmon_path)? {
                let entry = entry?;
                let hwmon_dir = entry.path();
                
                let name = fs::read_to_string(hwmon_dir.join("name")).unwrap_or_default().trim().to_string();
                
                for sensor_file in fs::read_dir(&hwmon_dir)? {
                    let sensor_file = sensor_file?;
                    let file_name = sensor_file.file_name().to_string_lossy().to_string();
                    
                    if file_name.ends_with("_input") {
                        let base_name = file_name.strip_suffix("_input").unwrap();
                        let label = fs::read_to_string(hwmon_dir.join(format!("{}_label", base_name)))
                            .unwrap_or_else(|_| base_name.to_string()).trim().to_string();
                        
                        let value_str = fs::read_to_string(&sensor_file.path()).unwrap_or_default();
                        let value = value_str.trim().parse::<i64>().unwrap_or(0) as f64 / 1000.0;
                        
                        let unit = if file_name.contains("temp") { "°C" } 
                            else if file_name.contains("fan") { "RPM" }
                            else if file_name.contains("in") || file_name.contains("volt") { "V" }
                            else if file_name.contains("curr") { "A" }
                            else if file_name.contains("power") { "W" }
                            else if file_name.contains("energy") { "J" }
                            else if file_name.contains("humidity") { "%" }
                            else { "" };
                        
                        let high = fs::read_to_string(hwmon_dir.join(format!("{}_max", base_name)))
                            .ok().and_then(|s| s.trim().parse::<i64>().ok())
                            .map(|v| v as f64 / 1000.0);
                        
                        let critical = fs::read_to_string(hwmon_dir.join(format!("{}_crit", base_name)))
                            .ok().and_then(|s| s.trim().parse::<i64>().ok())
                            .map(|v| v as f64 / 1000.0);
                        
                        self.sensors.push(SensorData {
                            name: name.clone(),
                            label,
                            value,
                            unit: unit.to_string(),
                            high,
                            critical,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn detect_cpu(&mut self) -> Result<()> {
        let cpu = self.sys.cpus().first().cloned();
        if let Some(cpu) = cpu {
            let features = Self::get_cpu_features();
            
            self.cpu_info = Some(CpuInfo {
                name: cpu.brand().to_string(),
                vendor: cpu.vendor_id().to_string(),
                cores: self.sys.physical_core_count().unwrap_or(0),
                threads: self.sys.cpus().len(),
                frequency: cpu.frequency(),
                max_frequency: cpu.max_frequency(),
                cache_l1: 0, // Would need CPUID
                cache_l2: 0,
                cache_l3: 0,
                features,
                temperature: self.get_cpu_temp(),
            });
        }
        Ok(())
    }

    fn get_cpu_features() -> Vec<String> {
        let mut features = Vec::new();
        #[cfg(target_arch = "x86_64")]
        {
            if is_x86_feature_detected!("sse") { features.push("sse".to_string()); }
            if is_x86_feature_detected!("sse2") { features.push("sse2".to_string()); }
            if is_x86_feature_detected!("sse3") { features.push("sse3".to_string()); }
            if is_x86_feature_detected!("ssse3") { features.push("ssse3".to_string()); }
            if is_x86_feature_detected!("sse4.1") { features.push("sse4.1".to_string()); }
            if is_x86_feature_detected!("sse4.2") { features.push("sse4.2".to_string()); }
            if is_x86_feature_detected!("avx") { features.push("avx".to_string()); }
            if is_x86_feature_detected!("avx2") { features.push("avx2".to_string()); }
            if is_x86_feature_detected!("fma") { features.push("fma".to_string()); }
            if is_x86_feature_detected!("aes") { features.push("aes".to_string()); }
            if is_x86_feature_detected!("rdrand") { features.push("rdrand".to_string()); }
        }
        features
    }

    fn get_cpu_temp(&self) -> Option<f64> {
        for sensor in &self.sensors {
            if sensor.label.to_lowercase().contains("cpu") || sensor.label.to_lowercase().contains("core") {
                if sensor.unit == "°C" {
                    return Some(sensor.value);
                }
            }
        }
        None
    }

    fn detect_memory(&mut self) -> Result<()> {
        self.sys.refresh_memory();
        
        self.memory_info = Some(MemoryInfo {
            total: self.sys.total_memory(),
            used: self.sys.used_memory(),
            available: self.sys.available_memory(),
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
            swap_free: self.sys.free_swap(),
        });
        
        Ok(())
    }

    fn detect_disks(&mut self) -> Result<()> {
        self.sys.refresh_disks();
        
        for disk in self.sys.disks() {
            self.disks.push(DiskInfo {
                name: disk.name().to_string_lossy().to_string(),
                mountpoint: disk.mount_point().to_string_lossy().to_string(),
                total: disk.total_space(),
                used: disk.total_space() - disk.available_space(),
                free: disk.available_space(),
                fs_type: disk.file_system().to_string_lossy().to_string(),
                is_removable: disk.is_removable(),
            });
        }
        
        Ok(())
    }

    fn detect_network(&mut self) -> Result<()> {
        self.sys.refresh_networks();
        
        for (name, data) in self.sys.networks() {
            self.networks.push(NetworkInterfaceInfo {
                name: name.to_string(),
                ip_addresses: Vec::new(), // Would need additional parsing
                mac_address: String::new(),
                speed: 0,
                duplex: String::new(),
                state: "up".to_string(), // Simplified
                rx_bytes: data.received(),
                tx_bytes: data.transmitted(),
            });
        }
        
        // Get more details from ip command
        if let Ok(output) = self.run_cmd("ip", &["-j", "addr", "show"]) {
            if let Ok(json) = serde_json::from_str::<Vec<serde_json::Value>>(&output) {
                for iface in json {
                    let name = iface["ifname"].as_str().unwrap_or("").to_string();
                    if let Some(net) = self.networks.iter_mut().find(|n| n.name == name) {
                        net.mac_address = iface["address"].as_str().unwrap_or("").to_string();
                        net.state = iface["operstate"].as_str().unwrap_or("").to_string();
                        
                        if let Some(addr_info) = iface["addr_info"].as_array() {
                            for addr in addr_info {
                                if let Some(ip) = addr["local"].as_str() {
                                    net.ip_addresses.push(ip.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        
        // Get speed/duplex from ethtool
        for net in &mut self.networks {
            if let Ok(output) = self.run_cmd("ethtool", &[&net.name]) {
                for line in output.lines() {
                    if line.contains("Speed:") {
                        net.speed = line.split(':').nth(1).unwrap_or("").trim().replace("Mb/s", "").parse().unwrap_or(0) * 1_000_000;
                    } else if line.contains("Duplex:") {
                        net.duplex = line.split(':').nth(1).unwrap_or("").trim().to_string();
                    }
                }
            }
        }
        
        Ok(())
    }

    fn detect_modules(&self) -> Result<Vec<String>> {
        let mut modules = Vec::new();
        
        // PCI devices -> modules
        for dev in &self.pci_devices {
            if let Some(mod_name) = &dev.kernel_module {
                if !modules.contains(mod_name) {
                    modules.push(mod_name.clone());
                }
            }
        }
        
        // USB devices -> modules
        for dev in &self.usb_devices {
            if let Some(drv) = &dev.driver {
                if !modules.contains(drv) {
                    modules.push(drv.clone());
                }
            }
        }
        
        // Check loaded modules
        let output = self.run_cmd("lsmod", &[])?;
        for line in output.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if !parts.is_empty() {
                modules.push(parts[0].to_string());
            }
        }
        
        modules.sort();
        modules.dedup();
        Ok(modules)
    }

    fn export_json(&self, output: &Path) -> Result<()> {
        let data = HardwareExport {
            pci: self.pci_devices.clone(),
            usb: self.usb_devices.clone(),
            sensors: self.sensors.clone(),
            cpu: self.cpu_info.clone(),
            memory: self.memory_info.clone(),
            disks: self.disks.clone(),
            network: self.networks.clone(),
        };
        
        let json = serde_json::to_string_pretty(&data)?;
        fs::write(output, json)?;
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct HardwareExport {
    pci: Vec<PciDevice>,
    usb: Vec<UsbDevice>,
    sensors: Vec<SensorData>,
    cpu: Option<CpuInfo>,
    memory: Option<MemoryInfo>,
    disks: Vec<DiskInfo>,
    network: Vec<NetworkInterfaceInfo>,
}

fn run_tui(mut detector: HardwareDetector) -> Result<()> {
    detector.detect_all()?;
    
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut last_tick = std::time::Instant::now();
    let tick_rate = Duration::from_millis(1000);
    let mut tab = 0;

    loop {
        terminal.draw(|f| ui(f, &detector, tab))?;

        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(tick_rate);
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Right => tab = (tab + 1) % 7,
                        KeyCode::Left => tab = (tab + 6) % 7,
                        KeyCode::Char('r') => {
                            detector.detect_all()?;
                        }
                        _ => {}
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            detector.detect_all()?;
            last_tick = std::time::Instant::now();
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

fn ui(f: &mut Frame, detector: &HardwareDetector, tab: usize) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    let tabs = ["PCI", "USB", "Sensors", "CPU", "Memory", "Disk", "Network"];
    let tab_titles: Vec<Span> = tabs.iter().enumerate().map(|(i, t)| {
        if i == tab {
            Span::styled(format!(" {} ", t), Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD))
        } else {
            Span::styled(format!(" {} ", t), Style::default().fg(Color::White))
        }
    }).collect();
    
    let header = Paragraph::new(Line::from(tab_titles))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL).title("Hardware Detection"));
    f.render_widget(header, chunks[0]);

    match tab {
        0 => render_pci(f, detector, chunks[1]),
        1 => render_usb(f, detector, chunks[1]),
        2 => render_sensors(f, detector, chunks[1]),
        3 => render_cpu(f, detector, chunks[1]),
        4 => render_memory(f, detector, chunks[1]),
        5 => render_disk(f, detector, chunks[1]),
        6 => render_network(f, detector, chunks[1]),
        _ => {}
    }

    let help = "←/→ Switch tab | r Refresh | q Quit";
    let footer = Paragraph::new(help)
        .style(Style::default().fg(Color::Gray))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(footer, chunks[2]);
}

fn render_pci(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    let rows: Vec<Row> = detector.pci_devices.iter().map(|dev| {
        Row::new(vec![
            Cell::from(dev.slot.as_str()),
            Cell::from(dev.class.as_str()),
            Cell::from(format!("{}:{}", dev.vendor_id, dev.device_id)),
            Cell::from(format!("{} / {}", dev.vendor_name, dev.device_name)),
            Cell::from(dev.driver.as_deref().unwrap_or("-")),
            Cell::from(dev.kernel_module.as_deref().unwrap_or("-")),
        ])
    }).collect();

    let widths = [
        Constraint::Percentage(10),
        Constraint::Percentage(20),
        Constraint::Percentage(15),
        Constraint::Percentage(30),
        Constraint::Percentage(15),
        Constraint::Percentage(10),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Slot", "Class", "Vendor:Device", "Name", "Driver", "Module"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title(format!("PCI Devices ({})", detector.pci_devices.len())));
    f.render_widget(table, area);
}

fn render_usb(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    let rows: Vec<Row> = detector.usb_devices.iter().map(|dev| {
        Row::new(vec![
            Cell::from(format!("{}:{}", dev.bus, dev.device)),
            Cell::from(format!("{}:{}", dev.vendor_id, dev.product_id)),
            Cell::from(format!("{} / {}", dev.vendor_name, dev.product_name)),
            Cell::from(dev.class.as_str()),
            Cell::from(dev.driver.as_deref().unwrap_or("-")),
            Cell::from(dev.speed.as_str()),
        ])
    }).collect();

    let widths = [
        Constraint::Percentage(10),
        Constraint::Percentage(15),
        Constraint::Percentage(35),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(10),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Bus:Dev", "VID:PID", "Name", "Class", "Driver", "Speed"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title(format!("USB Devices ({})", detector.usb_devices.len())));
    f.render_widget(table, area);
}

fn render_sensors(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    let rows: Vec<Row> = detector.sensors.iter().map(|s| {
        let status = if let Some(crit) = s.critical {
            if s.value >= crit { "CRITICAL" }
            else if let Some(high) = s.high { if s.value >= high { "HIGH" } else { "OK" } }
            else { "OK" }
        } else { "OK" };
        
        let status_style = match status {
            "CRITICAL" => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            "HIGH" => Style::default().fg(Color::Yellow),
            _ => Style::default().fg(Color::Green),
        };
        
        Row::new(vec![
            Cell::from(s.name.as_str()),
            Cell::from(s.label.as_str()),
            Cell::from(format!("{:.1} {}", s.value, s.unit)),
            Cell::from(s.high.map(|h| format!("{:.1}", h)).unwrap_or_else(|| "-".to_string())),
            Cell::from(s.critical.map(|c| format!("{:.1}", c)).unwrap_or_else(|| "-".to_string())),
            Cell::from(status).style(status_style),
        ])
    }).collect();

    let widths = [
        Constraint::Percentage(20),
        Constraint::Percentage(25),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(10),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Adapter", "Sensor", "Value", "High", "Critical", "Status"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title(format!("Sensors ({})", detector.sensors.len())));
    f.render_widget(table, area);
}

fn render_cpu(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    if let Some(cpu) = &detector.cpu_info {
        let info = vec![
            Line::from(vec![Span::styled("Name: ", Style::default().fg(Color::Yellow)), Span::raw(&cpu.name)]),
            Line::from(vec![Span::styled("Vendor: ", Style::default().fg(Color::Yellow)), Span::raw(&cpu.vendor)]),
            Line::from(vec![Span::styled("Cores: ", Style::default().fg(Color::Yellow)), Span::raw(cpu.cores.to_string())]),
            Line::from(vec![Span::styled("Threads: ", Style::default().fg(Color::Yellow)), Span::raw(cpu.threads.to_string())]),
            Line::from(vec![Span::styled("Frequency: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{} MHz", cpu.frequency))]),
            Line::from(vec![Span::styled("Max Frequency: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{} MHz", cpu.max_frequency))]),
            Line::from(vec![Span::styled("Temperature: ", Style::default().fg(Color::Yellow)), Span::raw(cpu.temperature.map(|t| format!("{:.1}°C", t)).unwrap_or_else(|| "N/A".to_string()))]),
            Line::from(vec![Span::styled("Features: ", Style::default().fg(Color::Yellow)), Span::raw(cpu.features.join(", "))]),
        ];
        
        let widget = Paragraph::new(info)
            .block(Block::default().borders(Borders::ALL).title("CPU Information"))
            .wrap(Wrap { trim: true });
        f.render_widget(widget, area);
    }
}

fn render_memory(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    if let Some(mem) = &detector.memory_info {
        let total_gb = mem.total as f64 / 1_073_741_824.0;
        let used_gb = mem.used as f64 / 1_073_741_824.0;
        let avail_gb = mem.available as f64 / 1_073_741_824.0;
        let swap_total_gb = mem.swap_total as f64 / 1_073_741_824.0;
        let swap_used_gb = mem.swap_used as f64 / 1_073_741_824.0;
        
        let info = vec![
            Line::from(vec![Span::styled("Total: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{:.2} GB", total_gb))]),
            Line::from(vec![Span::styled("Used: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{:.2} GB ({:.1}%)", used_gb, used_gb / total_gb * 100.0))]),
            Line::from(vec![Span::styled("Available: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{:.2} GB", avail_gb))]),
            Line::from(vec![Span::styled("Swap Total: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{:.2} GB", swap_total_gb))]),
            Line::from(vec![Span::styled("Swap Used: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{:.2} GB", swap_used_gb))]),
            Line::from(vec![Span::styled("Swap Free: ", Style::default().fg(Color::Yellow)), Span::raw(format!("{:.2} GB", swap_total_gb - swap_used_gb))]),
        ];
        
        let widget = Paragraph::new(info)
            .block(Block::default().borders(Borders::ALL).title("Memory Information"))
            .wrap(Wrap { trim: true });
        f.render_widget(widget, area);
    }
}

fn render_disk(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    let rows: Vec<Row> = detector.disks.iter().map(|d| {
        let total_gb = d.total as f64 / 1_073_741_824.0;
        let used_gb = d.used as f64 / 1_073_741_824.0;
        let free_gb = d.free as f64 / 1_073_741_824.0;
        let used_pct = if d.total > 0 { used_gb / total_gb * 100.0 } else { 0.0 };
        
        Row::new(vec![
            Cell::from(d.name.as_str()),
            Cell::from(d.mountpoint.as_str()),
            Cell::from(format!("{:.2} GB", total_gb)),
            Cell::from(format!("{:.2} GB", used_gb)),
            Cell::from(format!("{:.2} GB", free_gb)),
            Cell::from(format!("{:.1}%", used_pct)),
            Cell::from(d.fs_type.as_str()),
            Cell::from(if d.is_removable { "Yes" } else { "No" }),
        ])
    }).collect();

    let widths = [
        Constraint::Percentage(10),
        Constraint::Percentage(20),
        Constraint::Percentage(12),
        Constraint::Percentage(12),
        Constraint::Percentage(12),
        Constraint::Percentage(10),
        Constraint::Percentage(12),
        Constraint::Percentage(12),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Device", "Mountpoint", "Total", "Used", "Free", "Use%", "FS", "Removable"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title(format!("Disks ({})", detector.disks.len())));
    f.render_widget(table, area);
}

fn render_network(f: &mut Frame, detector: &HardwareDetector, area: Rect) {
    let rows: Vec<Row> = detector.networks.iter().map(|n| {
        Row::new(vec![
            Cell::from(n.name.as_str()),
            Cell::from(n.mac_address.as_str()),
            Cell::from(n.ip_addresses.join(", ")),
            Cell::from(format!("{} Mbps", n.speed / 1_000_000)),
            Cell::from(n.duplex.as_str()),
            Cell::from(n.state.as_str()),
            Cell::from(format!("{:.2} MB", n.rx_bytes as f64 / 1_048_576.0)),
            Cell::from(format!("{:.2} MB", n.tx_bytes as f64 / 1_048_576.0)),
        ])
    }).collect();

    let widths = [
        Constraint::Percentage(10),
        Constraint::Percentage(15),
        Constraint::Percentage(25),
        Constraint::Percentage(12),
        Constraint::Percentage(10),
        Constraint::Percentage(10),
        Constraint::Percentage(9),
        Constraint::Percentage(9),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Interface", "MAC", "IP Addresses", "Speed", "Duplex", "State", "RX", "TX"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title(format!("Network Interfaces ({})", detector.networks.len())));
    f.render_widget(table, area);
}

fn run_cli(cli: Cli, detector: &mut HardwareDetector) -> Result<()> {
    detector.detect_all()?;
    
    if let Some(cmd) = cli.command {
        match cmd {
            Commands::Pci(args) => {
                for dev in &detector.pci_devices {
                    if let Some(cls) = &args.class {
                        if !dev.class.contains(cls) { continue; }
                    }
                    println!("{:12} {:20} {:10}:{}  {} / {}  {}  {}", 
                        dev.slot, dev.class, dev.vendor_id, dev.device_id,
                        dev.vendor_name, dev.device_name,
                        dev.driver.as_deref().unwrap_or("-"),
                        dev.kernel_module.as_deref().unwrap_or("-")
                    );
                }
            }
            Commands::Usb(args) => {
                for dev in &detector.usb_devices {
                    println!("{}:{} {:}:{}  {} / {}  {}  {}  {}", 
                        dev.bus, dev.device, dev.vendor_id, dev.product_id,
                        dev.vendor_name, dev.product_name,
                        dev.class, dev.driver.as_deref().unwrap_or("-"), dev.speed
                    );
                }
            }
            Commands::Sensors => {
                for s in &detector.sensors {
                    let status = if let Some(crit) = s.critical {
                        if s.value >= crit { "CRITICAL" }
                        else if let Some(high) = s.high { if s.value >= high { "HIGH" } else { "OK" } }
                        else { "OK" }
                    } else { "OK" };
                    println!("{}/{}  {:.1} {}  (high: {}, crit: {})  [{}]", 
                        s.name, s.label, s.value, s.unit,
                        s.high.map(|h| format!("{:.1}", h)).unwrap_or_else(|| "-".to_string()),
                        s.critical.map(|c| format!("{:.1}", c)).unwrap_or_else(|| "-".to_string()),
                        status
                    );
                }
            }
            Commands::Cpu => {
                if let Some(cpu) = &detector.cpu_info {
                    println!("Name: {}", cpu.name);
                    println!("Vendor: {}", cpu.vendor);
                    println!("Cores: {} / Threads: {}", cpu.cores, cpu.threads);
                    println!("Frequency: {} MHz (max: {} MHz)", cpu.frequency, cpu.max_frequency);
                    println!("Temperature: {}", cpu.temperature.map(|t| format!("{:.1}°C", t)).unwrap_or_else(|| "N/A".to_string()));
                    println!("Features: {}", cpu.features.join(", "));
                }
            }
            Commands::Memory => {
                if let Some(mem) = &detector.memory_info {
                    println!("Total: {:.2} GB", mem.total as f64 / 1_073_741_824.0);
                    println!("Used: {:.2} GB", mem.used as f64 / 1_073_741_824.0);
                    println!("Available: {:.2} GB", mem.available as f64 / 1_073_741_824.0);
                    println!("Swap Total: {:.2} GB", mem.swap_total as f64 / 1_073_741_824.0);
                    println!("Swap Used: {:.2} GB", mem.swap_used as f64 / 1_073_741_824.0);
                    println!("Swap Free: {:.2} GB", mem.swap_free as f64 / 1_073_741_824.0);
                }
            }
            Commands::Disk => {
                for d in &detector.disks {
                    println!("{} ({})  {:.2}G / {:.2}G free  {}  {}", 
                        d.name, d.mountpoint,
                        d.total as f64 / 1_073_741_824.0,
                        d.free as f64 / 1_073_741_824.0,
                        d.fs_type,
                        if d.is_removable { "removable" } else { "fixed" }
                    );
                }
            }
            Commands::Network => {
                for n in &detector.networks {
                    println!("{}: {}  {}  {}Mbps {}  {}  RX: {:.1}MB TX: {:.1}MB",
                        n.name, n.mac_address, n.ip_addresses.join(", "),
                        n.speed / 1_000_000, n.duplex, n.state,
                        n.rx_bytes as f64 / 1_048_576.0, n.tx_bytes as f64 / 1_048_576.0
                    );
                }
            }
            Commands::Summary => {
                println!("=== Hardware Summary ===");
                if let Some(cpu) = &detector.cpu_info {
                    println!("CPU: {} ({} cores, {} threads)", cpu.name, cpu.cores, cpu.threads);
                }
                if let Some(mem) = &detector.memory_info {
                    println!("Memory: {:.1} GB total, {:.1} GB used", 
                        mem.total as f64 / 1_073_741_824.0,
                        mem.used as f64 / 1_073_741_824.0);
                }
                println!("PCI Devices: {}", detector.pci_devices.len());
                println!("USB Devices: {}", detector.usb_devices.len());
                println!("Sensors: {}", detector.sensors.len());
                println!("Disks: {}", detector.disks.len());
                println!("Network Interfaces: {}", detector.networks.len());
            }
            Commands::Modules => {
                let modules = detector.detect_modules()?;
                for m in modules {
                    println!("{}", m);
                }
            }
            Commands::Export { output } => {
                detector.export_json(&output)?;
                println!("Exported to {}", output.display());
            }
        }
    }
    
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let mut detector = HardwareDetector::new();

    if cli.tui || cli.command.is_none() {
        run_tui(detector)?;
    } else {
        run_cli(cli, &mut detector)?;
    }

    Ok(())
}