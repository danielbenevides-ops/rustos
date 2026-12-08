use crate::config::{Config, HookConfig};
use crate::state::{DaemonState, HookResult, StateEvent};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use tokio::fs;
use tokio::process::Command as TokioCommand;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tracing::{debug, error, info, warn};

#[derive(Debug, Clone)]
pub struct HookContext {
    pub interface: String,
    pub reason: String,
    pub pid: u32,
    pub env: Vec<(String, String)>,
}

impl HookContext {
    pub fn new(interface: String, reason: String) -> Self {
        Self {
            interface,
            reason,
            pid: std::process::id(),
            env: Vec::new(),
        }
    }

    pub fn with_env(mut self, key: String, value: String) -> Self {
        self.env.push((key, value));
        self
    }
}

pub struct HookRunner {
    config: HookConfig,
    state: Arc<DaemonState>,
    running_hooks: Arc<tokio::sync::Mutex<HashSet<String>>>,
}

impl HookRunner {
    pub fn new(config: HookConfig, state: Arc<DaemonState>) -> Self {
        Self {
            config,
            state,
            running_hooks: Arc::new(tokio::sync::Mutex::new(HashSet::new())),
        }
    }

    pub async fn run_hooks(&self, ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Check if hooks are disabled for this reason
        if self.config.disable.contains(&ctx.reason) {
            debug!("Hook {} disabled", ctx.reason);
            return Ok(());
        }

        // Check if only specific hooks are enabled
        if !self.config.enable.is_empty() && !self.config.enable.contains(&ctx.reason) {
            debug!("Hook {} not in enable list", ctx.reason);
            return Ok(());
        }

        // Get hook scripts for this reason
        let scripts = self.find_hook_scripts(&ctx.reason).await?;
        
        for script in scripts {
            let hook_key = format!("{}:{}", ctx.interface, script.display());
            let mut running = self.running_hooks.lock().await;
            if running.contains(&hook_key) {
                warn!("Hook {} already running, skipping", hook_key);
                continue;
            }
            running.insert(hook_key.clone());
            drop(running);

            let state = self.state.clone();
            let interface = ctx.interface.clone();
            let script_path = script.clone();
            let ctx_clone = ctx.clone();
            
            tokio::spawn(async move {
                let result = Self::execute_hook(&script_path, &ctx_clone).await;
                let hook_result = match result {
                    Ok(_) => HookResult::Success,
                    Err(e) => HookResult::Failure(e.to_string()),
                };
                
                let running_hooks = state.get_running_hooks();
                let mut running = running_hooks.lock().await;
                running.remove(&hook_key);
                
                let sender = state.sender();
                let _ = sender.send(StateEvent::HookComplete(interface, hook_result));
            });
        }

        Ok(())
    }

    async fn find_hook_scripts(&self, reason: &str) -> Result<Vec<PathBuf>, Box<dyn std::error::Error + Send + Sync>> {
        let mut scripts = Vec::new();
        
        // Read hook directory
        let mut entries = fs::read_dir(&self.config.dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_file() {
                let name = path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                
                // Hook naming convention: <reason>-<name> or <name>
                if name.starts_with(&format!("{}-", reason)) || 
                   name == reason ||
                   name.ends_with(&format!("-{}", reason)) {
                    scripts.push(path);
                }
            }
        }
        
        // Sort for deterministic execution
        scripts.sort();
        
        Ok(scripts)
    }

    async fn execute_hook(script: &Path, ctx: &HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        info!("Executing hook: {} for {} ({})", script.display(), ctx.interface, ctx.reason);
        
        // Build environment
        let mut cmd = TokioCommand::new(script);
        cmd.arg(&ctx.interface)
           .arg(&ctx.reason);
        
        // Set standard environment variables
        cmd.env("interface", &ctx.interface)
           .env("reason", &ctx.reason)
           .env("pid", ctx.pid.to_string());
        
        // Add custom environment
        for (key, value) in &ctx.env {
            cmd.env(key, value);
        }
        
        // Set up stdio
        cmd.stdout(Stdio::piped())
           .stderr(Stdio::piped())
           .stdin(Stdio::null());
        
        // Execute with timeout
        let output = timeout(Duration::from_secs(30), cmd.output()).await??;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("Hook {} failed with status {}: {}", script.display(), output.status, stderr);
            return Err(format!("Hook failed: {}", stderr).into());
        }
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.is_empty() {
            debug!("Hook output: {}", stdout);
        }
        
