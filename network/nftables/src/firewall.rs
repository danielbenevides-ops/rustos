//! High-level firewall management

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use crate::{Error, Result};
use crate::schema::*;
use crate::netlink::NetlinkConn;
use crate::ruleset::{RulesetManager, FirewallBuilder};

/// Firewall zone
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    pub interfaces: Vec<String>,
    pub sources: Vec<IpNetwork>,
    pub services: Vec<String>,
    pub ports: Vec<PortRule>,
    pub forward_ports: Vec<ForwardPort>,
    pub masquerade: bool,
    pub default_policy: DefaultPolicy,
    pub icmp_block: bool,
    pub icmp_block_inversion: bool,
}

impl Zone {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            interfaces: Vec::new(),
            sources: Vec::new(),
            services: Vec::new(),
            ports: Vec::new(),
            forward_ports: Vec::new(),
            masquerade: false,
            default_policy: DefaultPolicy::default(),
            icmp_block: false,
            icmp_block_inversion: false,
        }
    }

    pub fn add_interface(&mut self, iface: impl Into<String>) {
        self.interfaces.push(iface.into());
    }

    pub fn add_source(&mut self, source: IpNetwork) {
        self.sources.push(source);
    }

    pub fn add_service(&mut self, service: impl Into<String>) {
        self.services.push(service.into());
    }

    pub fn add_port(&mut self, port: PortRule) {
        self.ports.push(port);
    }

    pub fn set_masquerade(&mut self, enabled: bool) {
        self.masquerade = enabled;
    }
}

/// Port rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortRule {
    pub protocol: Protocol,
    pub port: u16,
    pub to_port: Option<u16>,
    pub description: Option<String>,
}

/// Forward port rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForwardPort {
    pub protocol: Protocol,
    pub port: u16,
    pub to_port: u16,
    pub to_addr: IpAddr,
}

/// Protocol
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Tcp,
    Udp,
    Sctp,
    Dccp,
}

impl Protocol {
    pub fn nft_name(&self) -> &'static str {
        match self {
            Protocol::Tcp => "tcp",
            Protocol::Udp => "udp",
            Protocol::Sctp => "sctp",
            Protocol::Dccp => "dccp",
        }
    }
}

/// Firewall configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallConfig {
    pub zones: HashMap<String, Zone>,
    pub default_zone: String,
    pub lockdown: bool,
    pub log_denied: bool,
}

impl Default for FirewallConfig {
    fn default() -> Self {
        let mut zones = HashMap::new();
        zones.insert("public".to_string(), Zone::new("public"));
        zones.insert("internal".to_string(), Zone::new("internal"));
        zones.insert("dmz".to_string(), Zone::new("dmz"));
        zones.insert("trusted".to_string(), Zone::new("trusted"));
        zones.insert("block".to_string(), Zone::new("block"));
        zones.insert("drop".to_string(), Zone::new("drop"));

        // Configure default zones
        if let Some(z) = zones.get_mut("public") {
            z.default_policy = DefaultPolicy { input: Policy::Drop, forward: Policy::Drop, output: Policy::Accept };
            z.add_service("ssh");
            z.add_service("dhcpv6-client");
        }
        if let Some(z) = zones.get_mut("internal") {
            z.default_policy = DefaultPolicy { input: Policy::Accept, forward: Policy::Accept, output: Policy::Accept };
        }
        if let Some(z) = zones.get_mut("trusted") {
            z.default_policy = DefaultPolicy { input: Policy::Accept, forward: Policy::Accept, output: Policy::Accept };
        }
        if let Some(z) = zones.get_mut("block") {
            z.default_policy = DefaultPolicy { input: Policy::Drop, forward: Policy::Drop, output: Policy::Accept };
            z.icmp_block = true;
        }
        if let Some(z) = zones.get_mut("drop") {
            z.default_policy = DefaultPolicy { input: Policy::Drop, forward: Policy::Drop, output: Policy::Drop };
            z.icmp_block = true;
        }

        Self {
            zones,
            default_zone: "public".to_string(),
            lockdown: false,
            log_denied: false,
        }
    }
}

/// Main firewall manager
pub struct Firewall {
    conn: Arc<NetlinkConn>,
    config: FirewallConfig,
    manager: RulesetManager,
    runtime_zones: HashMap<String, RuntimeZone>,
}

struct RuntimeZone {
    zone: Zone,
    input_chain: String,
    forward_chain: String,
    output_chain: String,
}

