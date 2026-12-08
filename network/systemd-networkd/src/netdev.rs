//! Netdev configuration application - virtual device creation

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use crate::{Error, Result};
use crate::config::{NetdevConfig, NetdevSection, NetdevMatch, BridgeNetdev, BondNetdev, VlanNetdev, VxlanNetdev, GreNetdev, IpIpNetdev, SitNetdev, VrfNetdev, MacvlanNetdev, VethNetdev, MacsecNetdev, WireGuardNetdev, TunnelNetdev, TapNetdev, DummyNetdev, OtherNetdev, BondMode, BondPrimaryReselect, BondArpValidate, BondFailOverMac, BondXmitHashPolicy, BondLacpRate, BondAdSelect, VlanFlags, MacvlanMode, MacvlanFlags, MacsecValidation, TunnelMode, WireGuardPeerConfig};

/// Netdev manager for creating virtual devices
pub struct NetdevManager {
    created_devices: HashMap<String, NetdevConfig>,
}

impl NetdevManager {
    pub fn new() -> Self {
        Self {
            created_devices: HashMap::new(),
        }
    }

    /// Create a virtual device from netdev config
    pub fn create_device(&mut self, config: &NetdevConfig) -> Result<String> {
        // Check match conditions
        if !self.matches(&config.match_) {
            return Err(Error::Config("Match conditions not met".into()));
        }

        let name = match &config.netdev {
            NetdevSection::Bridge(b) => b.name.as_deref(),
            NetdevSection::Bond(b) => b.name.as_deref(),
            NetdevSection::Vlan(v) => v.name.as_deref(),
            NetdevSection::Vxlan(v) => v.name.as_deref(),
            NetdevSection::Gre(g) => g.name.as_deref(),
            NetdevSection::IpIp(i) => i.name.as_deref(),
            NetdevSection::Sit(s) => s.name.as_deref(),
            NetdevSection::Vrf(v) => v.name.as_deref(),
            NetdevSection::Macvlan(m) => m.name.as_deref(),
            NetdevSection::Veth(v) => v.name.as_deref(),
            NetdevSection::Macsec(m) => m.name.as_deref(),
            NetdevSection::WireGuard(w) => w.name.as_deref(),
            NetdevSection::Tunnel(t) => t.name.as_deref(),
            NetdevSection::Tap(t) => t.name.as_deref(),
            NetdevSection::Dummy(d) => d.name.as_deref(),
            NetdevSection::Other(o) => o.name.as_deref(),
        }.unwrap_or("");

        if name.is_empty() {
            return Err(Error::Config("Device name not specified".into()));
        }

        // Check if already exists
        if self.device_exists(name) {
            return Err(Error::Config(format!("Device {} already exists", name)));
        }

        // Create the device
        match &config.netdev {
            NetdevSection::Bridge(b) => self.create_bridge(name, b)?,
            NetdevSection::Bond(b) => self.create_bond(name, b)?,
            NetdevSection::Vlan(v) => self.create_vlan(name, v)?,
            NetdevSection::Vxlan(v) => self.create_vxlan(name, v)?,
            NetdevSection::Gre(g) => self.create_gre(name, g)?,
            NetdevSection::IpIp(i) => self.create_ipip(name, i)?,
            NetdevSection::Sit(s) => self.create_sit(name, s)?,
            NetdevSection::Vrf(v) => self.create_vrf(name, v)?,
            NetdevSection::Macvlan(m) => self.create_macvlan(name, m)?,
            NetdevSection::Veth(v) => self.create_veth(name, v)?,
            NetdevSection::Macsec(m) => self.create_macsec(name, m)?,
            NetdevSection::WireGuard(w) => self.create_wireguard(name, w)?,
            NetdevSection::Tunnel(t) => self.create_tunnel(name, t)?,
            NetdevSection::Tap(t) => self.create_tap(name, t)?,
            NetdevSection::Dummy(d) => self.create_dummy(name, d)?,
            NetdevSection::Other(o) => self.create_other(name, o)?,
        }

        self.created_devices.insert(name.to_string(), config.clone());
        Ok(name.to_string())
    }

