//! RustOS systemd-networkd - systemd-networkd compatible network configuration daemon
//!
//! Parses .network, .netdev, and .link files and applies network configuration.
//! Compatible with systemd-networkd configuration format.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod error;
pub mod config;
pub mod parser;
pub mod manager;
pub mod link;
pub mod netdev;
pub mod network;
pub mod service;

pub use error::{Error, Result};
pub use config::{NetworkdConfig, LinkConfig, NetdevConfig, NetworkConfig};
pub use parser::ConfigParser;
pub use manager::NetworkdManager;
pub use service::{NetworkdService, ServiceConfig};

/// Re-export commonly used types
pub mod prelude {
    pub use crate::error::{Error, Result};
    pub use crate::config::{NetworkdConfig, LinkConfig, NetdevConfig, NetworkConfig};
    pub use crate::parser::ConfigParser;
    pub use crate::manager::NetworkdManager;
    pub use crate::service::{NetworkdService, ServiceConfig};
}