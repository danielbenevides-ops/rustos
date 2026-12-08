//! Link configuration application

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use crate::{Error, Result};
use crate::config::{LinkConfig, LinkMatch, LinkSection, MacAddressPolicy, Duplex, WakeOnLan, NamePolicy, VlanFlags};

/// Link manager for applying .link configurations
pub struct LinkManager {
    applied_links: HashMap<String, LinkConfig>,
}

impl LinkManager {
    pub fn new() -> Self {
        Self {
            applied_links: HashMap::new(),
        }
    }

    /// Apply link configuration to an interface
    pub fn apply_link(&mut self, interface: &str, config: &LinkConfig) -> Result<()> {
        // Check if interface matches
        if !self.matches_interface(interface, &config.match_) {
            return Ok(());
        }

        // Apply link section settings
        self.apply_link_section(interface, &config.link)?;

        // Store applied config
        self.applied_links.insert(interface.to_string(), config.clone());

        Ok(())
    }

    /// Remove link configuration
    pub fn remove_link(&mut self, interface: &str) -> Result<()> {
        self.applied_links.remove(interface);
        Ok(())
    }

    fn matches_interface(&self, interface: &str, match_: &LinkMatch) -> bool {
        // Check all match criteria
        if let Some(mac) = &match_.mac_address {
            if !self.interface_matches_mac(interface, mac) {
                return false;
            }
        }
        if let Some(driver) = &match_.driver {
            if !self.interface_matches_driver(interface, driver) {
                return false;
            }
        }
        if let Some(type_) = &match_.type_ {
            if !self.interface_matches_type(interface, type_) {
                return false;
            }
        }
        if let Some(name) = &match_.name {
            if !self.match_pattern(interface, name) {
                return false;
            }
        }
        true
    }

    fn interface_matches_mac(&self, interface: &str, pattern: &str) -> bool {
        // Read interface MAC and compare
        if let Ok(mac) = self.read_interface_mac(interface) {
            self.match_pattern(&mac, pattern)
        } else {
            false
        }
    }

    fn interface_matches_driver(&self, interface: &str, pattern: &str) -> bool {
        if let Ok(driver) = self.read_interface_driver(interface) {
            self.match_pattern(&driver, pattern)
        } else {
            false
        }
    }

    fn interface_matches_type(&self, interface: &str, pattern: &str) -> bool {
        if let Ok(type_) = self.read_interface_type(interface) {
            self.match_pattern(&type_, pattern)
        } else {
            false
        }
    }

    fn match_pattern(&self, value: &str, pattern: &str) -> bool {
        // Simple glob matching
        if pattern.contains('*') || pattern.contains('?') {
            // Convert glob to regex
            let regex_pattern = pattern
                .replace('.', "\\.")
                .replace('*', ".*")
                .replace('?', ".");
            regex::Regex::new(&format!("^{}$", regex_pattern))
                .map(|re| re.is_match(value))
                .unwrap_or(false)
        } else {
            value == pattern
        }
    }

    fn read_interface_mac(&self, interface: &str) -> Result<String> {
        let path = format!("/sys/class/net/{}/address", interface);
        let content = std::fs::read_to_string(path)?;
        Ok(content.trim().to_lowercase())
    }

    fn read_interface_driver(&self, interface: &str) -> Result<String> {
        let path = format!("/sys/class/net/{}/device/driver", interface);
        if let Ok(target) = std::fs::read_link(path) {
            if let Some(name) = target.file_name() {
                return Ok(name.to_string_lossy().to_string());
            }
        }
        Err(Error::Config("No driver found".into()))
    }

    fn read_interface_type(&self, interface: &str) -> Result<String> {
        let path = format!("/sys/class/net/{}/type", interface);
        let content = std::fs::read_to_string(path)?;
        Ok(content.trim().to_string())
    }

