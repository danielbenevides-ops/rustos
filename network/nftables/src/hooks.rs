//! dhcpcd hook integration for dynamic firewall updates

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use crate::{Error, Result};
use crate::firewall::Firewall;
use crate::nat::NatManager;
use crate::schema::Family;

/// dhcpcd hook events
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HookEvent {
    /// Interface brought up
    Up,
    /// Interface brought down
    Down,
    /// IP address added
    AddAddress,
    /// IP address removed
    DelAddress,
    /// Route added
    AddRoute,
    /// Route removed
    DelRoute,
    /// DHCP lease obtained
    Lease,
    /// DHCP lease renewed
    Renew,
    /// DHCP lease expired
    Expire,
    /// Interface carrier lost
    CarrierLost,
    /// Interface carrier acquired
    CarrierAcquired,
}

impl HookEvent {
    pub fn from_env() -> Option<Self> {
        std::env::var("DHCPCD_EVENT").ok().and_then(|e| match e.as_str() {
            "up" => Some(HookEvent::Up),
            "down" => Some(HookEvent::Down),
            "add-address" => Some(HookEvent::AddAddress),
            "del-address" => Some(HookEvent::DelAddress),
            "add-route" => Some(HookEvent::AddRoute),
            "del-route" => Some(HookEvent::DelRoute),
            "lease" => Some(HookEvent::Lease),
            "renew" => Some(HookEvent::Renew),
            "expire" => Some(HookEvent::Expire),
            "carrier-lost" => Some(HookEvent::CarrierLost),
            "carrier-acquired" => Some(HookEvent::CarrierAcquired),
            _ => None,
        })
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            HookEvent::Up => "up",
            HookEvent::Down => "down",
            HookEvent::AddAddress => "add-address",
            HookEvent::DelAddress => "del-address",
            HookEvent::AddRoute => "add-route",
            HookEvent::DelRoute => "del-route",
            HookEvent::Lease => "lease",
            HookEvent::Renew => "renew",
            HookEvent::Expire => "expire",
            HookEvent::CarrierLost => "carrier-lost",
            HookEvent::CarrierAcquired => "carrier-acquired",
        }
    }
}

/// dhcpcd hook context
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookContext {
    pub event: HookEvent,
    pub interface: String,
    pub ip_address: Option<IpAddr>,
    pub prefix_len: Option<u8>,
    pub broadcast: Option<IpAddr>,
    pub gateway: Option<IpAddr>,
    pub dhcp_server: Option<IpAddr>,
    pub lease_time: Option<u32>,
    pub renewal_time: Option<u32>,
    pub rebind_time: Option<u32>,
    pub dns_servers: Vec<IpAddr>,
    pub domain_search: Vec<String>,
    pub mtu: Option<u16>,
    pub reason: Option<String>,
}

impl HookContext {
    pub fn from_env() -> Result<Self> {
        let event = HookEvent::from_env().ok_or_else(|| Error::Hook("DHCPCD_EVENT not set".into()))?;
        let interface = std::env::var("IFACE").map_err(|_| Error::Hook("IFACE not set".into()))?;

        let ip_address = std::env::var("IP_ADDRESS").ok().and_then(|s| s.parse().ok());
        let prefix_len = std::env::var("PREFIX_LEN").ok().and_then(|s| s.parse().ok());
        let broadcast = std::env::var("BROADCAST_ADDRESS").ok().and_then(|s| s.parse().ok());
        let gateway = std::env::var("ROUTER").ok().and_then(|s| s.parse().ok());
        let dhcp_server = std::env::var("DHCP_SERVER").ok().and_then(|s| s.parse().ok());
        let lease_time = std::env::var("LEASE_TIME").ok().and_then(|s| s.parse().ok());
        let renewal_time = std::env::var("RENEWAL_TIME").ok().and_then(|s| s.parse().ok());
        let rebind_time = std::env::var("REBIND_TIME").ok().and_then(|s| s.parse().ok());
        let mtu = std::env::var("MTU").ok().and_then(|s| s.parse().ok());
        let reason = std::env::var("REASON").ok();

        let dns_servers = std::env::var("DNS_SERVERS")
            .ok()
            .map(|s| s.split_whitespace().filter_map(|s| s.parse().ok()).collect())
            .unwrap_or_default();

        let domain_search = std::env::var("DOMAIN_SEARCH")
            .ok()
            .map(|s| s.split_whitespace().map(|s| s.to_string()).collect())
            .unwrap_or_default();

        Ok(Self {
            event,
            interface,
            ip_address,
            prefix_len,
            broadcast,
            gateway,
            dhcp_server,
            lease_time,
            renewal_time,
            rebind_time,
            dns_servers,
            domain_search,
            mtu,
            reason,
        })
    }
}

/// dhcpcd hook manager
pub struct HookManager {
    hooks_dir: PathBuf,
    firewall: Option<Arc<Firewall>>,
    nat_manager: Option<Arc<NatManager>>,
    custom_hooks: HashMap<String, Box<dyn Fn(&HookContext) -> Result<()> + Send + Sync>>,
}

