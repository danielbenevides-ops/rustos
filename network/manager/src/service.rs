//! Service management for network manager - runit integration

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use crate::{Error, Result};
use crate::config::{ManagerConfig, GlobalConfig};
use crate::device::DeviceManager;
use crate::connection::ConnectionManager;
use crate::dhcp::DhcpManager;
use crate::wifi::{WifiManager, WifiManagerFactory, WifiConfig};
use crate::vpn::{CombinedVpnManager, VpnConfig};
use crate::dbus_api::NetworkManagerDBus;

/// Service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub config_dir: PathBuf,
    pub run_dir: PathBuf,
    pub state_dir: PathBuf,
    pub log_level: String,
    pub auto_start: bool,
    pub enable_dbus: bool,
    pub enable_dhcp: bool,
    pub enable_wifi: bool,
    pub enable_vpn: bool,
    pub dhcpcd_hooks_dir: PathBuf,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::from("/etc/rustos/network"),
            run_dir: PathBuf::from("/run/rustos/network"),
            state_dir: PathBuf::from("/var/lib/rustos/network"),
            log_level: "info".to_string(),
            auto_start: true,
            enable_dbus: true,
            enable_dhcp: true,
            enable_wifi: true,
            enable_vpn: true,
            dhcpcd_hooks_dir: PathBuf::from("/etc/dhcpcd-hooks"),
        }
    }
}

/// Network manager service
pub struct NetworkManagerService {
    config: ServiceConfig,
    manager_config: Arc<RwLock<ManagerConfig>>,
    device_manager: Arc<DeviceManager>,
    connection_manager: Arc<ConnectionManager>,
    dhcp_manager: Option<DhcpManager>,
    wifi_manager: Option<Box<dyn WifiManager>>,
    vpn_manager: Option<CombinedVpnManager>,
    dbus_service: Option<NetworkManagerDBus>,
    running: bool,
}

impl NetworkManagerService {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        // Create directories
        std::fs::create_dir_all(&config.run_dir)?;
        std::fs::create_dir_all(&config.state_dir)?;
        std::fs::create_dir_all(&config.config_dir)?;

        // Load or create manager config
        let manager_config = Self::load_manager_config(&config.config_dir)?;

        let device_manager = Arc::new(DeviceManager::new()?);
        let connection_manager = Arc::new(ConnectionManager::new());

