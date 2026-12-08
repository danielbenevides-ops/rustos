//! RustOS Network Manager - Simple network configuration daemon
//!
//! Provides a lightweight alternative to NetworkManager with:
//! - DHCP client integration (dhcpcd)
//! - WiFi support (wpa_supplicant integration)
//! - VPN support (WireGuard, OpenVPN)
//! - D-Bus API for external control
//! - runit service integration

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod error;
pub mod config;
pub mod device;
pub mod connection;
pub mod dhcp;
pub mod wifi;
pub mod vpn;
pub mod dbus_api;
pub mod service;
pub mod ip;

pub use error::{Error, Result};
pub use config::{ManagerConfig, DeviceConfig, ConnectionConfig, WifiConfig, VpnConfig};
pub use device::{Device, DeviceType, DeviceState, DeviceManager};
pub use connection::{Connection, ConnectionType, ConnectionManager};
pub use dhcp::{DhcpClient, DhcpConfig, DhcpEvent};
pub use wifi::{WifiManager, WifiNetwork, WifiSecurity};
pub use vpn::{VpnManager, VpnConnection, VpnType};
pub use service::{NetworkManagerService, ServiceConfig};

/// Re-export commonly used types
pub mod prelude {
    pub use crate::error::{Error, Result};
    pub use crate::config::{ManagerConfig, DeviceConfig, ConnectionConfig, WifiConfig, VpnConfig};
    pub use crate::device::{Device, DeviceType, DeviceState, DeviceManager};
    pub use crate::connection::{Connection, ConnectionType, ConnectionManager};
    pub use crate::dhcp::{DhcpClient, DhcpConfig, DhcpEvent};
    pub use crate::wifi::{WifiManager, WifiNetwork, WifiSecurity};
    pub use crate::vpn::{VpnManager, VpnConnection, VpnType};
    pub use crate::service::{NetworkManagerService, ServiceConfig};
}