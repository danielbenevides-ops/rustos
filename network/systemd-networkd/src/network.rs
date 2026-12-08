//! Network configuration application

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use ipnet::{IpNet, Ipv4Net, Ipv6Net};
use crate::{Error, Result};
use crate::config::{NetworkConfig, NetworkMatch, NetworkSection, DhcpMode, LinkLocalAddressing, DhcpIdentifier, AddressConfig, RouteConfig, RouteTableConfig, NeighborConfig, NeighborState, NeighborFlags, DhcpSection, DhcpServerSection, Ipv6AcceptRaSection, Ipv6SendRaSection, RouterPreference, RaPrefixConfig, DhcpRouteConfig};

/// Network manager for applying .network configurations
pub struct NetworkManager {
    applied_networks: HashMap<String, NetworkConfig>,
    dhcp_processes: HashMap<String, tokio::process::Child>,
    radvd_processes: HashMap<String, tokio::process::Child>,
}

impl NetworkManager {
    pub fn new() -> Self {
        Self {
            applied_networks: HashMap::new(),
            dhcp_processes: HashMap::new(),
            radvd_processes: HashMap::new(),
        }
    }

    /// Apply network configuration to an interface
    pub async fn apply_network(&mut self, interface: &str, config: &NetworkConfig) -> Result<()> {
        if !self.matches_interface(interface, &config.match_) {
            return Ok(());
        }

        // Apply network section
        self.apply_network_section(interface, &config.network).await?;

        // Apply addresses
        for addr in &config.addresses {
            self.add_address(interface, addr)?;
        }

        // Apply routes
        for route in &config.routes {
            self.add_route(interface, route)?;
        }

        // Apply route tables
        for rt in &config.route_tables {
            self.apply_route_table(interface, rt)?;
        }

        // Apply neighbors
        for neighbor in &config.neighbor {
            self.add_neighbor(interface, neighbor)?;
        }

        // Apply DNS
        if !config.dns.is_empty() {
            self.set_dns(interface, &config.dns)?;
        }
        if !config.dns_search.is_empty() {
            self.set_dns_search(interface, &config.dns_search)?;
        }
        if !config.dns_options.is_empty() {
            self.set_dns_options(interface, &config.dns_options)?;
        }

        // Handle DHCP
        if let Some(dhcp) = &config.dhcp {
            self.handle_dhcp(interface, dhcp).await?;
        }

        // Handle DHCP server
        if let Some(dhcp_server) = &config.dhcp_server {
            self.handle_dhcp_server(interface, dhcp_server).await?;
        }

        // Handle IPv6 RA
        if let Some(ra) = &config.ipv6_accept_ra {
            self.handle_ipv6_accept_ra(interface, ra).await?;
        }

        // Handle IPv6 send RA
        if let Some(send_ra) = &config.ipv6_send_ra {
            self.handle_ipv6_send_ra(interface, send_ra).await?;
        }

        // Link-local addressing
        if let Some(lla) = config.link_local_addressing {
            self.configure_link_local(interface, lla)?;
        }

        // LLMNR/mDNS
        if let Some(llmnr) = config.llmnr {
            self.set_llmnr(interface, llmnr)?;
        }
        if let Some(mdns) = config.mdns {
            self.set_mdns(interface, mdns)?;
        }

        // DNSSEC
        if let Some(dnssec) = config.dnssec {
            self.set_dnssec(interface, dnssec)?;
        }

        // DNS over TLS
        if let Some(dot) = config.dns_over_tls {
            self.set_dns_over_tls(interface, dot)?;
        }

        // NTP
        if !config.ntp.is_empty() {
            self.set_ntp(interface, &config.ntp)?;
        }

        // Captive portal
        if let Some(cp) = &config.captive_portal {
            self.set_captive_portal(interface, cp)?;
        }

        // Ignore carrier loss
        if let Some(icl) = config.ignore_carrier_loss {
            self.set_ignore_carrier_loss(interface, icl)?;
        }

        // Configure without carrier
        if let Some(cwc) = config.configure_without_carrier {
            self.set_configure_without_carrier(interface, cwc)?;
        }

        self.applied_networks.insert(interface.to_string(), config.clone());
        Ok(())
    }