impl HookManager {
    /// Create a new hook manager
    pub fn new(hooks_dir: impl AsRef<Path>) -> Self {
        Self {
            hooks_dir: hooks_dir.as_ref().to_path_buf(),
            firewall: None,
            nat_manager: None,
            custom_hooks: HashMap::new(),
        }
    }

    /// Set firewall reference for automatic zone management
    pub fn with_firewall(mut self, firewall: Arc<Firewall>) -> Self {
        self.firewall = Some(firewall);
        self
    }

    /// Set NAT manager reference
    pub fn with_nat_manager(mut self, nat: Arc<NatManager>) -> Self {
        self.nat_manager = Some(nat);
        self
    }

    /// Register a custom hook
    pub fn register_hook<F>(&mut self, name: impl Into<String>, hook: F)
    where
        F: Fn(&HookContext) -> Result<()> + Send + Sync + 'static,
    {
        self.custom_hooks.insert(name.into(), Box::new(hook));
    }

    /// Install the hook script into dhcpcd hooks directory
    pub fn install(&self) -> Result<()> {
        std::fs::create_dir_all(&self.hooks_dir)?;

        let hook_script = self.generate_hook_script();
        let hook_path = self.hooks_dir.join("10-rustos-nftables");

        std::fs::write(&hook_path, hook_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755))?;
        }

        Ok(())
    }

    /// Generate the hook script
    fn generate_hook_script(&self) -> String {
        r#"#!/bin/sh
# rustos-nftables dhcpcd hook
# This script is managed by rustos-nftables, do not edit manually

HOOK_BIN="/usr/libexec/rustos-nftables-hook"

if [ -x "$HOOK_BIN" ]; then
    exec "$HOOK_BIN" "$@"
else
    # Fallback: try to find in PATH
    if command -v rustos-nftables-hook >/dev/null 2>&1; then
        exec rustos-nftables-hook "$@"
    else
        logger -t dhcpcd "rustos-nftables-hook not found, skipping firewall updates"
        exit 0
    fi
fi
"#.to_string()
    }

    /// Run the hook for an event (called from the hook binary)
    pub fn run_hook(&self, context: &HookContext) -> Result<()> {
        // Run custom hooks first
        for (name, hook) in &self.custom_hooks {
            if let Err(e) = hook(context) {
                log::warn!("Custom hook '{}' failed: {}", name, e);
            }
        }

        // Handle built-in events
        match context.event {
            HookEvent::Up => self.handle_interface_up(context),
            HookEvent::Down => self.handle_interface_down(context),
            HookEvent::AddAddress => self.handle_address_added(context),
            HookEvent::DelAddress => self.handle_address_removed(context),
            HookEvent::Lease | HookEvent::Renew => self.handle_lease(context),
            HookEvent::Expire => self.handle_lease_expired(context),
            HookEvent::CarrierLost => self.handle_carrier_lost(context),
            HookEvent::CarrierAcquired => self.handle_carrier_acquired(context),
            _ => Ok(()),
        }
    }

    fn handle_interface_up(&self, context: &HookContext) -> Result<()> {
        log::info!("Interface {} up", context.interface);

        // If we have a firewall, ensure interface is in the right zone
        if let Some(firewall) = &self.firewall {
            // Try to detect zone based on interface name patterns
            let zone = self.detect_zone(&context.interface);
            if let Err(e) = firewall.add_interface_to_zone(&zone, &context.interface) {
                log::warn!("Failed to add interface {} to zone {}: {}", context.interface, zone, e);
            } else {
                log::info!("Added interface {} to zone {}", context.interface, zone);
                firewall.apply()?;
            }
        }

        // Add DHCP client rules if this is a DHCP interface
        if context.event == HookEvent::Up && context.reason.as_deref() == Some("DHCP") {
            self.allow_dhcp_client(&context.interface)?;
        }

        Ok(())
    }

    fn handle_interface_down(&self, context: &HookContext) -> Result<()> {
        log::info!("Interface {} down", context.interface);

        if let Some(firewall) = &self.firewall {
            if let Err(e) = firewall.remove_interface_from_zone(&firewall.config.default_zone.clone(), &context.interface) {
                log::warn!("Failed to remove interface {} from zone: {}", context.interface, e);
            } else {
                firewall.apply()?;
            }
        }

        Ok(())
    }

    fn handle_address_added(&self, context: &HookContext) -> Result<()> {
        if let (Some(addr), Some(prefix)) = (context.ip_address, context.prefix_len) {
            log::info!("Address added: {}/{} on {}", addr, prefix, context.interface);

            // Update NAT masquerade rules if needed
            if let Some(nat) = &self.nat_manager {
                // Could update masquerade rules for new source address
            }
        }
        Ok(())
    }

    fn handle_address_removed(&self, context: &HookContext) -> Result<()> {
        if let Some(addr) = context.ip_address {
            log::info!("Address removed: {} on {}", addr, context.interface);
        }
        Ok(())
    }

    fn handle_lease(&self, context: &HookContext) -> Result<()> {
        log::info!("DHCP lease obtained/renewed on {}", context.interface);

        // Allow DHCP traffic
        self.allow_dhcp_client(&context.interface)?;

        // If we got a gateway, ensure it's reachable
        if let Some(gateway) = context.gateway {
            log::debug!("DHCP gateway: {}", gateway);
        }

        Ok(())
    }

    fn handle_lease_expired(&self, context: &HookContext) -> Result<()> {
        log::info!("DHCP lease expired on {}", context.interface);
        Ok(())
    }

    fn handle_carrier_lost(&self, context: &HookContext) -> Result<()> {
        log::info!("Carrier lost on {}", context.interface);
        Ok(())
    }

    fn handle_carrier_acquired(&self, context: &HookContext) -> Result<()> {
        log::info!("Carrier acquired on {}", context.interface);
        Ok(())
    }

    fn detect_zone(&self, interface: &str) -> String {
        // Simple zone detection based on interface name
        if interface.starts_with("lo") {
            "trusted".to_string()
        } else if interface.starts_with("docker") || interface.starts_with("veth") || interface.starts_with("br-") {
            "internal".to_string()
        } else if interface.starts_with("wg") || interface.starts_with("tun") || interface.starts_with("tap") {
            "dmz".to_string()
        } else if interface.starts_with("eth") || interface.starts_with("en") || interface.starts_with("wl") {
            "public".to_string()
        } else {
            "public".to_string()
        }
    }

    fn allow_dhcp_client(&self, interface: &str) -> Result<()> {
        // This would add temporary rules to allow DHCP client traffic
        // Implementation depends on the firewall backend
        log::debug!("Ensuring DHCP client allowed on {}", interface);
        Ok(())
    }
}

