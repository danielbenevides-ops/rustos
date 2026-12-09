//! Enhanced runit service manager
//!
//! This is the main workspace crate that re-exports all sub-crates.

pub use runit_core as core;
pub use runit_deps as deps;
pub use runit_health as health;
pub use runit_cgroups as cgroups;
pub use runit_log as log;
pub use runit_template as template;
pub use runit_activator as activator;
pub use runit_timer as timer;
pub use runit_user as user;
pub use runit_migrate as migrate;
pub use runit_prometheus as prometheus;

/// Runit version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");