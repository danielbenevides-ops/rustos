//! BlueZ D-Bus integration

use zbus::{Connection, Proxy, Result as ZbusResult};
use zvariant::OwnedObjectPath;
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::device::{BluetoothDevice, DeviceClass, DeviceAddress};

/// BlueZ adapter proxy
#[derive(Debug)]
pub struct BlueZAdapter {
    proxy: Proxy<'static>,
    path: OwnedObjectPath,
}

impl BlueZAdapter {
    /// Create adapter proxy
    pub async fn new(connection: &Connection, adapter_path: &str) -> Result<Self> {
        let proxy = Proxy::new(
            connection,
            "org.bluez",
            adapter_path,
            "org.bluez.Adapter1",
        ).await?;

        Ok(Self {
            proxy,
            path: adapter_path.into(),
        })
    }

    /// Get adapter path
    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    /// Get adapter address
    pub async fn address(&self) -> Result<DeviceAddress> {
        let addr: String = self.proxy.get_property("Address").await?;
        Ok(addr.parse()?)
    }

    /// Get adapter name
    pub async fn name(&self) -> Result<String> {
        Ok(self.proxy.get_property("Name").await?)
    }

    /// Get adapter alias
    pub async fn alias(&self) -> Result<String> {
        Ok(self.proxy.get_property("Alias").await?)
    }

    /// Set adapter alias
    pub async fn set_alias(&self, alias: &str) -> Result<()> {
        self.proxy.set_property("Alias", alias).await?;
        Ok(())
    }

    /// Get powered state
    pub async fn powered(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Powered").await?)
    }

    /// Set powered state
    pub async fn set_powered(&self, powered: bool) -> Result<()> {
        self.proxy.set_property("Powered", powered).await?;
        Ok(())
    }

    /// Get discoverable state
    pub async fn discoverable(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Discoverable").await?)
    }

    /// Set discoverable state
    pub async fn set_discoverable(&self, discoverable: bool) -> Result<()> {
        self.proxy.set_property("Discoverable", discoverable).await?;
        Ok(())
    }

    /// Get discoverable timeout
    pub async fn discoverable_timeout(&self) -> Result<u32> {
        Ok(self.proxy.get_property("DiscoverableTimeout").await?)
    }

    /// Set discoverable timeout
    pub async fn set_discoverable_timeout(&self, timeout: u32) -> Result<()> {
        self.proxy.set_property("DiscoverableTimeout", timeout).await?;
        Ok(())
    }

    /// Get pairable state
    pub async fn pairable(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Pairable").await?)
    }

    /// Set pairable state
    pub async fn set_pairable(&self, pairable: bool) -> Result<()> {
        self.proxy.set_property("Pairable", pairable).await?;
        Ok(())
    }

    /// Get pairable timeout
    pub async fn pairable_timeout(&self) -> Result<u32> {
        Ok(self.proxy.get_property("PairableTimeout").await?)
    }

    /// Start discovery
    pub async fn start_discovery(&self) -> Result<()> {
        self.proxy.call_method("StartDiscovery", &()).await?;
        Ok(())
    }

    /// Stop discovery
    pub async fn stop_discovery(&self) -> Result<()> {
        self.proxy.call_method("StopDiscovery", &()).await?;
        Ok(())
    }

    /// Check if discovering
    pub async fn discovering(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Discovering").await?)
    }

    /// Get known devices
    pub async fn devices(&self) -> Result<Vec<BluetoothDevice>> {
        let objects: HashMap<OwnedObjectPath, HashMap<String, HashMap<String, zvariant::OwnedValue>>> =
            self.proxy.call_method("GetManagedObjects", &()).await?;

        let mut devices = Vec::new();
        for (path, interfaces) in objects {
            if let Some(device_props) = interfaces.get("org.bluez.Device1") {
                if let Ok(device) = Self::parse_device(&path, device_props) {
                    devices.push(device);
                }
            }
        }
        Ok(devices)
    }