        Ok(Self {
            config,
            manager_config: Arc::new(RwLock::new(manager_config)),
            device_manager,
            connection_manager,
            dhcp_manager: None,
            wifi_manager: None,
            vpn_manager: None,
            dbus_service: None,
            running: false,
        })
    }

    fn load_manager_config(config_dir: &Path) -> Result<ManagerConfig> {
        let config_path = config_dir.join("manager.toml");
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            Ok(toml::from_str(&content)?)
        } else {
            Ok(ManagerConfig::default())
        }
    }

    pub async fn initialize(&mut self) -> Result<()> {
        // Initialize device manager
        self.device_manager.scan_devices().await?;

        // Initialize connection manager
        self.connection_manager.load_from_dir(&self.config.config_dir.join("connections"))?;

        // Initialize DHCP manager
        if self.config.enable_dhcp {
            let dhcp_config = self.manager_config.read().unwrap().dhcp.clone();
            self.dhcp_manager = Some(DhcpManager::new(&dhcp_config)?);
        }

        // Initialize WiFi manager
        if self.config.enable_wifi {
            let wifi_config = self.manager_config.read().unwrap().wifi.clone();
            self.wifi_manager = Some(WifiManagerFactory::create(&wifi_config));
            self.wifi_manager.as_mut().unwrap().start().await?;
        }

        // Initialize VPN manager
        if self.config.enable_vpn {
            let vpn_config = self.manager_config.read().unwrap().vpn.clone();
            self.vpn_manager = Some(CombinedVpnManager::new(vpn_config));
            self.vpn_manager.as_mut().unwrap().wireguard().start().await?;
            self.vpn_manager.as_mut().unwrap().openvpn().start().await?;
        }

        // Initialize D-Bus service
        if self.config.enable_dbus {
            self.dbus_service = Some(NetworkManagerDBus::new(
                self.manager_config.clone(),
                self.device_manager.clone(),
                self.connection_manager.clone(),
            ));
        }

        // Install dhcpcd hooks
        self.install_dhcpcd_hooks()?;

        Ok(())
    }

    pub async fn start(&mut self) -> Result<()> {
        if self.running {
            return Ok(());
        }

        // Start D-Bus service
        if let Some(dbus) = &mut self.dbus_service {
            tokio::spawn({
                let mut dbus = dbus.clone();
                async move {
                    if let Err(e) = dbus.run().await {
                        log::error!("D-Bus service error: {}", e);
                    }
                }
            });
        }

        // Start DHCP event processing
        if let Some(dhcp) = &mut self.dhcp_manager {
            tokio::spawn({
                let mut dhcp = dhcp.clone();
                async move {
                    if let Err(e) = dhcp.process_events().await {
                        log::error!("DHCP event processing error: {}", e);
                    }
                }
            });
        }

        // Auto-activate connections
        self.auto_activate_connections().await?;

        self.running = true;
        log::info!("NetworkManager service started");
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        if !self.running {
            return Ok(());
        }

        // Deactivate all connections
        let connections = self.connection_manager.get_active_connections();
        for conn in connections {
            let _ = self.connection_manager.deactivate(&conn.config.name).await;
        }

        // Stop WiFi
        if let Some(wifi) = &mut self.wifi_manager {
            wifi.stop().await?;
        }

        // Stop VPN
        if let Some(vpn) = &mut self.vpn_manager {
            vpn.wireguard().stop().await?;
            vpn.openvpn().stop().await?;
        }

        // Stop D-Bus
        if let Some(dbus) = &mut self.dbus_service {
            dbus.stop().await?;
        }

        self.running = false;
        log::info!("NetworkManager service stopped");
        Ok(())
    }

    pub async fn restart(&mut self) -> Result<()> {
        self.stop().await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.start().await
    }

    pub async fn reload(&mut self) -> Result<()> {
        // Reload configuration
        let new_config = Self::load_manager_config(&self.config.config_dir)?;
        *self.manager_config.write().unwrap() = new_config;

        // Reload connections
        self.connection_manager.load_from_dir(&self.config.config_dir.join("connections"))?;

        // Re-scan devices
        self.device_manager.scan_devices().await?;

        Ok(())
    }

    pub fn status(&self) -> ServiceStatus {
        ServiceStatus {
            running: self.running,
            devices: self.device_manager.get_all_devices().len(),
            connections: self.connection_manager.get_all_connections().len(),
            active_connections: self.connection_manager.get_active_connections().len(),
            dhcp_enabled: self.config.enable_dhcp,
            wifi_enabled: self.config.enable_wifi,
            vpn_enabled: self.config.enable_vpn,
            dbus_enabled: self.config.enable_dbus,
        }
    }

    async fn auto_activate_connections(&self) -> Result<()> {
        let connections = self.connection_manager.get_all_connections();
        for conn in connections {
            if conn.config.autoconnect && conn.state == crate::connection::ConnectionState::Disconnected {
                // Find suitable device
                let devices = self.device_manager.get_devices_by_type(
                    match conn.config.connection_type {
                        crate::config::ConnectionType::Ethernet => crate::device::DeviceType::Ethernet,
                        crate::config::ConnectionType::Wifi => crate::device::DeviceType::Wifi,
                        crate::config::ConnectionType::Bridge => crate::device::DeviceType::Bridge,
                        crate::config::ConnectionType::Vlan => crate::device::DeviceType::Vlan,
                        crate::config::ConnectionType::Bond => crate::device::DeviceType::Bond,
                        crate::config::ConnectionType::Wireguard => crate::device::DeviceType::WireGuard,
                        crate::config::ConnectionType::Openvpn => crate::device::DeviceType::Tun,
                        _ => crate::device::DeviceType::Ethernet,
                    }
                );

                if let Some(device) = devices.first() {
                    let _ = self.connection_manager.activate(&conn.config.name, Some(device.name.clone())).await;
                }
            }
        }
        Ok(())
    }

    fn install_dhcpcd_hooks(&self) -> Result<()> {
        std::fs::create_dir_all(&self.config.dhcpcd_hooks_dir)?;

        let hook_script = r#"#!/bin/sh
# rustos-network-manager dhcpcd hook

INTERFACE="$IFACE"
EVENT="$DHCPCD_EVENT"

case "$EVENT" in
    up|new|renew|rebind)
        # Notify network manager of new address
        if [ -n "$IP_ADDRESS" ]; then
            busctl call org.rustOS.NetworkManager /org/rustOS/NetworkManager org.rustOS.NetworkManager DeviceAdded "s" "$INTERFACE"
        fi
        ;;
    down|expire)
        busctl call org.rustOS.NetworkManager /org/rustOS/NetworkManager org.rustOS.NetworkManager DeviceRemoved "s" "$INTERFACE"
        ;;
