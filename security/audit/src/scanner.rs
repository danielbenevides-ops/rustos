//! Automated scanner with JSON/Markdown output

use crate::common::*;
use crate::{kernel, userspace, memory, network, container, supply_chain};
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;
use chrono::{DateTime, Utc};
use uuid::Uuid;
use handlebars::Handlebars;
use serde_json::json;

/// Main scanner orchestrator
pub struct SecurityScanner {
    engine: AuditEngine,
    output_format: OutputFormat,
    output_path: Option<String>,
    verbose: bool,
    fail_on_severity: Option<Severity>,
}

impl SecurityScanner {
    pub fn new(context: AuditContext, output_format: OutputFormat, output_path: Option<String>) -> Self {
        let mut engine = AuditEngine::new(context);
        
        // Register all checks
        let kernel_checks = kernel::KernelHardeningChecks::new();
        for check in kernel_checks.all_checks() {
            engine.register_check(check.clone_box());
        }
        
        let userspace_checks = userspace::UserspaceHardeningChecks::new();
        for check in userspace_checks.all_checks() {
            engine.register_check(check.clone_box());
        }
        
        let memory_checks = memory::MemoryProtectionChecks::new();
        for check in memory_checks.all_checks() {
            engine.register_check(check.clone_box());
        }
        
        let network_checks = network::NetworkSecurityChecks::new();
        for check in network_checks.all_checks() {
            engine.register_check(check.clone_box());
        }
        
        let container_checks = container::ContainerSecurityChecks::new();
        for check in container_checks.all_checks() {
            engine.register_check(check.clone_box());
        }
        
        let supply_chain_checks = supply_chain::SupplyChainChecks::new();
        for check in supply_chain_checks.all_checks() {
            engine.register_check(check.clone_box());
        }
        
        Self {
            engine,
            output_format,
            output_path,
            verbose: false,
            fail_on_severity: None,
        }
    }
    
    pub fn with_verbose(mut self, verbose: bool) -> Self {
        self.verbose = verbose;
        self
    }
    
    pub fn with_fail_on_severity(mut self, severity: Severity) -> Self {
        self.fail_on_severity = Some(severity);
        self
    }
    
    pub async fn run(&mut self) -> Result<AuditReport> {
        let start = Instant::now();
        
        if self.verbose {
            println!("Starting security audit...");
            println!("Audit ID: {}", self.engine.context.audit_id);
            println!("Hostname: {}", self.engine.context.hostname);
        }
        
        // Gather system context
        self.gather_context().await?;
        
        // Run all checks
        let findings = self.engine.run_all().await?;
        
        let duration = start.elapsed();
        
        if self.verbose {
            println!("Audit completed in {:.2}s", duration.as_secs_f64());
            println!("Total findings: {}", findings.len());
        }
        
        // Generate summary
        let summary = self.generate_summary(&findings);
        
        let report = AuditReport {
            audit_id: self.engine.context.audit_id,
            timestamp: self.engine.context.timestamp,
            context: self.engine.context.clone(),
            findings,
            summary,
            metadata: ReportMetadata {
                version: env!("CARGO_PKG_VERSION").to_string(),
                generator: "rustos-security-audit".to_string(),
                scan_duration_ms: duration.as_millis() as u64,
                scanned_by: std::env::var("USER").unwrap_or_else(|_| "unknown".to_string()),
            },
        };
        
        // Output report
        self.output_report(&report).await?;
        
        // Check fail threshold
        if let Some(threshold) = self.fail_on_severity {
            let max_severity = report.findings.iter()
                .map(|f| f.severity)
                .max()
                .unwrap_or(Severity::Info);
            if max_severity >= threshold {
                anyhow::bail!("Findings exceed severity threshold: {:?} >= {:?}", max_severity, threshold);
            }
        }
        
        Ok(report)
    }
    