    fn parse_device(
        path: &OwnedObjectPath,
        props: &HashMap<String, zvariant::OwnedValue>,
    ) -> Result<BluetoothDevice> {
        let address = props.get("Address")
            .and_then(|v| v.try_get::<String>().ok())
            .ok_or_else(|| Error::InvalidState("Missing Address".to_string()))?;

        let name = props.get("Name")
            .and_then(|v| v.try_get::<String>().ok())
            .unwrap_or_default();

        let alias = props.get("Alias")
            .and_then(|v| v.try_get::<String>().ok())
            .unwrap_or_default();

        let paired = props.get("Paired")
            .and_then(|v| v.try_get::<bool>().ok())
            .unwrap_or(false);

        let trusted = props.get("Trusted")
            .and_then(|v| v.try_get::<bool>().ok())
            .unwrap_or(false);

        let connected = props.get("Connected")
            .and_then(|v| v.try_get::<bool>().ok())
            .unwrap_or(false);

        let uuids = props.get("UUIDs")
            .and_then(|v| v.try_get::<Vec<String>>().ok())
            .unwrap_or_default();

        let class = props.get("Class")
            .and_then(|v| v.try_get::<u32>().ok())
            .map(DeviceClass::from_bits)
            .unwrap_or(DeviceClass::empty());

        let rssi = props.get("RSSI")
            .and_then(|v| v.try_get::<i16>().ok());

        let tx_power = props.get("TxPower")
            .and_then(|v| v.try_get::<i16>().ok());

        Ok(BluetoothDevice {
            path: path.to_string(),
            address: address.parse()?,
            name,
            alias,
            paired,
            trusted,
            connected,
            uuids,
            class,
            rssi,
            tx_power,
            services: HashMap::new(),
        })
    }

    /// Remove device
    pub async fn remove_device(&self, device_path: &str) -> Result<()> {
        self.proxy.call_method("RemoveDevice", &(device_path,)).await?;
        Ok(())
    }

    /// Get underlying proxy
    pub fn proxy(&self) -> &Proxy {
        &self.proxy
    }
}

/// BlueZ device proxy
#[derive(Debug)]
pub struct BlueZDevice {
    proxy: Proxy<'static>,
    path: OwnedObjectPath,
}

impl BlueZDevice {
    /// Create device proxy
    pub async fn new(connection: &Connection, device_path: &str) -> Result<Self> {
        let proxy = Proxy::new(
            connection,
            "org.bluez",
            device_path,
            "org.bluez.Device1",
        ).await?;

        Ok(Self {
            proxy,
            path: device_path.into(),
        })
    }

    /// Get device path
    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    /// Get device address
    pub async fn address(&self) -> Result<DeviceAddress> {
        let addr: String = self.proxy.get_property("Address").await?;
        Ok(addr.parse()?)
    }

    /// Get device name
    pub async fn name(&self) -> Result<String> {
        Ok(self.proxy.get_property("Name").await?)
    }

    /// Get device alias
    pub async fn alias(&self) -> Result<String> {
        Ok(self.proxy.get_property("Alias").await?)
    }

    /// Set device alias
    pub async fn set_alias(&self, alias: &str) -> Result<()> {
        self.proxy.set_property("Alias", alias).await?;
        Ok(())
    }

    /// Check if paired
    pub async fn paired(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Paired").await?)
    }

    /// Check if trusted
    pub async fn trusted(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Trusted").await?)
    }

    /// Set trusted
    pub async fn set_trusted(&self, trusted: bool) -> Result<()> {
        self.proxy.set_property("Trusted", trusted).await?;
        Ok(())
    }

    /// Check if connected
    pub async fn connected(&self) -> Result<bool> {
        Ok(self.proxy.get_property("Connected").await?)
    }

    /// Connect to device
    pub async fn connect(&self) -> Result<()> {
        self.proxy.call_method("Connect", &()).await?;
        Ok(())
    }

    /// Disconnect from device
    pub async fn disconnect(&self) -> Result<()> {
        self.proxy.call_method("Disconnect", &()).await?;
        Ok(())
    }

    /// Pair with device
    pub async fn pair(&self) -> Result<()> {
        self.proxy.call_method("Pair", &()).await?;
        Ok(())
    }

    /// Cancel pairing
    pub async fn cancel_pairing(&self) -> Result<()> {
        self.proxy.call_method("CancelPairing", &()).await?;
        Ok(())
    }

    /// Get UUIDs
    pub async fn uuids(&self) -> Result<Vec<String>> {
        Ok(self.proxy.get_property("UUIDs").await?)
    }

    /// Get RSSI
    pub async fn rssi(&self) -> Result<Option<i16>> {
        Ok(self.proxy.get_property("RSSI").await?)
    }

    /// Get TxPower
    pub async fn tx_power(&self) -> Result<Option<i16>> {
        Ok(self.proxy.get_property("TxPower").await?)
    }