    fn apply_link_section(&self, interface: &str, link: &LinkSection) -> Result<()> {
        // Set MAC address
        if let Some(mac) = &link.mac_address {
            self.set_mac_address(interface, mac)?;
        }

        // Set MAC address policy
        if let Some(policy) = link.mac_address_policy {
            self.set_mac_address_policy(interface, policy)?;
        }

        // Set MTU
        if let Some(mtu) = link.mtu {
            self.set_mtu(interface, mtu)?;
        }

        // Set speed/duplex
        if let Some(bps) = link.bits_per_second {
            self.set_speed(interface, bps)?;
        }
        if let Some(duplex) = link.duplex {
            self.set_duplex(interface, duplex)?;
        }
        if let Some(auto) = link.auto_negotiation {
            self.set_autoneg(interface, auto)?;
        }

        // Set Wake-on-LAN
        if let Some(wol) = link.wake_on_lan {
            self.set_wake_on_lan(interface, wol)?;
        }

        // Set alias
        if let Some(alias) = &link.alias {
            self.set_alias(interface, alias)?;
        }

        // Set name policy
        if !link.name_policy.is_empty() {
            self.set_name_policy(interface, &link.name_policy)?;
        }

        // Set alternative names policy
        if !link.alternative_names_policy.is_empty() {
            self.set_alt_name_policy(interface, &link.alternative_names_policy)?;
        }

        // Rename interface
        if let Some(name) = &link.name {
            self.rename_interface(interface, name)?;
        }

        // VLAN settings
        if let Some(vlan_id) = link.vlan_id {
            self.set_vlan_id(interface, vlan_id)?;
        }
        if let Some(protocol) = &link.vlan_protocol {
            self.set_vlan_protocol(interface, protocol)?;
        }
        if link.vlan_flags.0 != 0 {
            self.set_vlan_flags(interface, link.vlan_flags)?;
        }

        // SR-IOV
        if let Some(vfs) = link.sr_iov_vfs {
            self.set_sriov_vfs(interface, vfs)?;
        }
        if !link.sr_iov_vf_mac_addresses.is_empty() {
            self.set_sriov_vf_macs(interface, &link.sr_iov_vf_mac_addresses)?;
        }
        if !link.sr_iov_vf_vlans.is_empty() {
            self.set_sriov_vf_vlans(interface, &link.sr_iov_vf_vlans)?;
        }

        Ok(())
    }

    fn set_mac_address(&self, interface: &str, mac: &str) -> Result<()> {
        // Use ip link set
        let output = std::process::Command::new("ip")
            .arg("link").arg("set").arg("dev").arg(interface)
            .arg("address").arg(mac)
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to set MAC: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn set_mac_address_policy(&self, _interface: &str, _policy: MacAddressPolicy) -> Result<()> {
        // This would require kernel support or udev rules
        Ok(())
    }

    fn set_mtu(&self, interface: &str, mtu: u32) -> Result<()> {
        let output = std::process::Command::new("ip")
            .arg("link").arg("set").arg("dev").arg(interface)
            .arg("mtu").arg(mtu.to_string())
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to set MTU: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn set_speed(&self, _interface: &str, _bps: u64) -> Result<()> {
        // Requires ethtool
        Ok(())
    }

    fn set_duplex(&self, _interface: &str, _duplex: Duplex) -> Result<()> {
        // Requires ethtool
        Ok(())
    }

    fn set_autoneg(&self, _interface: &str, _auto: bool) -> Result<()> {
        // Requires ethtool
        Ok(())
    }

    fn set_wake_on_lan(&self, _interface: &str, _wol: WakeOnLan) -> Result<()> {
        // Requires ethtool
        Ok(())
    }

    fn set_alias(&self, interface: &str, alias: &str) -> Result<()> {
        let output = std::process::Command::new("ip")
            .arg("link").arg("set").arg("dev").arg(interface)
            .arg("alias").arg(alias)
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to set alias: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn set_name_policy(&self, _interface: &str, _policies: &[NamePolicy]) -> Result<()> {
        // Name policy is applied at interface creation time
        Ok(())
    }

    fn set_alt_name_policy(&self, _interface: &str, _policies: &[NamePolicy]) -> Result<()> {
        Ok(())
    }

    fn rename_interface(&self, old_name: &str, new_name: &str) -> Result<()> {
        let output = std::process::Command::new("ip")
            .arg("link").arg("set").arg("dev").arg(old_name)
            .arg("name").arg(new_name)
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to rename interface: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn set_vlan_id(&self, _interface: &str, _vlan_id: u16) -> Result<()> {
        // VLAN ID is set at creation time
        Ok(())
    }

    fn set_vlan_protocol(&self, _interface: &str, _protocol: &str) -> Result<()> {
        Ok(())
    }

    fn set_vlan_flags(&self, _interface: &str, _flags: VlanFlags) -> Result<()> {
        Ok(())
    }

    fn set_sriov_vfs(&self, _interface: &str, _vfs: u32) -> Result<()> {
        Ok(())
    }

    fn set_sriov_vf_macs(&self, _interface: &str, _macs: &[String]) -> Result<()> {
        Ok(())
    }

    fn set_sriov_vf_vlans(&self, _interface: &str, _vlans: &[u16]) -> Result<()> {
        Ok(())
    }
}

impl Default for LinkManager {
    fn default() -> Self {
        Self::new()
    }
}