//! D-Bus API for network manager

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use zbus::{dbus_interface, Connection, ConnectionBuilder};
use zvariant::{OwnedValue, Type, Value};
use crate::{Error, Result};
use crate::config::{ManagerConfig, ConnectionConfig, ConnectionType, DeviceConfig, WifiNetworkConfig};
use crate::device::{Device, DeviceState, DeviceType, DeviceManager};
use crate::connection::{Connection, ConnectionManager, ConnectionState};

/// NetworkManager D-Bus service
pub struct NetworkManagerDBus {
    config: Arc<RwLock<ManagerConfig>>,
    device_manager: Arc<DeviceManager>,
    connection_manager: Arc<ConnectionManager>,
    connection: Option<Connection>,
}

impl NetworkManagerDBus {
    pub fn new(
        config: Arc<RwLock<ManagerConfig>>,
        device_manager: Arc<DeviceManager>,
        connection_manager: Arc<ConnectionManager>,
    ) -> Self {
        Self {
            config,
            device_manager,
            connection_manager,
            connection: None,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        // Connect to system bus
        let connection = ConnectionBuilder::system()?
            .name("org.rustOS.NetworkManager")?
            .serve_at("/org/rustOS/NetworkManager", self.clone())?
            .build()
            .await?;

        self.connection = Some(connection);

        // Request name
        self.connection.as_ref().unwrap().request_name("org.rustOS.NetworkManager").await?;

        log::info!("NetworkManager D-Bus service started");

        // Keep running
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }

    pub async fn stop(&mut self) -> Result<()> {
        if let Some(conn) = self.connection.take() {
            conn.close().await?;
        }
        Ok(())
    }
}

// D-Bus interface implementation
#[dbus_interface(name = "org.rustOS.NetworkManager")]
impl NetworkManagerDBus {
    // Properties
    #[dbus_property]
    async fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    #[dbus_property]
    async fn state(&self) -> u32 {
        // NM_STATE_CONNECTED_GLOBAL = 70
        70
    }