impl Firewall {
    /// Create a new firewall manager
    pub fn new(conn: Arc<NetlinkConn>, config: FirewallConfig) -> Result<Self> {
        let manager = RulesetManager::new(conn.clone());
        let mut firewall = Self {
            conn,
            config,
            manager,
            runtime_zones: HashMap::new(),
        };
        firewall.init_base_tables()?;
        Ok(firewall)
    }

    /// Create with default configuration
    pub fn with_defaults(conn: Arc<NetlinkConn>) -> Result<Self> {
        Self::new(conn, FirewallConfig::default())
    }

    /// Create a desktop firewall
    pub fn desktop(conn: Arc<NetlinkConn>) -> Result<Self> {
        let mut config = FirewallConfig::default();
        config.default_zone = "public".to_string();
        if let Some(z) = config.zones.get_mut("public") {
            z.add_service("ssh");
            z.add_service("dhcpv6-client");
            z.add_service("mdns");
            z.add_service("samba-client");
        }
        Self::new(conn, config)
    }

    /// Create a server firewall
    pub fn server(conn: Arc<NetlinkConn>) -> Result<Self> {
        let mut config = FirewallConfig::default();
        config.default_zone = "public".to_string();
        config.log_denied = true;
        if let Some(z) = config.zones.get_mut("public") {
            z.add_service("ssh");
        }
        Self::new(conn, config)
    }

    fn init_base_tables(&mut self) -> Result<()> {
        // Create inet filter table
        let mut table = Table::new(Family::Inet, "filter");

        // Base chains
        table.add_chain(Chain::base_chain("input", ChainType::Filter, Hook::Input, 0, Policy::Drop));
        table.add_chain(Chain::base_chain("forward", ChainType::Filter, Hook::Forward, 0, Policy::Drop));
        table.add_chain(Chain::base_chain("output", ChainType::Filter, Hook::Output, 0, Policy::Accept));

        // Zone chains will be created dynamically
        self.manager.add_table(table);
        Ok(())
    }

    /// Apply the firewall configuration
    pub fn apply(&mut self) -> Result<()> {
        self.build_zone_chains()?;
        self.build_interface_rules()?;
        self.build_source_rules()?;
        self.build_service_rules()?;
        self.build_port_rules()?;
        self.build_forward_rules()?;
        self.build_masquerade_rules()?;
        self.build_icmp_rules()?;
        self.build_logging_rules()?;

        self.manager.commit()
    }

    fn build_zone_chains(&mut self) -> Result<()> {
        for (name, zone) in &self.config.zones {
            let input_chain = format!("zone_{}_input", name);
            let forward_chain = format!("zone_{}_forward", name);
            let output_chain = format!("zone_{}_output", name);

            // Create zone chains
            let mut input = Chain::new(&input_chain);
            let mut forward = Chain::new(&forward_chain);
            let mut output = Chain::new(&output_chain);

            // Set default policy for zone chains
            // (handled by rules jumping to accept/drop)

            self.manager.add_chain(Family::Inet, "filter", input)?;
            self.manager.add_chain(Family::Inet, "filter", forward)?;
            self.manager.add_chain(Family::Inet, "filter", output)?;

            self.runtime_zones.insert(name.clone(), RuntimeZone {
                zone: zone.clone(),
                input_chain,
                forward_chain,
                output_chain,
            });
        }
        Ok(())
    }

