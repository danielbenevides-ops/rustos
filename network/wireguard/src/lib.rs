//! RustOS WireGuard - Pure Rust WireGuard implementation
//!
//! Provides a complete WireGuard implementation in pure Rust including:
//! - Noise_IK handshake protocol
//! - ChaCha20-Poly1305 encryption
//! - Key management and rotation
//! - Peer configuration and management
//! - Integration with nftables for firewall rules

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod error;
pub mod noise;
pub mod crypto;
pub mod peer;
pub mod device;
pub mod config;
pub mod key;
pub mod handshake;
pub mod transport;
pub mod service;

pub use error::{Error, Result};
pub use noise::{NoiseState, HandshakeState};
pub use crypto::{ChaChaPoly, KeyDerivation};
pub use peer::{Peer, PeerConfig, PeerState};
pub use device::{WireGuardDevice, DeviceConfig, DeviceState};
pub use config::{WireGuardConfig, InterfaceConfig, PeerConfig as ConfigPeerConfig};
pub use key::{PrivateKey, PublicKey, PresharedKey, KeyPair};
pub use handshake::{HandshakeManager, HandshakeMessage, HandshakeResult};
pub use transport::{TransportManager, TransportPacket};
pub use service::{WireGuardService, ServiceConfig};

/// Re-export commonly used types
pub mod prelude {
    pub use crate::error::{Error, Result};
    pub use crate::noise::{NoiseState, HandshakeState};
    pub use crate::crypto::{ChaChaPoly, KeyDerivation};
    pub use crate::peer::{Peer, PeerConfig, PeerState};
    pub use crate::device::{WireGuardDevice, DeviceConfig, DeviceState};
    pub use crate::config::{WireGuardConfig, InterfaceConfig, PeerConfig as ConfigPeerConfig};
    pub use crate::key::{PrivateKey, PublicKey, PresharedKey, KeyPair};
    pub use crate::handshake::{HandshakeManager, HandshakeMessage, HandshakeResult};
    pub use crate::transport::{TransportManager, TransportPacket};
    pub use crate::service::{WireGuardService, ServiceConfig};
}