esac
"#;

        let hook_path = self.config.dhcpcd_hooks_dir.join("10-rustos-network-manager");
        std::fs::write(&hook_path, hook_script)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755))?;
        }

        Ok(())
    }

    /// Generate runit service
    pub fn generate_runit_service(&self, sv_dir: &Path) -> Result<()> {
        let service_dir = sv_dir.join("rustos-network-manager");
        std::fs::create_dir_all(&service_dir)?;

        // run script
        let run_script = r#"#!/bin/sh
exec 2>&1
exec /usr/bin/rustos-network-manager-service run
"#;
        std::fs::write(service_dir.join("run"), run_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        // finish script
        let finish_script = r#"#!/bin/sh
exec 2>&1
/usr/bin/rustos-network-manager-service stop
"#;
        std::fs::write(service_dir.join("finish"), finish_script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(service_dir.join("finish"), std::fs::Permissions::from_mode(0o755))?;
        }

        // log/run
        let log_dir = service_dir.join("log");
        std::fs::create_dir_all(&log_dir)?;
        let log_run = r#"#!/bin/sh
exec svlogd -tt /var/log/rustos-network-manager
"#;
        std::fs::write(log_dir.join("run"), log_run)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(log_dir.join("run"), std::fs::Permissions::from_mode(0o755))?;
        }

        // conf
        let conf = r#"# rustos-network-manager runit service
ENABLE=1
LOG_LEVEL=info
CONFIG_DIR=/etc/rustos/network
"#;
        std::fs::write(service_dir.join("conf"), conf)?;

        Ok(())
    }

    /// Generate systemd service
    pub fn generate_systemd_service(&self) -> String {
        format!(r#"[Unit]
Description=RustOS Network Manager
Documentation=man:rustos-network-manager(8)
After=network.target dbus.service
Wants=dbus.service

[Service]
Type=notify
ExecStartPre=/usr/bin/rustos-network-manager-service init
ExecStart=/usr/bin/rustos-network-manager-service run
ExecReload=/usr/bin/rustos-network-manager-service reload
ExecStop=/usr/bin/rustos-network-manager-service stop
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

# Security
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/run/rustos/network /var/lib/rustos/network /etc/rustos/network
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_NET_BIND_SERVICE CAP_DAC_OVERRIDE CAP_SYS_ADMIN
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW CAP_NET_BIND_SERVICE

[Install]
WantedBy=multi-user.target
"#)
    }

    /// Generate OpenRC service
    pub fn generate_openrc_service(&self) -> String {
        r#"#!/sbin/openrc-run
name="rustos-network-manager"
description="RustOS Network Manager"
command="/usr/bin/rustos-network-manager-service"
command_args="run"
command_background=true
pidfile="/run/rustos-network-manager.pid"
required_files="/etc/rustos/network/manager.toml"
depend() {
    need net dbus
    use logger
    after firewall
}

start_pre() {
    checkpath -d -m 0755 -o root:root /run/rustos/network /var/lib/rustos/network
    /usr/bin/rustos-network-manager-service init
}

stop() {
    /usr/bin/rustos-network-manager-service stop
}
"#.to_string()
    }
}

/// Service status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub running: bool,
    pub devices: usize,
    pub connections: usize,
    pub active_connections: usize,
    pub dhcp_enabled: bool,
    pub wifi_enabled: bool,
    pub vpn_enabled: bool,
    pub dbus_enabled: bool,
}

/// Service CLI
pub struct ServiceCli {
    service: NetworkManagerService,
}

impl ServiceCli {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        Ok(Self {
            service: NetworkManagerService::new(config)?,
        })
    }

    pub async fn run(&mut self, args: &[String]) -> Result<()> {
        if args.is_empty() {
            self.print_usage();
            return Ok(());
        }

        match args[0].as_str() {
            "init" => {
                self.service.initialize().await?;
                println!("Service initialized");
            }
            "run" => {
                self.service.initialize().await?;
                self.service.start().await?;
                // Wait for signals
                tokio::signal::ctrl_c().await?;
                self.service.stop().await?;
            }
            "start" => {
                self.service.initialize().await?;
                self.service.start().await?;
                println!("Service started");
            }
            "stop" => {
                self.service.stop().await?;
                println!("Service stopped");
            }
            "restart" => {
                self.service.restart().await?;
                println!("Service restarted");
            }
            "reload" => {
                self.service.reload().await?;
                println!("Service reloaded");
            }
            "status" => {
                let status = self.service.status();
                println!("{}", serde_json::to_string_pretty(&status)?);
            }
            "generate-runit" => {
                let dir = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/etc/sv"));
                self.service.generate_runit_service(&dir)?;
                println!("Runit service generated in {}", dir.display());
            }
            "generate-systemd" => {
                println!("{}", self.service.generate_systemd_service());
            }
            "generate-openrc" => {
                println!("{}", self.service.generate_openrc_service());
            }
            "install-hooks" => {
                self.service.install_dhcpcd_hooks()?;
                println!("Hooks installed");
            }
            _ => {
                eprintln!("Unknown command: {}", args[0]);
                self.print_usage();
            }
        }
        Ok(())
    }

    fn print_usage(&self) {
        println!(r#"rustos-network-manager-service - Network manager service

USAGE:
    rustos-network-manager-service <COMMAND>

COMMANDS:
    init              Initialize the service
    run               Run the service (foreground)
    start             Start the service (background)
    stop              Stop the service
    restart           Restart the service
    reload            Reload configuration
    status            Show service status
    generate-runit [DIR]  Generate runit service directory
    generate-systemd      Generate systemd service unit
    generate-openrc       Generate OpenRC service script
    install-hooks         Install dhcpcd hooks
"#);
    }
}