    #[dbus_property]
    async fn devices(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
        let devices = self.device_manager.get_all_devices();
        devices.iter().map(|d| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Devices/{}", d.name)).unwrap()).collect()
    }

    #[dbus_property]
    async fn all_devices(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
        self.devices().await
    }

    #[dbus_property]
    async fn connections(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
        let connections = self.connection_manager.get_all_connections();
        connections.iter().map(|c| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Settings/{}", c.config.uuid)).unwrap()).collect()
    }

    #[dbus_property]
    async fn active_connections(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
        let connections = self.connection_manager.get_active_connections();
        connections.iter().map(|c| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", c.config.uuid)).unwrap()).collect()
    }

    #[dbus_property]
    async fn primary_connection(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        let connections = self.connection_manager.get_active_connections();
        connections.first().map(|c| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", c.config.uuid)).unwrap())
    }

    #[dbus_property]
    async fn primary_connection_type(&self) -> String {
        let connections = self.connection_manager.get_active_connections();
        connections.first().map(|c| format!("{:?}", c.config.connection_type)).unwrap_or_default()
    }

    #[dbus_property]
    async fn metered(&self) -> u32 {
        // NM_METERED_UNKNOWN = 0
        0
    }

    #[dbus_property]
    async fn connectivity(&self) -> u32 {
        // NM_CONNECTIVITY_FULL = 4
        4
    }

    #[dbus_property]
    async fn connectivity_check_enabled(&self) -> bool {
        true
    }

    #[dbus_property]
    async fn connectivity_uri(&self) -> String {
        "http://connectivity-check.rustOS.org/".to_string()
    }

    #[dbus_property]
    async fn enable_dns(&self) -> bool {
        true
    }

    // Methods
    async fn get_device_by_ip_ifindex(&self, ifindex: u32) -> Result<zbus::zvariant::OwnedObjectPath, zbus::fdo::Error> {
        let devices = self.device_manager.get_all_devices();
        for device in devices {
            if device.ifindex == ifindex {
                return Ok(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Devices/{}", device.name)).unwrap());
            }
        }
        Err(zbus::fdo::Error::Failed("Device not found".into()))
    }

    async fn get_device_by_iface(&self, iface: &str) -> Result<zbus::zvariant::OwnedObjectPath, zbus::fdo::Error> {
        let device = self.device_manager.get_device(iface).map_err(|_| zbus::fdo::Error::Failed("Device not found".into()))?;
        Ok(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Devices/{}", device.name)).unwrap())
    }

    async fn add_connection(&self, connection: HashMap<String, HashMap<String, OwnedValue>>, filename: &str) -> Result<(zbus::zvariant::OwnedObjectPath, zbus::zvariant::OwnedObjectPath), zbus::fdo::Error> {
        // Parse connection dict
        let config = self.parse_connection_dict(&connection).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;

        self.connection_manager.add_connection(config.clone()).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;

        let settings_path = zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Settings/{}", config.uuid)).unwrap();
        let connection_path = zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", config.uuid)).unwrap();

        Ok((settings_path, connection_path))
    }

    async fn add_connection_options(&self, connection: HashMap<String, HashMap<String, OwnedValue>>, options: HashMap<String, OwnedValue>) -> Result<(zbus::zvariant::OwnedObjectPath, zbus::zvariant::OwnedObjectPath), zbus::fdo::Error> {
        self.add_connection(connection, "").await
    }

    async fn get_connection_by_uuid(&self, uuid: &str) -> Result<zbus::zvariant::OwnedObjectPath, zbus::fdo::Error> {
        let uuid_parsed = uuid.parse::<uuid::Uuid>().map_err(|_| zbus::fdo::Error::Failed("Invalid UUID".into()))?;
        let conn = self.connection_manager.get_connection_by_uuid(&uuid_parsed).map_err(|_| zbus::fdo::Error::Failed("Connection not found".into()))?;
        Ok(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Settings/{}", conn.config.uuid)).unwrap())
    }

    async fn reload(&self) -> Result<(), zbus::fdo::Error> {
        // Reload configuration
        Ok(())
    }

    async fn check_connectivity(&self) -> Result<u32, zbus::fdo::Error> {
        Ok(4) // NM_CONNECTIVITY_FULL
    }

    async fn set_logging(&self, level: &str, domains: &str) -> Result<(), zbus::fdo::Error> {
        // Set logging level
        Ok(())
    }

    async fn get_logging(&self) -> Result<(String, String), zbus::fdo::Error> {
        Ok(("INFO".to_string(), "ALL".to_string()))
    }

    async fn enable(&self, enable: bool) -> Result<(), zbus::fdo::Error> {
        // Enable/disable networking
        Ok(())
    }

    async fn sleep(&self, sleep: bool) -> Result<(), zbus::fdo::Error> {
        // Handle sleep/wake
        Ok(())
    }

    async fn activate_connection(&self, connection: zbus::zvariant::ObjectPath<'_>, device: zbus::zvariant::ObjectPath<'_>, specific_object: zbus::zvariant::ObjectPath<'_>) -> Result<zbus::zvariant::OwnedObjectPath, zbus::fdo::Error> {
        // Activate a connection on a device
        let conn_uuid = connection.as_str().split('/').last().unwrap_or("");
        let device_name = device.as_str().split('/').last().unwrap_or("");

        let _ = self.connection_manager.activate(conn_uuid, Some(device_name.to_string())).await.map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;

        Ok(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", conn_uuid)).unwrap())
    }

    async fn deactivate_connection(&self, active_connection: zbus::zvariant::ObjectPath<'_>) -> Result<(), zbus::fdo::Error> {
        let conn_uuid = active_connection.as_str().split('/').last().unwrap_or("");
        self.connection_manager.deactivate(conn_uuid).await.map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        Ok(())
    }

    fn parse_connection_dict(&self, dict: &HashMap<String, HashMap<String, OwnedValue>>) -> Result<ConnectionConfig> {
        // Simplified parsing - in reality would fully parse the D-Bus dict
        let mut config = ConnectionConfig::default();

        if let Some(conn_dict) = dict.get("connection") {
            if let Some(id) = conn_dict.get("id") {
                config.name = id.try_into().unwrap_or_default();
            }
            if let Some(uuid) = conn_dict.get("uuid") {
                config.uuid = uuid.try_into().unwrap_or_default();
            }
            if let Some(ctype) = conn_dict.get("type") {
                let type_str: String = ctype.try_into().unwrap_or_default();
                config.connection_type = type_str.parse().unwrap_or(ConnectionType::Ethernet);
            }
        }

        Ok(config)
    }
}

/// Device D-Bus interface
pub struct DeviceDBus {
    device: Device,
}

#[dbus_interface(name = "org.rustOS.NetworkManager.Device")]
impl DeviceDBus {
    #[dbus_property]
    fn interface(&self) -> String {
        self.device.name.clone()
    }

    #[dbus_property]
    fn ifindex(&self) -> u32 {
        self.device.ifindex
    }

    #[dbus_property]
    fn type_(&self) -> u32 {
        // Map device type to NM device type
        match self.device.device_type {
            DeviceType::Ethernet => 1,      // NM_DEVICE_TYPE_ETHERNET
            DeviceType::Wifi => 2,          // NM_DEVICE_TYPE_WIFI
            DeviceType::Bridge => 7,        // NM_DEVICE_TYPE_BRIDGE
            DeviceType::Vlan => 8,          // NM_DEVICE_TYPE_VLAN
            DeviceType::Bond => 9,          // NM_DEVICE_TYPE_BOND
            DeviceType::Vxlan => 14,        // NM_DEVICE_TYPE_VXLAN
            DeviceType::Macvlan => 15,      // NM_DEVICE_TYPE_MACVLAN
            DeviceType::Veth => 16,         // NM_DEVICE_TYPE_VETH
            DeviceType::WireGuard => 18,    // NM_DEVICE_TYPE_WIREGUARD
            DeviceType::Tun => 19,          // NM_DEVICE_TYPE_TUN
            DeviceType::Tap => 20,          // NM_DEVICE_TYPE_TAP
            DeviceType::Ipip => 21,         // NM_DEVICE_TYPE_IPIP
            DeviceType::Sit => 22,          // NM_DEVICE_TYPE_SIT
            DeviceType::Gre => 23,          // NM_DEVICE_TYPE_GRE
            DeviceType::Vrf => 24,          // NM_DEVICE_TYPE_VRF
            DeviceType::Loopback => 255,    // Generic
            _ => 0,
        }
    }

    #[dbus_property]
    fn state(&self) -> u32 {
        match self.device.state {
            DeviceState::Unmanaged => 10,       // NM_DEVICE_STATE_UNMANAGED
            DeviceState::Unavailable => 20,     // NM_DEVICE_STATE_UNAVAILABLE
            DeviceState::Disconnected => 30,    // NM_DEVICE_STATE_DISCONNECTED
            DeviceState::Prepare => 40,         // NM_DEVICE_STATE_PREPARE
            DeviceState::Config => 50,          // NM_DEVICE_STATE_CONFIG
            DeviceState::NeedAuth => 60,        // NM_DEVICE_STATE_NEED_AUTH
            DeviceState::IpConfig => 70,        // NM_DEVICE_STATE_IP_CONFIG
            DeviceState::IpCheck => 80,         // NM_DEVICE_STATE_IP_CHECK
            DeviceState::Secondaries => 90,     // NM_DEVICE_STATE_SECONDARIES
            DeviceState::Activated => 100,      // NM_DEVICE_STATE_ACTIVATED
            DeviceState::Deactivating => 110,   // NM_DEVICE_STATE_DEACTIVATING
            DeviceState::Failed => 120,         // NM_DEVICE_STATE_FAILED
        }
    }

    #[dbus_property]
    fn driver(&self) -> String {
        self.device.driver.clone().unwrap_or_default()
    }

    #[dbus_property]
    fn driver_version(&self) -> String {
        self.device.driver_version.clone().unwrap_or_default()
    }

    #[dbus_property]
    fn firmware_version(&self) -> String {
        self.device.firmware_version.clone().unwrap_or_default()
    }

    #[dbus_property]
    fn hw_address(&self) -> String {
        self.device.mac_address.map(|mac| format!("{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}", mac[0], mac[1], mac[2], mac[3], mac[4], mac[5])).unwrap_or_default()
    }

    #[dbus_property]
    fn permanent_hw_address(&self) -> String {
        self.device.perm_hwaddr.map(|mac| format!("{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}", mac[0], mac[1], mac[2], mac[3], mac[4], mac[5])).unwrap_or_default()
    }

    #[dbus_property]
    fn mtu(&self) -> u32 {
        self.device.mtu as u32
    }

    #[dbus_property]
    fn carrier(&self) -> bool {
        self.device.carrier
    }

    #[dbus_property]
    fn physical_port_id(&self) -> u32 {
        0
    }

    #[dbus_property]
    fn managed(&self) -> bool {
        true
    }

    #[dbus_property]
    fn autoconnect(&self) -> bool {
        true
    }

    #[dbus_property]
    fn firmware_missing(&self) -> bool {
        false
    }

    #[dbus_property]
    fn nm_plugin_missing(&self) -> bool {
        false
    }

    #[dbus_property]
    fn device_type(&self) -> String {
        format!("{:?}", self.device.device_type)
    }

    #[dbus_property]
    fn active_connection(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        self.device.active_connection.as_ref().map(|c| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", c)).unwrap())
    }

    #[dbus_property]
    fn ip4_config(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        Some(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/IP4Config/{}", self.device.name)).unwrap())
    }

    #[dbus_property]
    fn ip6_config(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        Some(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/IP6Config/{}", self.device.name)).unwrap())
    }

    #[dbus_property]
    fn dhcp4_config(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        Some(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/DHCP4Config/{}", self.device.name)).unwrap())
    }

    #[dbus_property]
    fn dhcp6_config(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        Some(zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/DHCP6Config/{}", self.device.name)).unwrap())
    }

    #[dbus_property]
    fn available_connections(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
        Vec::new()
    }

    #[dbus_property]
    fn real(&self) -> bool {
        !self.device.virtual_
    }

    async fn disconnect(&self) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn delete(&self) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }
}

/// Connection D-Bus interface
pub struct ConnectionDBus {
    connection: Connection,
}

#[dbus_interface(name = "org.rustOS.NetworkManager.Connection")]
impl ConnectionDBus {
    #[dbus_property]
    fn path(&self) -> zbus::zvariant::OwnedObjectPath {
        zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", self.connection.config.uuid)).unwrap()
    }

    #[dbus_property]
    fn uuid(&self) -> String {
        self.connection.config.uuid.clone()
    }

    #[dbus_property]
    fn id(&self) -> String {
        self.connection.config.name.clone()
    }

    #[dbus_property]
    fn type_(&self) -> String {
        format!("{:?}", self.connection.config.connection_type)
    }

    #[dbus_property]
    fn devices(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
        self.connection.devices.iter().map(|d| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Devices/{}", d)).unwrap()).collect()
    }

    #[dbus_property]
    fn state(&self) -> u32 {
        match self.connection.state {
            ConnectionState::Unknown => 0,
            ConnectionState::Activating => 1,
            ConnectionState::Activated => 2,
            ConnectionState::Deactivating => 3,
            ConnectionState::Disconnected => 4,
            ConnectionState::Failed => 5,
        }
    }

    #[dbus_property]
    fn state_flags(&self) -> u32 {
        0
    }

    #[dbus_property]
    fn default(&self) -> bool {
        true
    }

    #[dbus_property]
    fn default4(&self) -> bool {
        true
    }

    #[dbus_property]
    fn default6(&self) -> bool {
        true
    }

    #[dbus_property]
    fn vpn(&self) -> bool {
        self.connection.config.connection_type == crate::config::ConnectionType::Vpn ||
        self.connection.config.connection_type == crate::config::ConnectionType::Wireguard ||
        self.connection.config.connection_type == crate::config::ConnectionType::Openvpn
    }

    #[dbus_property]
    fn master(&self) -> Option<zbus::zvariant::OwnedObjectPath> {
        self.connection.master.as_ref().map(|m| zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/ActiveConnection/{}", m)).unwrap())
    }

    #[dbus_property]
    fn specific_object(&self) -> zbus::zvariant::OwnedObjectPath {
        zbus::zvariant::OwnedObjectPath::try_from(format!("/org/rustOS/NetworkManager/Settings/{}", self.connection.config.uuid)).unwrap()
    }
}

/// Settings D-Bus interface
pub struct SettingsDBus {
    config: ConnectionConfig,
}

#[dbus_interface(name = "org.rustOS.NetworkManager.Settings.Connection")]
impl SettingsDBus {
    #[dbus_property]
    fn connection(&self) -> HashMap<String, HashMap<String, OwnedValue>> {
        self.to_dbus_dict()
    }

    #[dbus_property]
    fn secrets(&self) -> HashMap<String, HashMap<String, OwnedValue>> {
        HashMap::new()
    }

    async fn update(&self, connection: HashMap<String, HashMap<String, OwnedValue>>) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn delete(&self) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn get_secrets(&self, setting: &str) -> Result<HashMap<String, OwnedValue>, zbus::fdo::Error> {
        Ok(HashMap::new())
    }

    fn to_dbus_dict(&self) -> HashMap<String, HashMap<String, OwnedValue>> {
        let mut dict = HashMap::new();

        // connection section
        let mut conn_section = HashMap::new();
        conn_section.insert("id".to_string(), OwnedValue::try_from(self.config.name.clone()).unwrap());
        conn_section.insert("uuid".to_string(), OwnedValue::try_from(self.config.uuid.clone()).unwrap());
        conn_section.insert("type".to_string(), OwnedValue::try_from(format!("{:?}", self.config.connection_type)).unwrap());
        if let Some(iface) = &self.config.interface_name {
            conn_section.insert("interface-name".to_string(), OwnedValue::try_from(iface.clone()).unwrap());
        }
        conn_section.insert("autoconnect".to_string(), OwnedValue::try_from(self.config.autoconnect).unwrap());
        conn_section.insert("autoconnect-priority".to_string(), OwnedValue::try_from(self.config.autoconnect_priority).unwrap());
        dict.insert("connection".to_string(), conn_section);

        // ipv4 section
        let mut ipv4_section = HashMap::new();
        ipv4_section.insert("method".to_string(), OwnedValue::try_from(format!("{:?}", self.config.ipv4.method)).unwrap());
        dict.insert("ipv4".to_string(), ipv4_section);

        // ipv6 section
        let mut ipv6_section = HashMap::new();
        ipv6_section.insert("method".to_string(), OwnedValue::try_from(format!("{:?}", self.config.ipv6.method)).unwrap());
        dict.insert("ipv6".to_string(), ipv6_section);

        dict
    }
}