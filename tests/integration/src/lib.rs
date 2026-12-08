pub mod boot;
pub mod desktop;
pub mod network;
pub mod types;
pub mod xbps;

pub use rustos_qemu_controller::{QemuConfig, QemuInstance};
pub use crate::boot::BootTester;
pub use crate::xbps::XbpsTester;
pub use crate::desktop::DesktopTester;
pub use crate::network::NetworkTester;
pub use crate::types::{TestContext, TestResult};