//! RustOS nftables - Pure Rust nftables library for firewall management
//!
//! Provides a safe, ergonomic Rust API for managing nftables rulesets,
//! including firewall rules, NAT, port forwarding, and integration with
//! dhcpcd hooks for dynamic rule updates.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod error;
pub mod netlink;
pub mod schema;
pub mod ruleset;
pub mod firewall;
pub mod nat;
pub mod hooks;
pub mod service;

pub use error::{Error, Result};
pub use ruleset::{RuleSet, Table, Chain, Rule, Expression, Statement, Set, Map};
pub use firewall::{Firewall, FirewallConfig, Zone, DefaultPolicy};
pub use nat::{NatManager, NatRule, PortForward};
pub use hooks::{DhcpcdHook, HookManager, HookEvent};
pub use service::{NftablesService, ServiceConfig};

/// Re-export commonly used types
pub mod prelude {
    pub use crate::error::{Error, Result};
    pub use crate::ruleset::{RuleSet, Table, Chain, Rule, Expression, Statement, Set, Map};
    pub use crate::firewall::{Firewall, FirewallConfig, Zone, DefaultPolicy};
    pub use crate::nat::{NatManager, NatRule, PortForward};
    pub use crate::hooks::{DhcpcdHook, HookManager, HookEvent};
    pub use crate::service::{NftablesService, ServiceConfig};
}