    /// Remove a virtual device
    pub fn remove_device(&mut self, name: &str) -> Result<()> {
        if !self.created_devices.contains_key(name) {
            return Ok(());
        }

        self.delete_device(name)?;
        self.created_devices.remove(name);
        Ok(())
    }

    fn matches(&self, match_: &NetdevMatch) -> bool {
        if let Some(host) = &match_.host {
            if !self.match_host(host) {
                return false;
            }
        }
        if let Some(virt) = &match_.virtualization {
            if !self.match_virtualization(virt) {
                return false;
            }
        }
        if let Some(cmdline) = &match_.kernel_command_line {
            if !self.match_kernel_cmdline(cmdline) {
                return false;
            }
        }
        if let Some(arch) = &match_.architecture {
            if !self.match_architecture(arch) {
                return false;
            }
        }
        true
    }

    fn match_host(&self, _pattern: &str) -> bool { true }
    fn match_virtualization(&self, _pattern: &str) -> bool { true }
    fn match_kernel_cmdline(&self, _pattern: &str) -> bool { true }
    fn match_architecture(&self, _pattern: &str) -> bool { true }

    fn device_exists(&self, name: &str) -> bool {
        std::path::Path::new(&format!("/sys/class/net/{}", name)).exists()
    }

    fn delete_device(&self, name: &str) -> Result<()> {
        let output = std::process::Command::new("ip")
            .arg("link").arg("delete").arg("dev").arg(name)
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to delete device: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn create_bridge(&self, name: &str, config: &BridgeNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name).arg("type").arg("bridge");

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create bridge: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Configure bridge
        if let Some(mac) = &config.mac_address {
            self.set_mac(name, mac)?;
        }
        if let Some(stp) = config.stp {
            self.set_bridge_stp(name, stp)?;
        }
        if let Some(fd) = config.forward_delay {
            self.set_bridge_fd(name, fd)?;
        }
        if let Some(ht) = config.hello_time {
            self.set_bridge_hello(name, ht)?;
        }
        if let Some(ma) = config.max_age {
            self.set_bridge_maxage(name, ma)?;
        }
        if let Some(at) = config.ageing_time {
            self.set_bridge_ageing(name, at)?;
        }
        if let Some(pri) = config.priority {
            self.set_bridge_priority(name, pri)?;
        }
        if let Some(gfm) = config.group_fwd_mask {
            self.set_bridge_gfm(name, gfm)?;
        }
        if let Some(ms) = config.multicast_snooping {
            self.set_bridge_mcast_snooping(name, ms)?;
        }
        if let Some(vf) = config.vlan_filtering {
            self.set_bridge_vlan_filtering(name, vf)?;
        }
        if let Some(vpvid) = config.vlan_default_pvid {
            self.set_bridge_vlan_pvid(name, vpvid)?;
        }
        if let Some(vproto) = &config.vlan_protocol {
            self.set_bridge_vlan_protocol(name, vproto)?;
        }

        // Bring up
        self.set_up(name)?;

        Ok(())
    }

    fn create_bond(&self, name: &str, config: &BondNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name).arg("type").arg("bond");