    /// Get device class
    pub async fn class(&self) -> Result<DeviceClass> {
        let class: u32 = self.proxy.get_property("Class").await?;
        Ok(DeviceClass::from_bits(class))
    }

    /// Get underlying proxy
    pub fn proxy(&self) -> &Proxy {
        &self.proxy
    }
}

/// BlueZ manager for handling multiple adapters
pub struct BlueZManager {
    connection: Connection,
    adapters: HashMap<String, BlueZAdapter>,
}

impl BlueZManager {
    /// Create new BlueZ manager
    pub async fn new() -> Result<Self> {
        let connection = Connection::system().await?;
        Ok(Self {
            connection,
            adapters: HashMap::new(),
        })
    }

    /// Get system connection
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Discover adapters
    pub async fn discover_adapters(&mut self) -> Result<Vec<String>> {
        let proxy = Proxy::new(
            &self.connection,
            "org.bluez",
            "/",
            "org.freedesktop.DBus.ObjectManager",
        ).await?;

        let objects: HashMap<OwnedObjectPath, HashMap<String, HashMap<String, zvariant::OwnedValue>>> =
            proxy.call_method("GetManagedObjects", &()).await?;

        let mut adapter_paths = Vec::new();
        for (path, interfaces) in objects {
            if interfaces.contains_key("org.bluez.Adapter1") {
                let path_str = path.to_string();
                let adapter = BlueZAdapter::new(&self.connection, &path_str).await?;
                self.adapters.insert(path_str.clone(), adapter);
                adapter_paths.push(path_str);
            }
        }

        Ok(adapter_paths)
    }

    /// Get adapter by path
    pub fn adapter(&self, path: &str) -> Option<&BlueZAdapter> {
        self.adapters.get(path)
    }

    /// Get default adapter
    pub async fn default_adapter(&mut self) -> Result<Option<&BlueZAdapter>> {
        if self.adapters.is_empty() {
            self.discover_adapters().await?;
        }
        Ok(self.adapters.values().next())
    }

    /// Get all adapters
    pub fn adapters(&self) -> &HashMap<String, BlueZAdapter> {
        &self.adapters
    }

    /// Register agent
    pub async fn register_agent(&self, agent_path: &str, capability: &str) -> Result<()> {
        let proxy = Proxy::new(
            &self.connection,
            "org.bluez",
            "/org/bluez",
            "org.bluez.AgentManager1",
        ).await?;

        proxy.call_method("RegisterAgent", &(agent_path, capability)).await?;
        Ok(())
    }

    /// Unregister agent
    pub async fn unregister_agent(&self, agent_path: &str) -> Result<()> {
        let proxy = Proxy::new(
            &self.connection,
            "org.bluez",
            "/org/bluez",
            "org.bluez.AgentManager1",
        ).await?;

        proxy.call_method("UnregisterAgent", &(agent_path,)).await?;
        Ok(())
    }

    /// Request default agent
    pub async fn request_default_agent(&self, agent_path: &str) -> Result<()> {
        let proxy = Proxy::new(
            &self.connection,
            "org.bluez",
            "/org/bluez",
            "org.bluez.AgentManager1",
        ).await?;

        proxy.call_method("RequestDefaultAgent", &(agent_path,)).await?;
        Ok(())
    }
}

/// BlueZ profile manager
pub struct ProfileManager {
    connection: Connection,
}

impl ProfileManager {
    /// Create new profile manager
    pub async fn new(connection: Connection) -> Result<Self> {
        Ok(Self { connection })
    }

    /// Register profile
    pub async fn register_profile(
        &self,
        profile_path: &str,
        uuid: &str,
        options: HashMap<String, zvariant::OwnedValue>,
    ) -> Result<()> {
        let proxy = Proxy::new(
            &self.connection,
            "org.bluez",
            "/org/bluez",
            "org.bluez.ProfileManager1",
        ).await?;

        proxy.call_method("RegisterProfile", &(profile_path, uuid, options)).await?;
        Ok(())
    }

    /// Unregister profile
    pub async fn unregister_profile(&self, profile_path: &str) -> Result<()> {
        let proxy = Proxy::new(
            &self.connection,
            "org.bluez",
            "/org/bluez",
            "org.bluez.ProfileManager1",
        ).await?;

        proxy.call_method("UnregisterProfile", &(profile_path,)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_manager_creation() {
        let manager = BlueZManager::new().await;
        assert!(manager.is_ok());
    }
}