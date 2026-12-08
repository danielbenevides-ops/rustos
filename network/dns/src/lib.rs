//! RustOS DNS - Pure Rust DNS resolver
//!
//! Provides a systemd-resolved compatible DNS resolver with:
//! - DNS over HTTPS (DoH)
//! - DNS over TLS (DoT)
//! - mDNS/Bonjour support
//! - LLMNR support
//! - DNSSEC validation
//! - Caching
//! - D-Bus API

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod error;
pub mod config;
pub mod resolver;
pub mod cache;
pub mod doh;
pub mod dot;
pub mod mdns;
pub mod llmnr;
pub mod dbus_api;
pub mod service;

pub use error::{Error, Result};
pub use config::{DnsConfig, ResolverConfig, CacheConfig, DoHConfig, DoTConfig, MdnsConfig, LlmnrConfig};
pub use resolver::{DnsResolver, ResolveOptions, ResolveResult};
pub use cache::{DnsCache, CacheEntry, CacheStats};
pub use doh::DoHClient;
pub use dot::DoTClient;
pub use mdns::MdnsResponder;
pub use llmnr::LlmnrResponder;
pub use service::{DnsService, ServiceConfig};

/// Re-export commonly used types
pub mod prelude {
    pub use crate::error::{Error, Result};
    pub use crate::config::{DnsConfig, ResolverConfig, CacheConfig, DoHConfig, DoTConfig, MdnsConfig, LlmnrConfig};
    pub use crate::resolver::{DnsResolver, ResolveOptions, ResolveResult};
    pub use crate::cache::{DnsCache, CacheEntry, CacheStats};
    pub use crate::doh::DoHClient;
    pub use crate::dot::DoTClient;
    pub use crate::mdns::MdnsResponder;
    pub use crate::llmnr::LlmnrResponder;
    pub use crate::service::{DnsService, ServiceConfig};
}