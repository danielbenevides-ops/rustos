pub mod kernel_hardening;
pub mod userspace_hardening;
pub mod memory_protection;
pub mod network_security;
pub mod container_security;
pub mod supply_chain;

use crate::common::types::Check;

pub fn register_all_checks(checks: &mut Vec<Check>) {
    kernel_hardening::register_checks(checks);
    userspace_hardening::register_checks(checks);
    memory_protection::register_checks(checks);
    network_security::register_checks(checks);
    container_security::register_checks(checks);
    supply_chain::register_checks(checks);
}