    /// Remove network configuration
    pub async fn remove_network(&mut self, interface: &str) -> Result<()> {
        if let Some(config) = self.applied_networks.remove(interface) {
            // Stop DHCP client
            if let Some(mut proc) = self.dhcp_processes.remove(interface) {
                proc.kill().await?;
            }

            // Stop radvd
            if let Some(mut proc) = self.radvd_processes.remove(interface) {
                proc.kill().await?;
            }

            // Flush addresses and routes
            self.flush_addresses(interface)?;
            self.flush_routes(interface)?;
        }
        Ok(())
    }

    fn matches_interface(&self, interface: &str, match_: &NetworkMatch) -> bool {
        if let Some(name) = &match_.name {
            if !self.match_pattern(interface, name) {
                return false;
            }
        }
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
        true
    }

    fn match_pattern(&self, value: &str, pattern: &str) -> bool {
        if pattern.contains('*') || pattern.contains('?') {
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

    fn interface_matches_mac(&self, interface: &str, pattern: &str) -> bool {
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

    async fn apply_network_section(&self, interface: &str, network: &NetworkSection) -> Result<()> {
        // Most settings are handled by specific methods
        Ok(())
    }

    fn add_address(&self, interface: &str, addr: &AddressConfig) -> Result<()> {
        let output = Command::new("ip")
            .arg("address").arg("add").arg("dev").arg(interface)
            .arg(addr.address.to_string())
            .output()?;

        if !output.status.success() {
            return Err(Error::Config(format!("Failed to add address: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Set preferred/valid lifetime if specified
        if let Some(pref) = addr.preferred_lifetime {
            // Would use ip address change with preferred_lft
        }
        if let Some(valid) = addr.valid_lifetime {
            // Would use ip address change with valid_lft
        }

        Ok(())
    }

    fn add_route(&self, interface: &str, route: &RouteConfig) -> Result<()> {
        let mut cmd = Command::new("ip");
        cmd.arg("route").arg("add").arg(route.destination.to_string());

        if let Some(gw) = route.gateway {
            cmd.arg("via").arg(gw.to_string());
        }
        if let Some(src) = route.source {
            cmd.arg("src").arg(src.to_string());
        }
        if let Some(metric) = route.metric {
            cmd.arg("metric").arg(metric.to_string());
        }
        if let Some(table) = route.table {
            cmd.arg("table").arg(table.to_string());
        }
        if let Some(scope) = route.scope {
            cmd.arg("scope").arg(route_scope_to_str(scope));
        }
        if let Some(proto) = route.protocol {
            cmd.arg("proto").arg(route_protocol_to_str(proto));
        }
        if let Some(type_) = route.type_ {
            cmd.arg("type").arg(route_type_to_str(type_));
        }
        if let Some(mtu) = route.mtu {
            cmd.arg("mtu").arg(mtu.to_string());
        }
        if let Some(window) = route.window {
            cmd.arg("window").arg(window.to_string());
        }
        if let Some(rtt) = route.rtt {
            cmd.arg("rtt").arg(rtt.to_string());
        }
        if let Some(rttvar) = route.rttvar {
            cmd.arg("rttvar").arg(rttvar.to_string());
        }
        if let Some(hoplimit) = route.hoplimit {
            cmd.arg("hoplimit").arg(hoplimit.to_string());
        }
        if let Some(pref) = route.pref {
            cmd.arg("pref").arg(route_pref_to_str(pref));
        }
        cmd.arg("dev").arg(interface);

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to add route: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn apply_route_table(&self, interface: &str, rt: &RouteTableConfig) -> Result<()> {
        for route in &rt.routes {
            let mut cmd = Command::new("ip");
            cmd.arg("route").arg("add").arg("table").arg(rt.table.to_string())
                .arg(route.destination.to_string());

            if let Some(gw) = route.gateway {
                cmd.arg("via").arg(gw.to_string());
            }
            if let Some(src) = route.source {
                cmd.arg("src").arg(src.to_string());
            }
            if let Some(metric) = route.metric {
                cmd.arg("metric").arg(metric.to_string());
            }
            if let Some(scope) = route.scope {
                cmd.arg("scope").arg(route_scope_to_str(scope));
            }
            if let Some(proto) = route.protocol {
                cmd.arg("proto").arg(route_protocol_to_str(proto));
            }
            if let Some(type_) = route.type_ {
                cmd.arg("type").arg(route_type_to_str(type_));
            }
            cmd.arg("dev").arg(interface);

            let output = cmd.output()?;
            if !output.status.success() {
                return Err(Error::Config(format!("Failed to add route: {}", String::from_utf8_lossy(&output.stderr))));
            }
        }
        Ok(())
    }

    fn add_neighbor(&self, interface: &str, neighbor: &NeighborConfig) -> Result<()> {
        let mut cmd = Command::new("ip");
        cmd.arg("neigh").arg("add").arg(neighbor.address.to_string())
            .arg("dev").arg(interface);

        if let Some(lladdr) = &neighbor.link_layer_address {
            cmd.arg("lladdr").arg(lladdr);
        }

        if let Some(state) = neighbor.state {
            cmd.arg("nud").arg(neighbor_state_to_str(state));
        }

        if neighbor.flags.0 != 0 {
            let mut flags = Vec::new();
            if neighbor.flags.0 & NeighborFlags::USE.0 != 0 { flags.push("use"); }
            if neighbor.flags.0 & NeighborFlags::SELF.0 != 0 { flags.push("self"); }
            if neighbor.flags.0 & NeighborFlags::MASTER.0 != 0 { flags.push("master"); }
            if neighbor.flags.0 & NeighborFlags::PROXY.0 != 0 { flags.push("proxy"); }
            if neighbor.flags.0 & NeighborFlags::ROUTER.0 != 0 { flags.push("router"); }
            cmd.arg("flags").arg(flags.join(","));
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to add neighbor: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn set_dns(&self, interface: &str, dns: &[IpAddr]) -> Result<()> {
        // Write to systemd-resolved or resolv.conf
        let content = dns.iter().map(|ip| format!("nameserver {}", ip)).collect::<Vec<_>>().join("\n");
        std::fs::write(format!("/run/systemd/resolve/{}.conf", interface), content)?;
        Ok(())
    }

    fn set_dns_search(&self, interface: &str, search: &[String]) -> Result<()> {
        let content = format!("search {}", search.join(" "));
        std::fs::write(format!("/run/systemd/resolve/{}.search", interface), content)?;
        Ok(())
    }

    fn set_dns_options(&self, interface: &str, options: &[String]) -> Result<()> {
        let content = format!("options {}", options.join(" "));
        std::fs::write(format!("/run/systemd/resolve/{}.options", interface), content)?;
        Ok(())
    }

    async fn handle_dhcp(&self, interface: &str, dhcp: &DhcpSection) -> Result<()> {
        // Start dhcpcd or internal DHCP client
        let mut cmd = Command::new("dhcpcd");
        cmd.arg("-n").arg("-w").arg(interface)
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        if let Some(use_dns) = dhcp.use_dns {
            if !use_dns { cmd.arg("-R"); }
        }
        if let Some(use_ntp) = dhcp.use_ntp {
            if !use_ntp { cmd.arg("-N"); }
        }
        if let Some(use_mtu) = dhcp.use_mtu {
            if !use_mtu { cmd.arg("-M"); }
        }
        if let Some(use_domains) = dhcp.use_domains {
            if !use_domains { cmd.arg("-D"); }
        }
        if let Some(use_routes) = dhcp.use_routes {
            if !use_routes { cmd.arg("-G"); }
        }
        if let Some(use_timezone) = dhcp.use_timezone {
            if !use_timezone { cmd.arg("-T"); }
        }
        if let Some(use_hostname) = dhcp.use_hostname {
            if !use_hostname { cmd.arg("-H"); }
        }
        if let Some(metric) = dhcp.route_metric {
            cmd.arg("-m").arg(metric.to_string());
        }
        if let Some(gw) = dhcp.gateway {
            cmd.arg("-g").arg(gw.to_string());
        }
        if let Some(client_id) = &dhcp.client_id {
            cmd.arg("-I").arg(client_id);
        }
        if let Some(vendor) = &dhcp.vendor_class {
            cmd.arg("-V").arg(vendor);
        }
        if let Some(iaid) = dhcp.iaid {
            cmd.arg("--iaid").arg(iaid.to_string());
        }
        if let Some(send_hostname) = dhcp.send_hostname {
            if !send_hostname { cmd.arg("-H"); }
        }
        if let Some(hostname) = &dhcp.hostname {
            cmd.arg("-h").arg(hostname);
        }

        // Spawn in background
        let mut child = cmd.spawn()?;

        // Store process for cleanup
        // self.dhcp_processes.insert(interface.to_string(), child);

        Ok(())
    }

    async fn handle_dhcp_server(&self, _interface: &str, _dhcp_server: &DhcpServerSection) -> Result<()> {
        // Would start dnsmasq or internal DHCP server
        Ok(())
    }

    async fn handle_ipv6_accept_ra(&self, _interface: &str, _ra: &Ipv6AcceptRaSection) -> Result<()> {
        // Enable/disable IPv6 RA acceptance
        Ok(())
    }

    async fn handle_ipv6_send_ra(&self, interface: &str, send_ra: &Ipv6SendRaSection) -> Result<()> {
        if !send_ra.enabled {
            return Ok(());
        }

        // Generate radvd config
        let mut config = String::new();
        config.push_str(&format!("interface {}\n", interface));
        config.push_str("{\n");
        config.push_str(&format!("  AdvSendAdvert {};\n", if send_ra.enabled { "on" } else { "off" }));
        if let Some(managed) = send_ra.managed {
            config.push_str(&format!("  AdvManagedFlag {};\n", if managed { "on" } else { "off" }));
        }
        if let Some(other) = send_ra.other_config {
            config.push_str(&format!("  AdvOtherConfigFlag {};\n", if other { "on" } else { "off" }));
        }
        if let Some(max) = send_ra.max_interval {
            config.push_str(&format!("  MaxRtrAdvInterval {};\n", max.as_secs()));
        }
        if let Some(min) = send_ra.min_interval {
            config.push_str(&format!("  MinRtrAdvInterval {};\n", min.as_secs()));
        }
        if let Some(lifetime) = send_ra.lifetime {
            config.push_str(&format!("  AdvDefaultLifetime {};\n", lifetime.as_secs()));
        }
        if let Some(hop) = send_ra.hop_limit {
            config.push_str(&format!("  AdvCurHopLimit {};\n", hop));
        }
        if let Some(reachable) = send_ra.reachable_time {
            config.push_str(&format!("  AdvReachableTime {};\n", reachable.as_millis()));
        }
        if let Some(retrans) = send_ra.retransmit_time {
            config.push_str(&format!("  AdvRetransTimer {};\n", retrans.as_millis()));
        }
        if let Some(pref) = send_ra.router_preference {
            config.push_str(&format!("  AdvDefaultPreference {};\n", router_pref_to_str(pref)));
        }
        for dns in &send_ra.dns {
            config.push_str(&format!("  RDNSS {} {{\n", dns));
            config.push_str("  };\n");
        }
        for domain in &send_ra.domains {
            config.push_str(&format!("  DNSSL {} {{\n", domain));
            config.push_str("  };\n");
        }
        for prefix in &send_ra.prefixes {
            config.push_str(&format!("  prefix {} {{\n", prefix.prefix));
            if let Some(pref_lft) = prefix.preferred_lifetime {
                config.push_str(&format!("    AdvPreferredLifetime {};\n", pref_lft.as_secs()));
            }
            if let Some(valid_lft) = prefix.valid_lifetime {
                config.push_str(&format!("    AdvValidLifetime {};\n", valid_lft.as_secs()));
            }
            if let Some(on_link) = prefix.on_link {
                config.push_str(&format!("    AdvOnLink {};\n", if on_link { "on" } else { "off" }));
            }
            if let Some(auto) = prefix.autonomous {
                config.push_str(&format!("    AdvAutonomous {};\n", if auto { "on" } else { "off" }));
            }
            config.push_str("  };\n");
        }
        config.push_str("};\n");

        // Write config and start radvd
        let config_path = format!("/run/radvd/{}.conf", interface);
        std::fs::create_dir_all("/run/radvd")?;
        std::fs::write(&config_path, config)?;

        let mut cmd = Command::new("radvd");
        cmd.arg("-C").arg(&config_path)
            .arg("-m").arg("syslog")
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let mut child = cmd.spawn()?;
        // self.radvd_processes.insert(interface.to_string(), child);

        Ok(())
    }

    fn configure_link_local(&self, _interface: &str, _lla: LinkLocalAddressing) -> Result<()> {
        Ok(())
    }

    fn set_llmnr(&self, _interface: &str, _enabled: bool) -> Result<()> {
        Ok(())
    }

    fn set_mdns(&self, _interface: &str, _enabled: bool) -> Result<()> {
        Ok(())
    }

    fn set_dnssec(&self, _interface: &str, _mode: crate::config::DnsSecMode) -> Result<()> {
        Ok(())
    }

    fn set_dns_over_tls(&self, _interface: &str, _mode: crate::config::DnsOverTlsMode) -> Result<()> {
        Ok(())
    }

    fn set_ntp(&self, _interface: &str, _ntp: &[String]) -> Result<()> {
        Ok(())
    }

    fn set_captive_portal(&self, _interface: &str, _url: &str) -> Result<()> {
        Ok(())
    }

    fn set_ignore_carrier_loss(&self, _interface: &str, _enabled: bool) -> Result<()> {
        Ok(())
    }

    fn set_configure_without_carrier(&self, _interface: &str, _enabled: bool) -> Result<()> {
        Ok(())
    }

    fn flush_addresses(&self, interface: &str) -> Result<()> {
        let output = Command::new("ip")
            .arg("address").arg("flush").arg("dev").arg(interface)
            .output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to flush addresses: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    fn flush_routes(&self, interface: &str) -> Result<()> {
        let output = Command::new("ip")
            .arg("route").arg("flush").arg("dev").arg(interface)
            .output()?;
        if !output.status.success() {
            return Err(Error::Config(format!("Failed to flush routes: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }
}

impl Default for NetworkManager {
    fn default() -> Self {
        Self::new()
    }
}

fn route_scope_to_str(scope: crate::config::RouteScope) -> &'static str {
    match scope {
        crate::config::RouteScope::Global => "global",
        crate::config::RouteScope::Link => "link",
        crate::config::RouteScope::Host => "host",
        crate::config::RouteScope::Site => "site",
    }
}

fn route_protocol_to_str(proto: crate::config::RouteProtocol) -> &'static str {
    match proto {
        crate::config::RouteProtocol::Static => "static",
        crate::config::RouteProtocol::Kernel => "kernel",
        crate::config::RouteProtocol::Boot => "boot",
        crate::config::RouteProtocol::Dhcp => "dhcp",
        crate::config::RouteProtocol::Ra => "ra",
        crate::config::RouteProtocol::Redirect => "redirect",
    }
}

fn route_type_to_str(type_: crate::config::RouteType) -> &'static str {
    match type_ {
        crate::config::RouteType::Unicast => "unicast",
        crate::config::RouteType::Local => "local",
        crate::config::RouteType::Broadcast => "broadcast",
        crate::config::RouteType::Multicast => "multicast",
        crate::config::RouteType::Throw => "throw",
        crate::config::RouteType::Unreachable => "unreachable",
        crate::config::RouteType::Prohibit => "prohibit",
        crate::config::RouteType::Blackhole => "blackhole",
        crate::config::RouteType::Xresolve => "xresolve",
    }
}

fn route_pref_to_str(pref: crate::config::RoutePref) -> &'static str {
    match pref {
        crate::config::RoutePref::Low => "low",
        crate::config::RoutePref::Medium => "medium",
        crate::config::RoutePref::High => "high",
    }
}

fn neighbor_state_to_str(state: NeighborState) -> &'static str {
    match state {
        NeighborState::Permanent => "permanent",
        NeighborState::Noarp => "noarp",
        NeighborState::Stale => "stale",
        NeighborState::Reachable => "reachable",
        NeighborState::Delay => "delay",
        NeighborState::Probe => "probe",
        NeighborState::Failed => "failed",
        NeighborState::Incomplete => "incomplete",
    }
}

fn router_pref_to_str(pref: RouterPreference) -> &'static str {
    match pref {
        RouterPreference::Low => "low",
        RouterPreference::Medium => "medium",
        RouterPreference::High => "high",
    }
}