    fn build_interface_rules(&mut self) -> Result<()> {
        // For each zone, add rules to jump to zone chains based on interface
        for (name, rt_zone) in &self.runtime_zones {
            for iface in &rt_zone.zone.interfaces {
                // Input
                let mut rule = Rule::new()
                    .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Iifname, setter: false }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String(iface.clone()), right: Value::String(iface.clone()) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Jump, chain: Some(rt_zone.input_chain.clone()) }))
                    .with_comment(format!("Zone {} interface {}", name, iface));
                self.manager.add_rule(Family::Inet, "filter", "input", rule)?;

                // Forward (ingress)
                let mut rule = Rule::new()
                    .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Iifname, setter: false }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String(iface.clone()), right: Value::String(iface.clone()) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Jump, chain: Some(rt_zone.forward_chain.clone()) }))
                    .with_comment(format!("Zone {} forward ingress {}", name, iface));
                self.manager.add_rule(Family::Inet, "filter", "forward", rule)?;

                // Forward (egress)
                let mut rule = Rule::new()
                    .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Oifname, setter: false }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String(iface.clone()), right: Value::String(iface.clone()) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Jump, chain: Some(rt_zone.forward_chain.clone()) }))
                    .with_comment(format!("Zone {} forward egress {}", name, iface));
                self.manager.add_rule(Family::Inet, "filter", "forward", rule)?;

                // Output
                let mut rule = Rule::new()
                    .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Oifname, setter: false }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String(iface.clone()), right: Value::String(iface.clone()) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Jump, chain: Some(rt_zone.output_chain.clone()) }))
                    .with_comment(format!("Zone {} output {}", name, iface));
                self.manager.add_rule(Family::Inet, "filter", "output", rule)?;
            }
        }
        Ok(())
    }

    fn build_source_rules(&mut self) -> Result<()> {
        for (name, rt_zone) in &self.runtime_zones {
            for source in &rt_zone.zone.sources {
                let mut rule = Rule::new()
                    .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip, field: "saddr".to_string(), offset: None, len: None }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::IpNetwork(*source), right: Value::IpNetwork(*source) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Jump, chain: Some(rt_zone.input_chain.clone()) }))
                    .with_comment(format!("Zone {} source {}", name, source));
                self.manager.add_rule(Family::Inet, "filter", "input", rule)?;
            }
        }
        Ok(())
    }

    fn build_service_rules(&mut self) -> Result<()> {
        // Service definitions (would typically come from /etc/services or firewalld service files)
        let services = self.get_service_definitions();

        for (name, rt_zone) in &self.runtime_zones {
            for service_name in &rt_zone.zone.services {
                if let Some(service) = services.get(service_name) {
                    for port in &service.ports {
                        let mut rule = Rule::new()
                            .add_expr(Expression::Payload(PayloadExpr {
                                protocol: match port.protocol {
                                    Protocol::Tcp => PayloadProtocol::Tcp,
                                    Protocol::Udp => PayloadProtocol::Udp,
                                    Protocol::Sctp => PayloadProtocol::Sctp,
                                    Protocol::Dccp => PayloadProtocol::Dccp,
                                },
                                field: "dport".to_string(),
                                offset: None,
                                len: None,
                            }))
                            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(port.port as u64), right: Value::Unsigned(port.port as u64) }))
                            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
                            .with_comment(format!("Zone {} service {} port {}", name, service_name, port.port));
                        self.manager.add_rule(Family::Inet, "filter", &rt_zone.input_chain, rule)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn build_port_rules(&mut self) -> Result<()> {
        for (name, rt_zone) in &self.runtime_zones {
            for port_rule in &rt_zone.zone.ports {
                let mut rule = Rule::new()
                    .add_expr(Expression::Payload(PayloadExpr {
                        protocol: match port_rule.protocol {
                            Protocol::Tcp => PayloadProtocol::Tcp,
                            Protocol::Udp => PayloadProtocol::Udp,
                            Protocol::Sctp => PayloadProtocol::Sctp,
                            Protocol::Dccp => PayloadProtocol::Dccp,
                        },
                        field: "dport".to_string(),
                        offset: None,
                        len: None,
                    }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(port_rule.port as u64), right: Value::Unsigned(port_rule.port as u64) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
                    .with_comment(port_rule.description.clone().unwrap_or_else(|| format!("Zone {} port {}", name, port_rule.port)));
                self.manager.add_rule(Family::Inet, "filter", &rt_zone.input_chain, rule)?;
            }
        }
        Ok(())
    }

    fn build_forward_rules(&mut self) -> Result<()> {
        for (name, rt_zone) in &self.runtime_zones {
            for fwd in &rt_zone.zone.forward_ports {
                // DNAT rule in prerouting
                let mut nat_table = Table::new(Family::Inet, "nat");
                let mut prerouting = Chain::base_chain("prerouting", ChainType::Nat, Hook::Prerouting, -100, Policy::Accept);

                let mut rule = Rule::new()
                    .add_expr(Expression::Payload(PayloadExpr {
                        protocol: match fwd.protocol {
                            Protocol::Tcp => PayloadProtocol::Tcp,
                            Protocol::Udp => PayloadProtocol::Udp,
                            _ => PayloadProtocol::Tcp,
                        },
                        field: "dport".to_string(),
                        offset: None,
                        len: None,
                    }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(fwd.port as u64), right: Value::Unsigned(fwd.port as u64) }))
                    .add_expr(Expression::Nat(NatExpr {
                        nat_type: NatType::Dnat,
                        family: Some(Family::Inet),
                        addr: Some(Value::IpAddr(fwd.to_addr)),
                        port: Some(Value::Unsigned(fwd.to_port as u64)),
                        flags: NatFlags(0),
                    }))
                    .with_comment(format!("Zone {} forward port {} to {}:{}", name, fwd.port, fwd.to_addr, fwd.to_port));
                self.manager.add_rule(Family::Inet, "nat", "prerouting", rule)?;

                // Allow forwarding in filter
                let mut rule = Rule::new()
                    .add_expr(Expression::Payload(PayloadExpr {
                        protocol: match fwd.protocol {
                            Protocol::Tcp => PayloadProtocol::Tcp,
                            Protocol::Udp => PayloadProtocol::Udp,
                            _ => PayloadProtocol::Tcp,
                        },
                        field: "dport".to_string(),
                        offset: None,
                        len: None,
                    }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(fwd.to_port as u64), right: Value::Unsigned(fwd.to_port as u64) }))
                    .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip, field: "daddr".to_string(), offset: None, len: None }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::IpAddr(fwd.to_addr), right: Value::IpAddr(fwd.to_addr) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
                    .with_comment(format!("Zone {} allow forward to {}:{}", name, fwd.to_addr, fwd.to_port));
                self.manager.add_rule(Family::Inet, "filter", &rt_zone.forward_chain, rule)?;
            }
        }
        Ok(())
    }

    fn build_masquerade_rules(&mut self) -> Result<()> {
        for (name, rt_zone) in &self.runtime_zones {
            if rt_zone.zone.masquerade {
                let mut rule = Rule::new()
                    .add_expr(Expression::Masquerade(MasqueradeExpr {
                        to_port: None,
                        flags: NatFlags(0),
                        family: Some(Family::Inet),
                    }))
                    .with_comment(format!("Zone {} masquerade", name));
                self.manager.add_rule(Family::Inet, "nat", "postrouting", rule)?;
            }
        }
        Ok(())
    }

    fn build_icmp_rules(&mut self) -> Result<()> {
        for (name, rt_zone) in &self.runtime_zones {
            if rt_zone.zone.icmp_block {
                let block = if rt_zone.zone.icmp_block_inversion { "accept" } else { "drop" };
                let verdict = if rt_zone.zone.icmp_block_inversion { Verdict::Accept } else { Verdict::Drop };

                // Block IPv4 ICMP
                let mut rule = Rule::new()
                    .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip, field: "protocol".to_string(), offset: None, len: None }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(1), right: Value::Unsigned(1) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict, chain: None }))
                    .with_comment(format!("Zone {} ICMP block", name));
                self.manager.add_rule(Family::Inet, "filter", &rt_zone.input_chain, rule)?;

                // Block IPv6 ICMPv6
                let mut rule = Rule::new()
                    .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip6, field: "nexthdr".to_string(), offset: None, len: None }))
                    .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(58), right: Value::Unsigned(58) }))
                    .add_expr(Expression::Verdict(VerdictExpr { verdict, chain: None }))
                    .with_comment(format!("Zone {} ICMPv6 block", name));
                self.manager.add_rule(Family::Inet, "filter", &rt_zone.input_chain, rule)?;
            }
        }
        Ok(())
    }

    fn build_logging_rules(&mut self) -> Result<()> {
        if !self.config.log_denied {
            return Ok(());
        }

        // Add logging before final drop in each zone
        for (name, rt_zone) in &self.runtime_zones {
            let mut rule = Rule::new()
                .add_expr(Expression::Log(LogExpr {
                    prefix: Some(format!("FIREWALL_DENY zone={} ", name)),
                    level: Some(LogLevel::Warning),
                    group: None,
                    snaplen: None,
                    queue_threshold: None,
                    flags: LogFlags(0),
                }))
                .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Drop, chain: None }))
                .with_comment(format!("Zone {} log and drop", name));
            self.manager.add_rule(Family::Inet, "filter", &rt_zone.input_chain, rule)?;
        }
        Ok(())
    }

    fn get_service_definitions(&self) -> HashMap<String, ServiceDefinition> {
        let mut services = HashMap::new();

        services.insert("ssh".to_string(), ServiceDefinition {
            name: "ssh".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Tcp, port: 22 }],
        });

        services.insert("http".to_string(), ServiceDefinition {
            name: "http".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Tcp, port: 80 }],
        });

        services.insert("https".to_string(), ServiceDefinition {
            name: "https".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Tcp, port: 443 }],
        });

        services.insert("dhcp".to_string(), ServiceDefinition {
            name: "dhcp".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Udp, port: 67 }, ServicePort { protocol: Protocol::Udp, port: 68 }],
        });

        services.insert("dhcpv6-client".to_string(), ServiceDefinition {
            name: "dhcpv6-client".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Udp, port: 546 }],
        });

        services.insert("dns".to_string(), ServiceDefinition {
            name: "dns".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Tcp, port: 53 }, ServicePort { protocol: Protocol::Udp, port: 53 }],
        });

        services.insert("mdns".to_string(), ServiceDefinition {
            name: "mdns".to_string(),
            ports: vec![ServicePort { protocol: Protocol::Udp, port: 5353 }],
        });

        services.insert("samba".to_string(), ServiceDefinition {
            name: "samba".to_string(),
            ports: vec![
                ServicePort { protocol: Protocol::Tcp, port: 139 },
                ServicePort { protocol: Protocol::Tcp, port: 445 },
                ServicePort { protocol: Protocol::Udp, port: 137 },
                ServicePort { protocol: Protocol::Udp, port: 138 },
            ],
        });

        services.insert("samba-client".to_string(), ServiceDefinition {
            name: "samba-client".to_string(),
            ports: vec![
                ServicePort { protocol: Protocol::Tcp, port: 139 },
                ServicePort { protocol: Protocol::Tcp, port: 445 },
            ],
        });

        services.insert("nfs".to_string(), ServiceDefinition {
            name: "nfs".to_string(),
            ports: vec![
                ServicePort { protocol: Protocol::Tcp, port: 111 },
                ServicePort { protocol: Protocol::Tcp, port: 2049 },
                ServicePort { protocol: Protocol::Udp, port: 111 },
                ServicePort { protocol: Protocol::Udp, port: 2049 },
            ],
        });

        services
    }

    /// Add an interface to a zone
    pub fn add_interface_to_zone(&mut self, zone: &str, interface: &str) -> Result<()> {
        if let Some(z) = self.config.zones.get_mut(zone) {
            z.add_interface(interface.to_string());
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Remove an interface from a zone
    pub fn remove_interface_from_zone(&mut self, zone: &str, interface: &str) -> Result<()> {
        if let Some(z) = self.config.zones.get_mut(zone) {
            z.interfaces.retain(|i| i != interface);
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Add a service to a zone
    pub fn add_service_to_zone(&mut self, zone: &str, service: &str) -> Result<()> {
        if let Some(z) = self.config.zones.get_mut(zone) {
            z.add_service(service.to_string());
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Add a port to a zone
    pub fn add_port_to_zone(&mut self, zone: &str, port: PortRule) -> Result<()> {
        if let Some(z) = self.config.zones.get_mut(zone) {
            z.add_port(port);
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Enable masquerade for a zone
    pub fn enable_masquerade(&mut self, zone: &str) -> Result<()> {
        if let Some(z) = self.config.zones.get_mut(zone) {
            z.set_masquerade(true);
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Disable masquerade for a zone
    pub fn disable_masquerade(&mut self, zone: &str) -> Result<()> {
        if let Some(z) = self.config.zones.get_mut(zone) {
            z.set_masquerade(false);
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Set default zone
    pub fn set_default_zone(&mut self, zone: &str) -> Result<()> {
        if self.config.zones.contains_key(zone) {
            self.config.default_zone = zone.to_string();
            Ok(())
        } else {
            Err(Error::NotFound(format!("Zone {}", zone)))
        }
    }

    /// Get current configuration
    pub fn config(&self) -> &FirewallConfig {
        &self.config
    }

    /// Reload firewall (re-apply configuration)
    pub fn reload(&mut self) -> Result<()> {
        // Flush current rules
        self.manager.flush_table(Family::Inet, "filter")?;
        self.manager.flush_table(Family::Inet, "nat")?;
        // Re-apply
        self.apply()
    }

    /// Get runtime statistics
    pub fn stats(&self) -> FirewallStats {
        FirewallStats {
            zones: self.config.zones.len(),
            active_zones: self.runtime_zones.len(),
            rules_estimate: self.estimate_rules(),
        }
    }

    fn estimate_rules(&self) -> usize {
        let mut count = 0;
        for (_, rt_zone) in &self.runtime_zones {
            count += rt_zone.zone.interfaces.len() * 4; // input, forward in/out, output
            count += rt_zone.zone.sources.len();
            count += rt_zone.zone.services.len() * 2; // approximate
            count += rt_zone.zone.ports.len();
            count += rt_zone.zone.forward_ports.len() * 2;
            if rt_zone.zone.masquerade { count += 1; }
            if rt_zone.zone.icmp_block { count += 2; }
            if self.config.log_denied { count += 1; }
        }
        count
    }
}

/// Service definition
#[derive(Debug, Clone)]
struct ServiceDefinition {
    name: String,
    ports: Vec<ServicePort>,
}

#[derive(Debug, Clone)]
struct ServicePort {
    protocol: Protocol,
    port: u16,
}

/// Firewall statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallStats {
    pub zones: usize,
    pub active_zones: usize,
    pub rules_estimate: usize,
}