        Ok(())
    }

    pub async fn run_builtin_hook(&self, ctx: HookContext, hook_type: BuiltinHook) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        match hook_type {
            BuiltinHook::Hostname => self.hook_hostname(ctx).await,
            BuiltinHook::Mtu => self.hook_mtu(ctx).await,
            BuiltinHook::Routes => self.hook_routes(ctx).await,
            BuiltinHook::Dns => self.hook_dns(ctx).await,
            BuiltinHook::Ntp => self.hook_ntp(ctx).await,
            BuiltinHook::Timesync => self.hook_timesync(ctx).await,
            BuiltinHook::Hostname6 => self.hook_hostname6(ctx).await,
        }
    }

    async fn hook_hostname(&self, ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if ctx.reason == "BOUND" || ctx.reason == "RENEW" || ctx.reason == "REBIND" {
            if let Some(hostname) = ctx.env.iter().find(|(k, _)| k == "new_hostname").map(|(_, v)| v) {
                info!("Setting hostname to {}", hostname);
                // In a real implementation, this would use sethostname syscall
                // For now, just log
            }
        }
        Ok(())
    }

    async fn hook_mtu(&self, ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if ctx.reason == "BOUND" || ctx.reason == "RENEW" || ctx.reason == "REBIND" {
            if let Some(mtu_str) = ctx.env.iter().find(|(k, _)| k == "new_interface_mtu").map(|(_, v)| v) {
                if let Ok(mtu) = mtu_str.parse::<u32>() {
                    info!("Setting MTU to {} on {}", mtu, ctx.interface);
                    // Use interface manager to set MTU
                }
            }
        }
        Ok(())
    }

    async fn hook_routes(&self, _ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Routes are handled by the main state machine
        Ok(())
    }

    async fn hook_dns(&self, _ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // DNS configuration is handled by the main state machine
        // This hook would update /etc/resolv.conf or use resolvconf
        Ok(())
    }

    async fn hook_ntp(&self, _ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // NTP server configuration
        Ok(())
    }

    async fn hook_timesync(&self, _ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // timesyncd configuration
        Ok(())
    }

    async fn hook_hostname6(&self, _ctx: HookContext) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // IPv6 hostname handling
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum BuiltinHook {
    Hostname,
    Mtu,
    Routes,
    Dns,
    Ntp,
    Timesync,
    Hostname6,
}

impl DaemonState {
    pub fn get_running_hooks(&self) -> Arc<tokio::sync::Mutex<HashSet<String>>> {
        // This would be stored in the state
        // For now, create a new one (in real impl, add field to DaemonState)
        Arc::new(tokio::sync::Mutex::new(HashSet::new()))
    }
}

/// Hook environment variable builders
pub mod env {
    use std::net::{Ipv4Addr, Ipv6Addr};
    use ipnet::{Ipv4Net, Ipv6Net};
    
    pub fn dhcpv4_lease_env(lease: &crate::state::Dhcpv4Lease) -> Vec<(String, String)> {
        let mut env = Vec::new();
        env.push(("new_ip_address".to_string(), lease.ip.to_string()));
        env.push(("new_subnet_mask".to_string(), lease.subnet_mask.to_string()));
        env.push(("new_network_number".to_string(), lease.ip.to_string())); // Simplified
        env.push(("new_broadcast_address".to_string(), calculate_broadcast(lease.ip, lease.subnet_mask).to_string()));
        
        for (i, router) in lease.routers.iter().enumerate() {
            env.push((format!("new_routers{}", i), router.to_string()));
        }
        env.push(("new_routers".to_string(), lease.routers.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(" ")));
        
        for (i, dns) in lease.dns_servers.iter().enumerate() {
            env.push((format!("new_domain_name_servers{}", i), dns.to_string()));
        }
        env.push(("new_domain_name_servers".to_string(), lease.dns_servers.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(" ")));
        
        if let Some(domain) = &lease.domain_name {
            env.push(("new_domain_name".to_string(), domain.clone()));
        }
        if let Some(hostname) = &lease.hostname {
            env.push(("new_hostname".to_string(), hostname.clone()));
        }
        
        env.push(("new_dhcp_lease_time".to_string(), lease.lease_time.to_string()));
        env.push(("new_dhcp_server_identifier".to_string(), lease.server_id.to_string()));
        
        env
    }
    
    pub fn dhcpv6_lease_env(lease: &crate::state::Dhcpv6Lease) -> Vec<(String, String)> {
        let mut env = Vec::new();
        
        for (i, addr) in lease.addresses.iter().enumerate() {
            env.push((format!("new_ip6_address{}", i), format!("{}/{}", addr.addr, addr.prefix_len)));
        }
        env.push(("new_ip6_address".to_string(), 
            lease.addresses.iter().map(|a| format!("{}/{}", a.addr, a.prefix_len)).collect::<Vec<_>>().join(" ")));
        
        for (i, prefix) in lease.prefixes.iter().enumerate() {
            env.push((format!("new_ip6_prefix{}", i), format!("{}/{}", prefix.prefix, prefix.prefix_len)));
        }
        
        for (i, dns) in lease.dns_servers.iter().enumerate() {
            env.push((format!("new_dhcp6_name_servers{}", i), dns.to_string()));
        }
        env.push(("new_dhcp6_name_servers".to_string(), 
            lease.dns_servers.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(" ")));
        
        for (i, domain) in lease.domain_search.iter().enumerate() {
            env.push((format!("new_dhcp6_domain_search{}", i), domain.clone()));
        }
        env.push(("new_dhcp6_domain_search".to_string(), lease.domain_search.join(" ")));
        
        env
    }
    
    pub fn ipv4ll_env(ip: Ipv4Addr) -> Vec<(String, String)> {
        let mut env = Vec::new();
        env.push(("new_ip_address".to_string(), ip.to_string()));
        env.push(("new_subnet_mask".to_string(), "255.255.0.0".to_string()));
        env.push(("new_network_number".to_string(), "169.254.0.0".to_string()));
        env.push(("new_broadcast_address".to_string(), "169.254.255.255".to_string()));
        env
    }
    
    fn calculate_broadcast(ip: Ipv4Addr, mask: Ipv4Addr) -> Ipv4Addr {
        let ip_u32 = u32::from(ip);
        let mask_u32 = u32::from(mask);
        Ipv4Addr::from(ip_u32 | !mask_u32)
    }
}