/// Standalone hook binary entry point
pub fn run_hook_binary() -> Result<()> {
    let context = HookContext::from_env()?;
    let manager = HookManager::new("/etc/dhcpcd-hooks");
    manager.run_hook(&context)
}

/// Generate a systemd service file for the hook helper
pub fn generate_systemd_service() -> String {
    r#"[Unit]
Description=RustOS nftables dhcpcd hook helper
After=network.target

[Service]
Type=oneshot
ExecStart=/usr/libexec/rustos-nftables-hook
Environment=PATH=/usr/bin:/bin
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
"#.to_string()
}

/// Generate the hook helper binary source (to be compiled separately)
pub fn generate_hook_helper_source() -> String {
    r#"//! rustos-nftables-hook - dhcpcd hook helper binary
//!
//! This binary is called by dhcpcd hook scripts to update nftables rules
//! dynamically based on network events.

use std::env;
use rustos_nftables::{HookContext, HookManager};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));

    let context = HookContext::from_env()?;
    let manager = HookManager::new("/etc/dhcpcd-hooks");

    if let Err(e) = manager.run_hook(&context) {
        eprintln!("Hook failed: {}", e);
        std::process::exit(1);
    }

    Ok(())
}
"#.to_string()
}

/// Hook configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookConfig {
    pub hooks_dir: PathBuf,
    pub enable_dhcp_client: bool,
    pub enable_dhcp_server: bool,
    pub enable_router_advertisement: bool,
    pub zone_detection: bool,
    pub custom_scripts_dir: Option<PathBuf>,
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            hooks_dir: PathBuf::from("/etc/dhcpcd-hooks"),
            enable_dhcp_client: true,
            enable_dhcp_server: false,
            enable_router_advertisement: true,
            zone_detection: true,
            custom_scripts_dir: Some(PathBuf::from("/etc/rustos/nftables/hooks")),
        }
    }
}

/// Hook service for runit integration
pub struct HookService {
    config: HookConfig,
    manager: HookManager,
}

impl HookService {
    pub fn new(config: HookConfig) -> Result<Self> {
        let manager = HookManager::new(&config.hooks_dir);
        Ok(Self { config, manager })
    }

    pub fn install(&self) -> Result<()> {
        self.manager.install()?;

        // Create custom scripts directory
        if let Some(dir) = &self.config.custom_scripts_dir {
            std::fs::create_dir_all(dir)?;
        }

        Ok(())
    }

    pub fn uninstall(&self) -> Result<()> {
        let hook_path = self.config.hooks_dir.join("10-rustos-nftables");
        if hook_path.exists() {
            std::fs::remove_file(hook_path)?;
        }
        Ok(())
    }

    pub fn test_hook(&self, event: HookEvent, interface: &str) -> Result<()> {
        let context = HookContext {
            event,
            interface: interface.to_string(),
            ip_address: None,
            prefix_len: None,
            broadcast: None,
            gateway: None,
            dhcp_server: None,
            lease_time: None,
            renewal_time: None,
            rebind_time: None,
            dns_servers: vec![],
            domain_search: vec![],
            mtu: None,
            reason: None,
        };
        self.manager.run_hook(&context)
    }
}