    async fn gather_context(&mut self) -> Result<()> {
        let ctx = &mut self.engine.context;
        
        // Hostname
        ctx.hostname = hostname::get()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        
        // Kernel version
        ctx.kernel_version = std::fs::read_to_string("/proc/version")
            .unwrap_or_default()
            .trim()
            .to_string();
        
        // Kernel config
        if Path::new("/proc/config.gz").exists() {
            ctx.kernel_config = Some("/proc/config.gz".to_string());
        } else if let Ok(entries) = fs::read_dir("/boot") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("config-") {
                    ctx.kernel_config = Some(entry.path().display().to_string());
                    break;
                }
            }
        }
        
        // Architecture
        ctx.architecture = std::env::consts::ARCH.to_string();
        
        // CPU info
        ctx.cpu_info = self.gather_cpu_info().await?;
        
        // Memory info
        ctx.memory_info = self.gather_memory_info().await?;
        
        // Boot parameters
        if let Ok(cmdline) = std::fs::read_to_string("/proc/cmdline") {
            for param in cmdline.split_whitespace() {
                if let Some(eq) = param.find('=') {
                    ctx.boot_params.insert(param[..eq].to_string(), param[eq+1..].to_string());
                } else {
                    ctx.boot_params.insert(param.to_string(), "true".to_string());
                }
            }
        }
        
        // Loaded modules
        if let Ok(modules) = std::fs::read_to_string("/proc/modules") {
            ctx.loaded_modules = modules.lines()
                .filter_map(|l| l.split_whitespace().next().map(|s| s.to_string()))
                .collect();
        }
        
        // Running processes
        ctx.running_processes = self.gather_processes().await?;
        
        // Network interfaces
        ctx.network_interfaces = self.gather_network_interfaces().await?;
        
        // Mounted filesystems
        ctx.mounted_filesystems = self.gather_mounts().await?;
        
        // Container runtime
        ctx.container_runtime = self.detect_container_runtime().await?;
        
        // SELinux
        ctx.selinux_status = self.check_selinux().await?;
        
        // AppArmor
        ctx.apparmor_status = self.check_apparmor().await?;
        
        // Landlock
        ctx.landlock_status = self.check_landlock().await?;
        
        // Seccomp
        ctx.seccomp_status = self.check_seccomp().await?;
        
        Ok(())
    }
    
    async fn gather_cpu_info(&self) -> Result<CpuInfo> {
        let mut info = CpuInfo::default();
        
        if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
            for line in cpuinfo.lines() {
                if let Some(colon) = line.find(':') {
                    let key = line[..colon].trim();
                    let value = line[colon+1..].trim();
                    match key {
                        "vendor_id" => info.vendor = value.to_string(),
                        "model name" => info.model = value.to_string(),
                        "cpu cores" => info.cores = value.parse().unwrap_or(0),
                        "siblings" => info.threads = value.parse().unwrap_or(0),
                        "flags" => {
                            info.features = value.split_whitespace().map(|s| s.to_string()).collect();
                            info.smt_enabled = value.contains("ht");
                            info.sgx_enabled = value.contains("sgx");
                        }
                        _ => {}
                    }
                }
            }
        }
        
        // Check for microcode
        if let Ok(microcode) = std::fs::read_to_string("/proc/cpuinfo") {
            for line in microcode.lines() {
                if line.starts_with("microcode") {
                    if let Some(colon) = line.find(':') {
                        info.microcode_version = Some(line[colon+1..].trim().to_string());
                    }
                }
            }
        }
        
        // Check for TME/TDX
        info.tme_enabled = info.features.contains(&"tme".to_string());
        info.tdx_enabled = info.features.contains(&"tdx".to_string());
        
        Ok(info)
    }
    
    async fn gather_memory_info(&self) -> Result<MemoryInfo> {
        let mut info = MemoryInfo::default();
        
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                if let Some(colon) = line.find(':') {
                    let key = line[..colon].trim();
                    let value = line[colon+1..].trim().split_whitespace().next().unwrap_or("0");
                    let kb = value.parse::<u64>().unwrap_or(0);
                    match key {
                        "MemTotal" => info.total_bytes = kb * 1024,
                        "MemAvailable" => info.available_bytes = kb * 1024,
                        "HugePages_Total" => {
                            // Would need to parse size
                        }
                        _ => {}
                    }
                }
            }
        }
        
        // Check for memory encryption
        if Path::new("/sys/kernel/mm/sme").exists() {
            info.encryption.sme_active = true;
        }
        
        Ok(info)
    }
    
    async fn gather_processes(&self) -> Result<Vec<ProcessInfo>> {
        let mut processes = Vec::new();
        
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if let Ok(pid) = name.parse::<u32>() {
                    if let Ok(proc) = self.read_process_info(pid).await {
                        processes.push(proc);
                    }
                }
            }
        }
        
        Ok(processes)
    }
    
    async fn read_process_info(&self, pid: u32) -> Result<ProcessInfo> {
        let mut info = ProcessInfo {
            pid,
            ppid: 0,
            name: String::new(),
            exe: String::new(),
            cmdline: Vec::new(),
            uid: 0,
            gid: 0,
            euid: 0,
            egid: 0,
            capabilities: CapabilitySet::default(),
            seccomp_mode: None,
            memory_maps: Vec::new(),
            open_files: Vec::new(),
            network_connections: Vec::new(),
        };
        
        // Read stat
        if let Ok(stat) = std::fs::read_to_string(format!("/proc/{}/stat", pid)) {
            let parts: Vec<&str> = stat.split_whitespace().collect();
            if parts.len() > 3 {
                info.name = parts[1].trim_matches('(').trim_matches(')').to_string();
                info.ppid = parts[3].parse().unwrap_or(0);
            }
        }
        
        // Read cmdline
        if let Ok(cmdline) = std::fs::read_to_string(format!("/proc/{}/cmdline", pid)) {
            info.cmdline = cmdline.split('\0').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
        }
        
        // Read exe symlink
        if let Ok(exe) = fs::read_link(format!("/proc/{}/exe", pid)) {
            info.exe = exe.display().to_string();
        }
        
        // Read status for UID/GID
        if let Ok(status) = std::fs::read_to_string(format!("/proc/{}/status", pid)) {
            for line in status.lines() {
                if let Some(colon) = line.find(':') {
                    let key = line[..colon].trim();
                    let value = line[colon+1..].trim();
                    match key {
                        "Uid" => {
                            let uids: Vec<u32> = value.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                            if uids.len() >= 4 { info.uid = uids[0]; info.euid = uids[1]; }
                        }
                        "Gid" => {
                            let gids: Vec<u32> = value.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                            if gids.len() >= 4 { info.gid = gids[0]; info.egid = gids[1]; }
                        }
                        "CapEff" => info.capabilities.effective = self.parse_caps(value),
                        "CapPrm" => info.capabilities.permitted = self.parse_caps(value),
                        "CapInh" => info.capabilities.inheritable = self.parse_caps(value),
                        "CapBnd" => info.capabilities.bounding = self.parse_caps(value),
                        "CapAmb" => info.capabilities.ambient = self.parse_caps(value),
                        "Seccomp" => {
                            if value == "0" { info.seccomp_mode = Some(SeccompMode::Disabled); }
                            else if value == "1" { info.seccomp_mode = Some(SeccompMode::Strict); }
                            else if value.starts_with("2 ") { info.seccomp_mode = Some(SeccompMode::Filter(value[2..].to_string())); }
                        }
                        _ => {}
                    }
                }
            }
        }
        
        // Read memory maps
        if let Ok(maps) = std::fs::read_to_string(format!("/proc/{}/maps", pid)) {
            for line in maps.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 6 {
                    let addr_range = parts[0];
                    let perms = parts[1];
                    let offset = parts[2];
                    let device = parts[3];
                    let inode = parts[4].parse().unwrap_or(0);
                    let pathname = if parts.len() > 5 { Some(parts[5..].join(" ")) } else { None };
                    
                    let addr_parts: Vec<&str> = addr_range.split('-').collect();
                    if addr_parts.len() == 2 {
                        let start = u64::from_str_radix(addr_parts[0], 16).unwrap_or(0);
                        let end = u64::from_str_radix(addr_parts[1], 16).unwrap_or(0);
                        
                        info.memory_maps.push(MemoryMap {
                            start, end, permissions: perms.to_string(),
                            offset: u64::from_str_radix(offset, 16).unwrap_or(0),
                            device: device.to_string(), inode, pathname,
                        });
                    }
                }
            }
        }
        
        // Read open files
        if let Ok(fd_dir) = fs::read_dir(format!("/proc/{}/fd", pid)) {
            for entry in fd_dir.flatten() {
                if let Ok(target) = fs::read_link(entry.path()) {
                    info.open_files.push(OpenFile {
                        fd: entry.file_name().to_string_lossy().parse().unwrap_or(0),
                        path: target.display().to_string(),
                        flags: 0, mode: 0,
                    });
                }
            }
        }
        
        // Read network connections (simplified)
        // Would need to parse /proc/net/tcp, /proc/net/udp, etc.
        
        Ok(info)
    }
    
    fn parse_caps(&self, value: &str) -> Vec<String> {
        // Parse capability hex mask
        let mut caps = Vec::new();
        if let Ok(mask) = u64::from_str_radix(value, 16) {
            for i in 0..64 {
                if mask & (1 << i) != 0 {
                    caps.push(format!("CAP_{}", i));
                }
            }
        }
        caps
    }
    
    async fn gather_network_interfaces(&self) -> Result<Vec<NetworkInterface>> {
        let mut interfaces = Vec::new();
        
        if let Ok(entries) = fs::read_dir("/sys/class/net") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name == "lo" { continue; }
                
                let mut iface = NetworkInterface {
                    name: name.clone(),
                    index: 0,
                    mac: None,
                    mtu: 0,
                    flags: Vec::new(),
                    addresses: Vec::new(),
                    stats: InterfaceStats::default(),
                };
                
                // Read index
                if let Ok(idx) = std::fs::read_to_string(format!("/sys/class/net/{}/ifindex", name)) {
                    iface.index = idx.trim().parse().unwrap_or(0);
                }
                
                // Read MAC
                if let Ok(mac) = std::fs::read_to_string(format!("/sys/class/net/{}/address", name)) {
                    iface.mac = Some(mac.trim().to_string());
                }
                
                // Read MTU
                if let Ok(mtu) = std::fs::read_to_string(format!("/sys/class/net/{}/mtu", name)) {
                    iface.mtu = mtu.trim().parse().unwrap_or(0);
                }
                
                // Read flags
                if let Ok(flags) = std::fs::read_to_string(format!("/sys/class/net/{}/flags", name)) {
                    let flag_val = u32::from_str_radix(flags.trim(), 16).unwrap_or(0);
                    if flag_val & 0x1 != 0 { iface.flags.push("UP".to_string()); }
                    if flag_val & 0x2 != 0 { iface.flags.push("BROADCAST".to_string()); }
                    if flag_val & 0x4 != 0 { iface.flags.push("DEBUG".to_string()); }
                    if flag_val & 0x8 != 0 { iface.flags.push("LOOPBACK".to_string()); }
                    if flag_val & 0x10 != 0 { iface.flags.push("POINTOPOINT".to_string()); }
                    if flag_val & 0x20 != 0 { iface.flags.push("NOTRAILERS".to_string()); }
                    if flag_val & 0x40 != 0 { iface.flags.push("RUNNING".to_string()); }
                    if flag_val & 0x80 != 0 { iface.flags.push("NOARP".to_string()); }
                    if flag_val & 0x100 != 0 { iface.flags.push("PROMISC".to_string()); }
                    if flag_val & 0x200 != 0 { iface.flags.push("ALLMULTI".to_string()); }
                    if flag_val & 0x400 != 0 { iface.flags.push("MASTER".to_string()); }
                    if flag_val & 0x800 != 0 { iface.flags.push("SLAVE".to_string()); }
                    if flag_val & 0x1000 != 0 { iface.flags.push("MULTICAST".to_string()); }
                    if flag_val & 0x2000 != 0 { iface.flags.push("PORTSEL".to_string()); }
                    if flag_val & 0x4000 != 0 { iface.flags.push("AUTOMEDIA".to_string()); }
                    if flag_val & 0x8000 != 0 { iface.flags.push("DYNAMIC".to_string()); }
                }
                
                // Read addresses
                if let Ok(addrs) = std::fs::read_to_string(format!("/proc/net/if_inet6")) {
                    for line in addrs.lines() {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if parts.len() >= 6 && parts[5] == name {
                            let addr = format!("{}:{}:{}:{}:{}:{}:{}:{}",
                                &parts[0][0..4], &parts[0][4..8], &parts[0][8..12], &parts[0][12..16],
                                &parts[0][16..20], &parts[0][20..24], &parts[0][24..28], &parts[0][28..32]);
                            iface.addresses.push(IpAddress {
                                address: addr,
                                prefix_len: u8::from_str_radix(parts[1], 16).unwrap_or(64),
                                scope: parts[2].to_string(),
                            });
                        }
                    }
                }
                
                // Read stats
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/rx_bytes", name)) {
                    iface.stats.rx_bytes = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/tx_bytes", name)) {
                    iface.stats.tx_bytes = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/rx_packets", name)) {
                    iface.stats.rx_packets = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/tx_packets", name)) {
                    iface.stats.tx_packets = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/rx_errors", name)) {
                    iface.stats.rx_errors = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/tx_errors", name)) {
                    iface.stats.tx_errors = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/rx_dropped", name)) {
                    iface.stats.rx_dropped = stats.trim().parse().unwrap_or(0);
                }
                if let Ok(stats) = std::fs::read_to_string(format!("/sys/class/net/{}/statistics/tx_dropped", name)) {
                    iface.stats.tx_dropped = stats.trim().parse().unwrap_or(0);
                }
                
                interfaces.push(iface);
            }
        }
        
        Ok(interfaces)
    }
    
    async fn gather_mounts(&self) -> Result<Vec<MountInfo>> {
        let mut mounts = Vec::new();
        
        if let Ok(mounts_content) = std::fs::read_to_string("/proc/self/mountinfo") {
            for line in mounts_content.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 10 {
                    mounts.push(MountInfo {
                        mount_id: parts[0].parse().unwrap_or(0),
                        parent_id: parts[1].parse().unwrap_or(0),
                        major: parts[2].split(':').next().unwrap_or("0").parse().unwrap_or(0),
                        minor: parts[2].split(':').nth(1).unwrap_or("0").parse().unwrap_or(0),
                        root: parts[3].to_string(),
                        mount_point: parts[4].to_string(),
                        fs_type: parts[8].to_string(),
                        options: parts[5].split(',').map(|s| s.to_string()).collect(),
                        source: parts[9].to_string(),
                    });
                }
            }
        }
        
        Ok(mounts)
    }
    
    async fn detect_container_runtime(&self) -> Result<Option<ContainerRuntime>> {
        if which::which("docker").is_ok() {
            if let Ok(output) = std::process::Command::new("docker").args(["version", "--format", "{{.Server.Version}}"]).output() {
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(Some(ContainerRuntime {
                    name: "docker".to_string(),
                    version,
                    rootless: false, // Would need to check
                    cgroup_version: CgroupVersion::V2, // Would need to check
                    seccomp_profile: None,
                    apparmor_profile: None,
                }));
            }
        }
        
        if which::which("podman").is_ok() {
            if let Ok(output) = std::process::Command::new("podman").args(["version", "--format", "{{.Version}}"]).output() {
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(Some(ContainerRuntime {
                    name: "podman".to_string(),
                    version,
                    rootless: true,
                    cgroup_version: CgroupVersion::V2,
                    seccomp_profile: None,
                    apparmor_profile: None,
                }));
            }
        }
        
        if which::which("containerd").is_ok() {
            if let Ok(output) = std::process::Command::new("ctr").args(["version"]).output() {
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(Some(ContainerRuntime {
                    name: "containerd".to_string(),
                    version,
                    rootless: false,
                    cgroup_version: CgroupVersion::V2,
                    seccomp_profile: None,
                    apparmor_profile: None,
                }));
            }
        }
        
        Ok(None)
    }
    
    async fn check_selinux(&self) -> Result<Option<SELinuxStatus>> {
        let enabled = Path::new("/sys/fs/selinux/enforce").exists();
        if !enabled {
            return Ok(Some(SELinuxStatus {
                enabled: false,
                enforcing: false,
                policy_version: 0,
                mode: SELinuxMode::Disabled,
                mls_enabled: false,
            }));
        }
        
        let enforcing = std::fs::read_to_string("/sys/fs/selinux/enforce")
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        
        let policy_version = std::fs::read_to_string("/sys/fs/selinux/policyvers")
            .map(|s| s.trim().parse().unwrap_or(0))
            .unwrap_or(0);
        
        let mls_enabled = std::fs::read_to_string("/sys/fs/selinux/mls")
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        
        Ok(Some(SELinuxStatus {
            enabled: true,
            enforcing,
            policy_version,
            mode: if enforcing { SELinuxMode::Enforcing } else { SELinuxMode::Permissive },
            mls_enabled,
        }))
    }
    
    async fn check_apparmor(&self) -> Result<Option<AppArmorStatus>> {
        let enabled = Path::new("/sys/kernel/security/apparmor").exists();
        if !enabled {
            return Ok(Some(AppArmorStatus {
                enabled: false,
                profiles_loaded: 0,
                profiles_enforcing: 0,
                profiles_complain: 0,
                profiles_unconfined: 0,
            }));
        }
        
        let profiles_content = std::fs::read_to_string("/sys/kernel/security/apparmor/profiles")
            .unwrap_or_default();
        
        let mut profiles_loaded = 0;
        let mut profiles_enforcing = 0;
        let mut profiles_complain = 0;
        let mut profiles_unconfined = 0;
        
        for line in profiles_content.lines() {
            profiles_loaded += 1;
            if line.contains("(enforce)") { profiles_enforcing += 1; }
            else if line.contains("(complain)") { profiles_complain += 1; }
            else if line.contains("(unconfined)") { profiles_unconfined += 1; }
        }
        
        Ok(Some(AppArmorStatus {
            enabled: true,
            profiles_loaded,
            profiles_enforcing,
            profiles_complain,
            profiles_unconfined,
        }))
    }
    
    async fn check_landlock(&self) -> Result<Option<LandlockStatus>> {
        // Check kernel support via syscall
        // This is a simplified check
        let supported = Path::new("/sys/kernel/security/landlock").exists();
        
        Ok(Some(LandlockStatus {
            supported,
            version: 0, // Would need landlock_create_ruleset syscall
            rulesets: 0,
            access_fs: false,
            access_net: false,
        }))
    }
    
    async fn check_seccomp(&self) -> Result<Option<SeccompStatus>> {
        let supported = Path::new("/proc/sys/kernel/seccomp").exists();
        let tsync = false; // Would need kernel check
        let user_notif = false; // Would need kernel check
        
        Ok(Some(SeccompStatus {
            supported,
            tsync,
            filter_count: 0,
            user_notif,
        }))
    }
    
    fn generate_summary(&self, findings: &[Finding]) -> AuditSummary {
        let mut by_severity = HashMap::new();
        let mut by_category = HashMap::new();
        
        for finding in findings {
            *by_severity.entry(finding.severity).or_insert(0) += 1;
            // Category would need to be stored in finding
        }
        
        let passed = findings.iter().filter(|f| f.passed).count() as u32;
        let failed = findings.iter().filter(|f| !f.passed).count() as u32;
        
        // Calculate risk score (0-100)
        let risk_score = findings.iter().map(|f| {
            let severity_weight = match f.severity {
                Severity::Critical => 25.0,
                Severity::High => 15.0,
                Severity::Medium => 8.0,
                Severity::Low => 3.0,
                Severity::Info => 1.0,
            };
            if f.passed { 0.0 } else { severity_weight }
        }).sum::<f64>().min(100.0);
        
        AuditSummary {
            total_checks: findings.len() as u32,
            passed,
            failed,
            by_severity,
            by_category,
            risk_score,
        }
    }
    
    async fn output_report(&self, report: &AuditReport) -> Result<()> {
        let output = match self.output_format {
            OutputFormat::Json => self.format_json(report)?,
            OutputFormat::Markdown => self.format_markdown(report)?,
            OutputFormat::Html => self.format_html(report)?,
            OutputFormat::Csv => self.format_csv(report)?,
            OutputFormat::Sarif => self.format_sarif(report)?,
            OutputFormat::Junit => self.format_junit(report)?,
            OutputFormat::Pdf => self.format_pdf(report)?,
        };
        
        if let Some(path) = &self.output_path {
            fs::write(path, output)?;
            if self.verbose {
                println!("Report written to: {}", path);
            }
        } else {
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn format_json(&self, report: &AuditReport) -> Result<String> {
        Ok(serde_json::to_string_pretty(report)?)
    }
    
    fn format_markdown(&self, report: &AuditReport) -> Result<String> {
        let mut md = String::new();
        
        md.push_str(&format!("# Security Audit Report\n\n"));
        md.push_str(&format!("**Audit ID:** {}\n", report.audit_id));
        md.push_str(&format!("**Timestamp:** {}\n", report.timestamp.format("%Y-%m-%d %H:%M:%S UTC")));
        md.push_str(&format!("**Hostname:** {}\n", report.context.hostname));
        md.push_str(&format!("**Kernel:** {}\n", report.context.kernel_version));
        md.push_str(&format!("**Architecture:** {}\n", report.context.architecture));
        md.push_str(&format!("**Scan Duration:** {}ms\n\n", report.metadata.scan_duration_ms));
        
        md.push_str(&format!("## Summary\n\n"));
        md.push_str(&format!("- **Total Checks:** {}\n", report.summary.total_checks));
        md.push_str(&format!("- **Passed:** {}\n", report.summary.passed));
        md.push_str(&format!("- **Failed:** {}\n", report.summary.failed));
        md.push_str(&format!("- **Risk Score:** {:.1}/100\n\n", report.summary.risk_score));
        
        md.push_str("### By Severity\n\n");
        for (severity, count) in &report.summary.by_severity {
            md.push_str(&format!("- **{}:** {}\n", severity, count));
        }
        md.push_str("\n");
        
        md.push_str("## Findings\n\n");
        
        for finding in &report.findings {
            let status = if finding.passed { "✅ PASS" } else { "❌ FAIL" };
            md.push_str(&format!("### {} {} [{}]\n\n", status, finding.message, finding.severity));
            md.push_str(&format!("**Check ID:** {}\n", finding.check_id));
            md.push_str(&format!("**Severity:** {}\n", finding.severity));
            
            if let Some(details) = &finding.details {
                md.push_str(&format!("**Details:**\n```json\n{}\n```\n\n", serde_json::to_string_pretty(details)?));
            }
            
            if !finding.evidence.is_empty() {
                md.push_str("**Evidence:**\n");
                for ev in &finding.evidence {
                    md.push_str(&format!("- {}: {}\n", ev.source, ev.description));
                }
                md.push_str("\n");
            }
            
            if let Some(remediation) = &finding.remediation {
                md.push_str("**Remediation:**\n");
                md.push_str(&format!("{}\n\n", remediation.summary));
                for step in &remediation.steps {
                    md.push_str(&format!("{}. {}\n", step.order, step.description));
                    if let Some(cmd) = &step.command {
                        md.push_str(&format!("   ```bash\n   {}\n   ```\n", cmd));
                    }
                }
                md.push_str("\n");
            }
            
            if !finding.related_cves.is_empty() {
                md.push_str(&format!("**Related CVEs:** {}\n\n", finding.related_cves.join(", ")));
            }
            
            if !finding.compliance_refs.is_empty() {
                md.push_str("**Compliance References:**\n");
                for cr in &finding.compliance_refs {
                    md.push_str(&format!("- {}: {} ({})\n", cr.framework, cr.control_id, cr.title));
                }
                md.push_str("\n");
            }
            
            md.push_str("---\n\n");
        }
        
        Ok(md)
    }
    
    fn format_html(&self, report: &AuditReport) -> Result<String> {
        let template = include_str!("../../templates/report.html.hbs");
        let mut handlebars = Handlebars::new();
        handlebars.register_template_string("report", template)?;
        
        let data = json!({
            "report": report,
        });
        
        Ok(handlebars.render("report", &data)?)
    }
    
    fn format_csv(&self, report: &AuditReport) -> Result<String> {
        let mut csv = String::new();
        csv.push_str("check_id,passed,severity,message,details\n");
        
        for finding in &report.findings {
            let details = finding.details.as_ref()
                .map(|d| serde_json::to_string(d).unwrap_or_default())
                .unwrap_or_default()
                .replace('"', "\"\"");
            csv.push_str(&format!("\"{}\",{},\"{}\",\"{}\",\"{}\"\n",
                finding.check_id, finding.passed, finding.severity, finding.message, details));
        }
        
        Ok(csv)
    }
    
    fn format_sarif(&self, report: &AuditReport) -> Result<String> {
        let mut sarif = json!({
            "version": "2.1.0",
            "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
            "runs": [{
                "tool": {
                    "driver": {
                        "name": "rustos-security-audit",
                        "version": report.metadata.version,
                        "informationUri": "https://github.com/rustos/security-audit",
                        "rules": []
                    }
                },
                "results": []
            }]
        });
        
        let mut rule_map = HashMap::new();
        let mut results = Vec::new();
        
        for finding in &report.findings {
            let rule_id = finding.check_id.clone();
            
            if !rule_map.contains_key(&rule_id) {
                rule_map.insert(rule_id.clone(), json!({
                    "id": rule_id,
                    "name": finding.check_id,
                    "shortDescription": { "text": finding.message },
                    "fullDescription": { "text": finding.message },
                    "defaultConfiguration": { "level": self.severity_to_sarif(finding.severity) },
                    "helpUri": finding.related_cves.first().map(|c| format!("https://cve.mitre.org/cgi-bin/cvename.cgi?name={}", c)),
                }));
            }
            
            results.push(json!({
                "ruleId": rule_id,
                "level": self.severity_to_sarif(finding.severity),
                "message": { "text": finding.message },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": "system" },
                        "region": { "startLine": 1 }
                    }
                }],
                "properties": {
                    "passed": finding.passed,
                    "details": finding.details,
                    "evidence": finding.evidence,
                    "remediation": finding.remediation,
                    "relatedCVEs": finding.related_cves,
                    "complianceRefs": finding.compliance_refs,
                }
            }));
        }
        
        sarif["runs"][0]["tool"]["driver"]["rules"] = json!(rule_map.values().collect::<Vec<_>>());
        sarif["runs"][0]["results"] = json!(results);
        
        Ok(serde_json::to_string_pretty(&sarif)?)
    }
    
    fn severity_to_sarif(&self, severity: Severity) -> &'static str {
        match severity {
            Severity::Critical => "error",
            Severity::High => "error",
            Severity::Medium => "warning",
            Severity::Low => "note",
            Severity::Info => "none",
        }
    }
    
    fn format_junit(&self, report: &AuditReport) -> Result<String> {
        let mut xml = String::new();
        xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        xml.push_str(&format!("<testsuites name=\"rustos-security-audit\" timestamp=\"{}\">\n", 
            report.timestamp.format("%Y-%m-%dT%H:%M:%S")));
        xml.push_str(&format!("  <testsuite name=\"SecurityAudit\" tests=\"{}\" failures=\"{}\" time=\"{}\">\n",
            report.summary.total_checks, report.summary.failed, 
            report.metadata.scan_duration_ms as f64 / 1000.0));
        
        for finding in &report.findings {
            xml.push_str(&format!("    <testcase name=\"{}\" classname=\"{}\" time=\"0.001\">\n",
                finding.check_id, finding.severity));
            if !finding.passed {
                xml.push_str(&format!("      <failure message=\"{}\">{}</failure>\n",
                    finding.message, finding.message));
            }
            xml.push_str("    </testcase>\n");
        }
        
        xml.push_str("  </testsuite>\n");
        xml.push_str("</testsuites>\n");
        
        Ok(xml)
    }
    
    fn format_pdf(&self, _report: &AuditReport) -> Result<String> {
        // PDF generation would require additional dependencies
        Err(anyhow::anyhow!("PDF output not implemented - use HTML and convert"))
    }
}

/// Trait extension for cloning boxed checks
trait CloneBox {
    fn clone_box(&self) -> Box<dyn AuditCheck>;
}

impl<T> CloneBox for T 
where 
    T: AuditCheck + Clone,
{
    fn clone_box(&self) -> Box<dyn AuditCheck> {
        Box::new(self.clone())
    }
}

// Need to add Clone to all check types - this is a workaround
// In practice, we'd use a different pattern