        if let Some(mode) = config.mode {
            cmd.arg("mode").arg(bond_mode_to_str(mode));
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create bond: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Configure bond
        if let Some(primary) = &config.primary {
            self.set_bond_primary(name, primary)?;
        }
        if let Some(pr) = config.primary_reselect {
            self.set_bond_primary_reselect(name, pr)?;
        }
        if let Some(miimon) = config.miimon {
            self.set_bond_miimon(name, miimon)?;
        }
        if let Some(updelay) = config.updelay {
            self.set_bond_updelay(name, updelay)?;
        }
        if let Some(downdelay) = config.downdelay {
            self.set_bond_downdelay(name, downdelay)?;
        }
        if let Some(use_carrier) = config.use_carrier {
            self.set_bond_use_carrier(name, use_carrier)?;
        }
        if let Some(arp_interval) = config.arp_interval {
            self.set_bond_arp_interval(name, arp_interval)?;
        }
        if !config.arp_ip_targets.is_empty() {
            self.set_bond_arp_ip_targets(name, &config.arp_ip_targets)?;
        }
        if let Some(av) = config.arp_validate {
            self.set_bond_arp_validate(name, av)?;
        }
        if let Some(fom) = config.fail_over_mac {
            self.set_bond_fail_over_mac(name, fom)?;
        }
        if let Some(xhp) = config.xmit_hash_policy {
            self.set_bond_xmit_hash_policy(name, xhp)?;
        }
        if let Some(rigmp) = config.resend_igmp {
            self.set_bond_resend_igmp(name, rigmp)?;
        }
        if let Some(npn) = config.num_peer_notif {
            self.set_bond_num_peer_notif(name, npn)?;
        }
        if let Some(asa) = config.all_slaves_active {
            self.set_bond_all_slaves_active(name, asa)?;
        }
        if let Some(ml) = config.min_links {
            self.set_bond_min_links(name, ml)?;
        }
        if let Some(lpi) = config.lp_interval {
            self.set_bond_lp_interval(name, lpi)?;
        }
        if let Some(pps) = config.packets_per_slave {
            self.set_bond_packets_per_slave(name, pps)?;
        }
        if let Some(lr) = config.lacp_rate {
            self.set_bond_lacp_rate(name, lr)?;
        }
        if let Some(ads) = config.ad_select {
            self.set_bond_ad_select(name, ads)?;
        }
        if let Some(tlb) = config.tlb_dynamic_lb {
            self.set_bond_tlb_dynamic_lb(name, tlb)?;
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_vlan(&self, name: &str, config: &VlanNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("link").arg(&config.link)
            .arg("type").arg("vlan")
            .arg("id").arg(config.id.to_string());

        if let Some(protocol) = &config.protocol {
            cmd.arg("protocol").arg(protocol);
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create VLAN: {}", String::from_utf8_lossy(&output.stderr))));
        }

        if config.flags.0 != 0 {
            self.set_vlan_flags(name, config.flags)?;
        }
        if !config.ingress_priority_map.is_empty() {
            self.set_vlan_ingress_map(name, &config.ingress_priority_map)?;
        }
        if !config.egress_priority_map.is_empty() {
            self.set_vlan_egress_map(name, &config.egress_priority_map)?;
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_vxlan(&self, name: &str, config: &VxlanNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("vxlan")
            .arg("id").arg(config.id.to_string());

        if let Some(local) = &config.local {
            cmd.arg("local").arg(local.to_string());
        }
        if let Some(remote) = &config.remote {
            cmd.arg("remote").arg(remote.to_string());
        }
        if let Some(dev) = &config.dev {
            cmd.arg("dev").arg(dev);
        }
        if let Some(src_port) = config.src_port {
            cmd.arg("srcport").arg(src_port.to_string());
        }
        if let Some(dst_port) = config.dst_port {
            cmd.arg("dstport").arg(dst_port.to_string());
        }
        if let Some(ttl) = config.ttl {
            cmd.arg("ttl").arg(ttl.to_string());
        }
        if let Some(tos) = config.tos {
            cmd.arg("tos").arg(tos.to_string());
        }
        if let Some(learning) = config.learning {
            if !learning { cmd.arg("nolearning"); }
        }
        if let Some(proxy) = config.proxy {
            if proxy { cmd.arg("proxy"); }
        }
        if let Some(rsc) = config.rsc {
            if rsc { cmd.arg("rsc"); }
        }
        if let Some(l2miss) = config.l2miss {
            if l2miss { cmd.arg("l2miss"); }
        }
        if let Some(l3miss) = config.l3miss {
            if l3miss { cmd.arg("l3miss"); }
        }
        if let Some(ageing) = config.ageing {
            cmd.arg("ageing").arg(ageing.to_string());
        }
        if let Some(limit) = config.limit {
            cmd.arg("limit").arg(limit.to_string());
        }
        if let Some(gbp) = config.gbp {
            if gbp { cmd.arg("gbp"); }
        }
        if let Some(rctx) = config.remote_csum_tx {
            if rctx { cmd.arg("remcsumtx"); }
        }
        if let Some(rcrx) = config.remote_csum_rx {
            if rcrx { cmd.arg("remcsumrx"); }
        }
        if let Some(uzctx) = config.udp_zero_csum_tx {
            if uzctx { cmd.arg("udpcsumtx"); }
        }
        if let Some(uzcrx) = config.udp_zero_csum_rx {
            if uzcrx { cmd.arg("udpcsumrx"); }
        }
        if let Some(remctx) = config.remcsum_tx {
            if remctx { cmd.arg("remcsumtx"); }
        }
        if let Some(remcrx) = config.remcsum_rx {
            if remcrx { cmd.arg("remcsumrx"); }
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create VXLAN: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_gre(&self, name: &str, config: &GreNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("gretap");

        if let Some(local) = &config.local {
            cmd.arg("local").arg(local.to_string());
        }
        if let Some(remote) = &config.remote {
            cmd.arg("remote").arg(remote.to_string());
        }
        if let Some(dev) = &config.dev {
            cmd.arg("dev").arg(dev);
        }
        if let Some(ttl) = config.ttl {
            cmd.arg("ttl").arg(ttl.to_string());
        }
        if let Some(tos) = config.tos {
            cmd.arg("tos").arg(tos.to_string());
        }
        if let Some(key) = config.key {
            cmd.arg("key").arg(key.to_string());
        }
        if let Some(ikey) = config.ikey {
            cmd.arg("ikey").arg(ikey.to_string());
        }
        if let Some(okey) = config.okey {
            cmd.arg("okey").arg(okey.to_string());
        }
        if let Some(seq) = config.seq {
            if seq { cmd.arg("seq"); }
        }
        if let Some(csum) = config.csum {
            if csum { cmd.arg("csum"); }
        }
        if let Some(icsum) = config.icsum {
            if icsum { cmd.arg("icsum"); }
        }
        if let Some(ocsum) = config.ocsum {
            if ocsum { cmd.arg("ocsum"); }
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create GRE: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_ipip(&self, name: &str, config: &IpIpNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("ipip");

        if let Some(local) = &config.local {
            cmd.arg("local").arg(local.to_string());
        }
        if let Some(remote) = &config.remote {
            cmd.arg("remote").arg(remote.to_string());
        }
        if let Some(dev) = &config.dev {
            cmd.arg("dev").arg(dev);
        }
        if let Some(ttl) = config.ttl {
            cmd.arg("ttl").arg(ttl.to_string());
        }
        if let Some(tos) = config.tos {
            cmd.arg("tos").arg(tos.to_string());
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create IPIP: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_sit(&self, name: &str, config: &SitNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("sit");

        if let Some(local) = &config.local {
            cmd.arg("local").arg(local.to_string());
        }
        if let Some(remote) = &config.remote {
            cmd.arg("remote").arg(remote.to_string());
        }
        if let Some(dev) = &config.dev {
            cmd.arg("dev").arg(dev);
        }
        if let Some(ttl) = config.ttl {
            cmd.arg("ttl").arg(ttl.to_string());
        }
        if let Some(tos) = config.tos {
            cmd.arg("tos").arg(tos.to_string());
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create SIT: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_vrf(&self, name: &str, config: &VrfNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("vrf")
            .arg("table").arg(config.table.to_string());

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create VRF: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_macvlan(&self, name: &str, config: &MacvlanNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("link").arg(&config.link)
            .arg("type").arg("macvlan");

        if let Some(mode) = config.mode {
            cmd.arg("mode").arg(macvlan_mode_to_str(mode));
        }
        if let Some(mac) = &config.mac_address {
            cmd.arg("address").arg(mac);
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create MACVLAN: {}", String::from_utf8_lossy(&output.stderr))));
        }

        if config.flags.0 != 0 {
            // Set flags via sysfs
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_veth(&self, name: &str, config: &VethNetdev) -> Result<()> {
        let peer = config.peer_name.as_deref().unwrap_or("");

        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("veth")
            .arg("peer").arg("name").arg(peer);

        if let Some(peer_mac) = &config.peer_mac_address {
            cmd.arg("address").arg(peer_mac);
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create VETH: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        if !peer.is_empty() {
            self.set_up(peer)?;
        }
        Ok(())
    }

    fn create_macsec(&self, name: &str, config: &MacsecNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("link").arg(&config.link)
            .arg("type").arg("macsec");

        if let Some(cs) = &config.cipher_suite {
            cmd.arg("cipher").arg(cs);
        }
        if let Some(icv) = config.icv_length {
            cmd.arg("icvlen").arg(icv.to_string());
        }
        if let Some(w) = config.window {
            cmd.arg("window").arg(w.to_string());
        }
        if let Some(esa) = config.encoding_sa {
            cmd.arg("encodingsa").arg(esa.to_string());
        }
        if let Some(enc) = config.encrypt {
            if enc { cmd.arg("encrypt"); }
        }
        if let Some(ssci) = config.send_sci {
            if ssci { cmd.arg("send_sci"); }
        }
        if let Some(es) = config.end_station {
            if es { cmd.arg("end_station"); }
        }
        if let Some(scb) = config.scb {
            if scb { cmd.arg("scb"); }
        }
        if let Some(pf) = config.protect_frames {
            if pf { cmd.arg("protect"); }
        }
        if let Some(rp) = config.replay_protect {
            if rp { cmd.arg("replay_protect"); }
        }
        if let Some(val) = config.validation {
            cmd.arg("validation").arg(macsec_validation_to_str(val));
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create MACsec: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_wireguard(&self, name: &str, config: &WireGuardNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("wireguard");

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create WireGuard: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Configure WireGuard using wg command
        self.configure_wireguard(name, config)?;

        self.set_up(name)?;
        Ok(())
    }

    fn configure_wireguard(&self, name: &str, config: &WireGuardNetdev) -> Result<()> {
        // Generate wg-quick config
        let mut wg_config = String::new();
        wg_config.push_str("[Interface]\n");
        wg_config.push_str(&format!("PrivateKey = {}\n", config.private_key));
        if let Some(port) = config.listen_port {
            wg_config.push_str(&format!("ListenPort = {}\n", port));
        }
        if let Some(fwmark) = config.fwmark {
            wg_config.push_str(&format!("FwMark = {}\n", fwmark));
        }

        for peer in &config.peers {
            wg_config.push_str("\n[Peer]\n");
            wg_config.push_str(&format!("PublicKey = {}\n", peer.public_key));
            if let Some(psk) = &peer.preshared_key {
                wg_config.push_str(&format!("PresharedKey = {}\n", psk));
            }
            if let Some(endpoint) = &peer.endpoint {
                wg_config.push_str(&format!("Endpoint = {}\n", endpoint));
            }
            let allowed: Vec<String> = peer.allowed_ips.iter().map(|ip| ip.to_string()).collect();
            wg_config.push_str(&format!("AllowedIPs = {}\n", allowed.join(", ")));
            if let Some(ka) = peer.keepalive {
                wg_config.push_str(&format!("PersistentKeepalive = {}\n", ka));
            }
        }

        // Write to temp file and apply
        let config_path = format!("/tmp/wg-{}.conf", name);
        std::fs::write(&config_path, wg_config)?;

        let output = std::process::Command::new("wg")
            .arg("setconf").arg(name).arg(&config_path)
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to configure WireGuard: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    fn create_tunnel(&self, name: &str, config: &TunnelNetdev) -> Result<()> {
        let mode = config.mode.unwrap_or(TunnelMode::IpIp);
        let tunnel_type = match mode {
            TunnelMode::IpIp => "ipip",
            TunnelMode::Gre => "gre",
            TunnelMode::Sit => "sit",
            TunnelMode::Vti => "vti",
            TunnelMode::Ip6Gretap => "ip6gretap",
            TunnelMode::Ip6Tnl => "ip6tnl",
            TunnelMode::Vxlan => "vxlan",
            TunnelMode::Geneve => "geneve",
            TunnelMode::Erg => "erg",
            TunnelMode::Other => "ipip",
        };

        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg(tunnel_type);

        if let Some(local) = &config.local {
            cmd.arg("local").arg(local.to_string());
        }
        if let Some(remote) = &config.remote {
            cmd.arg("remote").arg(remote.to_string());
        }
        if let Some(dev) = &config.dev {
            cmd.arg("dev").arg(dev);
        }
        if let Some(ttl) = config.ttl {
            cmd.arg("ttl").arg(ttl.to_string());
        }
        if let Some(tos) = config.tos {
            cmd.arg("tos").arg(tos.to_string());
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create tunnel: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_tap(&self, name: &str, config: &TapNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("tap");

        if let Some(owner) = config.owner {
            cmd.arg("user").arg(owner.to_string());
        }
        if let Some(group) = config.group {
            cmd.arg("group").arg(group.to_string());
        }
        if let Some(mq) = config.multi_queue {
            if mq { cmd.arg("multi_queue"); }
        }
        if let Some(nopi) = config.no_pi {
            if nopi { cmd.arg("no_pi"); }
        }
        if let Some(vnet) = config.vnet_hdr {
            if vnet { cmd.arg("vnet_hdr"); }
        }
        if let Some(persist) = config.persist {
            if persist { cmd.arg("persist"); }
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create TAP: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_dummy(&self, name: &str, _config: &DummyNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg("dummy");

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create dummy: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn create_other(&self, name: &str, config: &OtherNetdev) -> Result<()> {
        let mut cmd = std::process::Command::new("ip");
        cmd.arg("link").arg("add").arg("name").arg(name)
            .arg("type").arg(&config.kind);

        // Extra parameters would be passed here
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to create device: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.set_up(name)?;
        Ok(())
    }

    fn set_up(&self, name: &str) -> Result<()> {
        let output = std::process::Command::new("ip")
            .arg("link").arg("set").arg("dev").arg(name).arg("up")
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to bring up interface: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    // Helper methods for setting various parameters
    fn set_mac(&self, name: &str, mac: &str) -> Result<()> {
        let output = std::process::Command::new("ip")
            .arg("link").arg("set").arg("dev").arg(name).arg("address").arg(mac)
            .output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to set MAC: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn set_bridge_stp(&self, name: &str, stp: bool) -> Result<()> {
        let val = if stp { "1" } else { "0" };
        std::fs::write(format!("/sys/class/net/{}/bridge/stp_state", name), val)?;
        Ok(())
    }

    fn set_bridge_fd(&self, name: &str, fd: u16) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/forward_delay", name), fd.to_string())?;
        Ok(())
    }

    fn set_bridge_hello(&self, name: &str, ht: u16) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/hello_time", name), ht.to_string())?;
        Ok(())
    }

    fn set_bridge_maxage(&self, name: &str, ma: u16) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/max_age", name), ma.to_string())?;
        Ok(())
    }

    fn set_bridge_ageing(&self, name: &str, at: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/ageing_time", name), at.to_string())?;
        Ok(())
    }

    fn set_bridge_priority(&self, name: &str, pri: u16) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/priority", name), pri.to_string())?;
        Ok(())
    }

    fn set_bridge_gfm(&self, name: &str, gfm: u16) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/group_fwd_mask", name), gfm.to_string())?;
        Ok(())
    }

    fn set_bridge_mcast_snooping(&self, name: &str, ms: bool) -> Result<()> {
        let val = if ms { "1" } else { "0" };
        std::fs::write(format!("/sys/class/net/{}/bridge/multicast_snooping", name), val)?;
        Ok(())
    }

    fn set_bridge_vlan_filtering(&self, name: &str, vf: bool) -> Result<()> {
        let val = if vf { "1" } else { "0" };
        std::fs::write(format!("/sys/class/net/{}/bridge/vlan_filtering", name), val)?;
        Ok(())
    }

    fn set_bridge_vlan_pvid(&self, name: &str, pvid: u16) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/default_pvid", name), pvid.to_string())?;
        Ok(())
    }

    fn set_bridge_vlan_protocol(&self, name: &str, proto: &str) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bridge/vlan_protocol", name), proto)?;
        Ok(())
    }

    fn set_bond_primary(&self, name: &str, primary: &str) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/primary", name), primary)?;
        Ok(())
    }

    fn set_bond_primary_reselect(&self, name: &str, pr: BondPrimaryReselect) -> Result<()> {
        let val = match pr {
            BondPrimaryReselect::Always => "always",
            BondPrimaryReselect::Better => "better",
            BondPrimaryReselect::Failure => "failure",
        };
        std::fs::write(format!("/sys/class/net/{}/bonding/primary_reselect", name), val)?;
        Ok(())
    }

    fn set_bond_miimon(&self, name: &str, miimon: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/miimon", name), miimon.to_string())?;
        Ok(())
    }

    fn set_bond_updelay(&self, name: &str, updelay: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/updelay", name), updelay.to_string())?;
        Ok(())
    }

    fn set_bond_downdelay(&self, name: &str, downdelay: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/downdelay", name), downdelay.to_string())?;
        Ok(())
    }

    fn set_bond_use_carrier(&self, name: &str, use_carrier: bool) -> Result<()> {
        let val = if use_carrier { "1" } else { "0" };
        std::fs::write(format!("/sys/class/net/{}/bonding/use_carrier", name), val)?;
        Ok(())
    }

    fn set_bond_arp_interval(&self, name: &str, interval: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/arp_interval", name), interval.to_string())?;
        Ok(())
    }

    fn set_bond_arp_ip_targets(&self, name: &str, targets: &[std::net::Ipv4Addr]) -> Result<()> {
        let val = targets.iter().map(|ip| ip.to_string()).collect::<Vec<_>>().join(" ");
        std::fs::write(format!("/sys/class/net/{}/bonding/arp_ip_target", name), val)?;
        Ok(())
    }

    fn set_bond_arp_validate(&self, name: &str, av: BondArpValidate) -> Result<()> {
        let val = match av {
            BondArpValidate::None => "none",
            BondArpValidate::Active => "active",
            BondArpValidate::Backup => "backup",
            BondArpValidate::All => "all",
        };
        std::fs::write(format!("/sys/class/net/{}/bonding/arp_validate", name), val)?;
        Ok(())
    }

    fn set_bond_fail_over_mac(&self, name: &str, fom: BondFailOverMac) -> Result<()> {
        let val = match fom {
            BondFailOverMac::None => "none",
            BondFailOverMac::Active => "active",
            BondFailOverMac::Follow => "follow",
        };
        std::fs::write(format!("/sys/class/net/{}/bonding/fail_over_mac", name), val)?;
        Ok(())
    }

    fn set_bond_xmit_hash_policy(&self, name: &str, xhp: BondXmitHashPolicy) -> Result<()> {
        let val = match xhp {
            BondXmitHashPolicy::Layer2 => "layer2",
            BondXmitHashPolicy::Layer23 => "layer2+3",
            BondXmitHashPolicy::Layer34 => "layer3+4",
            BondXmitHashPolicy::Encap23 => "encap2+3",
            BondXmitHashPolicy::Encap34 => "encap3+4",
            BondXmitHashPolicy::VlanSrcmac => "vlan+srcmac",
        };
        std::fs::write(format!("/sys/class/net/{}/bonding/xmit_hash_policy", name), val)?;
        Ok(())
    }

    fn set_bond_resend_igmp(&self, name: &str, rigmp: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/resend_igmp", name), rigmp.to_string())?;
        Ok(())
    }

    fn set_bond_num_peer_notif(&self, name: &str, npn: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/num_peer_notif", name), npn.to_string())?;
        Ok(())
    }

    fn set_bond_all_slaves_active(&self, name: &str, asa: bool) -> Result<()> {
        let val = if asa { "1" } else { "0" };
        std::fs::write(format!("/sys/class/net/{}/bonding/all_slaves_active", name), val)?;
        Ok(())
    }

    fn set_bond_min_links(&self, name: &str, ml: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/min_links", name), ml.to_string())?;
        Ok(())
    }

    fn set_bond_lp_interval(&self, name: &str, lpi: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/lp_interval", name), lpi.to_string())?;
        Ok(())
    }

    fn set_bond_packets_per_slave(&self, name: &str, pps: u32) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/bonding/packets_per_slave", name), pps.to_string())?;
        Ok(())
    }

    fn set_bond_lacp_rate(&self, name: &str, lr: BondLacpRate) -> Result<()> {
        let val = match lr {
            BondLacpRate::Slow => "slow",
            BondLacpRate::Fast => "fast",
        };
        std::fs::write(format!("/sys/class/net/{}/bonding/lacp_rate", name), val)?;
        Ok(())
    }

    fn set_bond_ad_select(&self, name: &str, ads: BondAdSelect) -> Result<()> {
        let val = match ads {
            BondAdSelect::Stable => "stable",
            BondAdSelect::Bandwidth => "bandwidth",
            BondAdSelect::Count => "count",
        };
        std::fs::write(format!("/sys/class/net/{}/bonding/ad_select", name), val)?;
        Ok(())
    }

    fn set_bond_tlb_dynamic_lb(&self, name: &str, tlb: bool) -> Result<()> {
        let val = if tlb { "1" } else { "0" };
        std::fs::write(format!("/sys/class/net/{}/bonding/tlb_dynamic_lb", name), val)?;
        Ok(())
    }

    fn set_vlan_flags(&self, name: &str, flags: VlanFlags) -> Result<()> {
        std::fs::write(format!("/sys/class/net/{}/vlan/flags", name), flags.0.to_string())?;
        Ok(())
    }

    fn set_vlan_ingress_map(&self, name: &str, map: &[(u32, u32)]) -> Result<()> {
        for (from, to) in map {
            std::fs::write(format!("/sys/class/net/{}/vlan/ingress_map", name), format!("{} {}", from, to))?;
        }
        Ok(())
    }

    fn set_vlan_egress_map(&self, name: &str, map: &[(u32, u32)]) -> Result<()> {
        for (from, to) in map {
            std::fs::write(format!("/sys/class/net/{}/vlan/egress_map", name), format!("{} {}", from, to))?;
        }
        Ok(())
    }
}

impl Default for NetdevManager {
    fn default() -> Self {
        Self::new()
    }
}

fn bond_mode_to_str(mode: BondMode) -> &'static str {
    match mode {
        BondMode::BalanceRr => "balance-rr",
        BondMode::ActiveBackup => "active-backup",
        BondMode::BalanceXor => "balance-xor",
        BondMode::Broadcast => "broadcast",
        BondMode::EightZeroTwoThreeAd => "802.3ad",
        BondMode::BalanceTlb => "balance-tlb",
        BondMode::BalanceAlb => "balance-alb",
    }
}

fn macvlan_mode_to_str(mode: MacvlanMode) -> &'static str {
    match mode {
        MacvlanMode::Private => "private",
        MacvlanMode::Vepa => "vepa",
        MacvlanMode::Bridge => "bridge",
        MacvlanMode::Passthru => "passthru",
        MacvlanMode::Source => "source",
    }
}

fn macsec_validation_to_str(val: MacsecValidation) -> &'static str {
    match val {
        MacsecValidation::Strict => "strict",
        MacsecValidation::Check => "check",
        MacsecValidation::Disabled => "disabled",
    }
}