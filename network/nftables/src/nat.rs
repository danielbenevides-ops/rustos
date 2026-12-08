//! NAT management - port forwarding, masquerade, SNAT/DNAT

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use crate::{Error, Result};
use crate::schema::*;
use crate::netlink::{NetlinkConn, NlMessage, NftFamily, NfNetlinkMsgType, NftAttr, NftRuleAttr, NftExprAttr, Batch};

/// NAT manager for handling NAT rules
pub struct NatManager {
    conn: Arc<NetlinkConn>,
    rules: HashMap<u64, NatRule>,
    next_handle: u64,
    port_forwards: HashMap<u64, PortForward>,
}

impl NatManager {
    /// Create a new NAT manager
    pub fn new(conn: Arc<NetlinkConn>) -> Self {
        Self {
            conn,
            rules: HashMap::new(),
            next_handle: 1000,
            port_forwards: HashMap::new(),
        }
    }

    /// Add a SNAT rule
    pub fn add_snat(&mut self, rule: NatRule) -> Result<u64> {
        if rule.nat_type != NatType::Snat {
            return Err(Error::InvalidConfig("Rule must be SNAT type".into()));
        }
        let handle = self.next_handle;
        self.next_handle += 1;
        self.install_nat_rule(&rule, handle)?;
        self.rules.insert(handle, rule);
        Ok(handle)
    }

    /// Add a DNAT rule (port forward)
    pub fn add_dnat(&mut self, rule: NatRule) -> Result<u64> {
        if rule.nat_type != NatType::Dnat {
            return Err(Error::InvalidConfig("Rule must be DNAT type".into()));
        }
        let handle = self.next_handle;
        self.next_handle += 1;
        self.install_nat_rule(&rule, handle)?;
        self.rules.insert(handle, rule);
        Ok(handle)
    }

    /// Add a port forward rule (convenience method)
    pub fn add_port_forward(&mut self, forward: PortForward) -> Result<u64> {
        let rule = NatRule {
            nat_type: NatType::Dnat,
            family: forward.family,
            table: "nat".to_string(),
            chain: "prerouting".to_string(),
            protocol: forward.protocol,
            src_addr: None,
            dst_addr: Some(forward.dst_addr),
            src_port: None,
            dst_port: Some(forward.dst_port),
            to_addr: Some(forward.to_addr),
            to_port: Some(forward.to_port),
            in_interface: forward.in_interface,
            out_interface: None,
            flags: NatFlags(0),
            description: forward.description.clone(),
        };
        let handle = self.add_dnat(rule)?;
        self.port_forwards.insert(handle, forward);
        Ok(handle)
    }

    /// Add a masquerade rule
    pub fn add_masquerade(&mut self, rule: MasqueradeRule) -> Result<u64> {
        let handle = self.next_handle;
        self.next_handle += 1;
        self.install_masquerade_rule(&rule, handle)?;
        self.rules.insert(handle, NatRule {
            nat_type: NatType::Snat,
            family: rule.family,
            table: "nat".to_string(),
            chain: "postrouting".to_string(),
            protocol: None,
            src_addr: rule.src_addr,
            dst_addr: None,
            src_port: None,
            dst_port: None,
            to_addr: None,
            to_port: rule.to_port,
            in_interface: None,
            out_interface: rule.out_interface,
            flags: rule.flags,
            description: rule.description,
        });
        Ok(handle)
    }

    /// Add a redirect rule (local port redirect)
    pub fn add_redirect(&mut self, rule: RedirectRule) -> Result<u64> {
        let handle = self.next_handle;
        self.next_handle += 1;
        self.install_redirect_rule(&rule, handle)?;
        self.rules.insert(handle, NatRule {
            nat_type: NatType::Dnat,
            family: rule.family,
            table: "nat".to_string(),
            chain: "prerouting".to_string(),
            protocol: rule.protocol,
            src_addr: None,
            dst_addr: None,
            src_port: None,
            dst_port: Some(rule.dst_port),
            to_addr: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            to_port: Some(rule.to_port),
            in_interface: rule.in_interface,
            out_interface: None,
            flags: rule.flags,
            description: rule.description,
        });
        Ok(handle)
    }

    /// Remove a NAT rule by handle
    pub fn remove_rule(&mut self, handle: u64) -> Result<()> {
        if let Some(rule) = self.rules.remove(&handle) {
            self.uninstall_nat_rule(&rule, handle)?;
            self.port_forwards.remove(&handle);
        }
        Ok(())
    }

    /// Get all NAT rules
    pub fn list_rules(&self) -> Vec<&NatRule> {
        self.rules.values().collect()
    }

    /// Get port forwards
    pub fn list_port_forwards(&self) -> Vec<&PortForward> {
        self.port_forwards.values().collect()
    }

    /// Flush all NAT rules
    pub fn flush(&mut self) -> Result<()> {
        // Flush nat table chains
        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;

        // Delete all rules in prerouting and postrouting
        for chain in ["prerouting", "postrouting", "output"] {
            let mut msg = NlMessage::new(NftFamily::Inet, NfNetlinkMsgType::DelRule, 0);
            let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
            rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, b"nat");
            rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, chain.as_bytes());
            rule_attr.finish();
            batch.add(msg)?;
        }

        batch.end()?;
        self.rules.clear();
        self.port_forwards.clear();
        Ok(())
    }

    fn install_nat_rule(&self, rule: &NatRule, handle: u64) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(rule.family), NfNetlinkMsgType::NewRule, NLM_F_CREATE as u16 | NLM_F_APPEND as u16 | NLM_F_ACK as u16);
        let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
        rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, rule.table.as_bytes());
        rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, rule.chain.as_bytes());

        let mut expr_attr = rule_attr.buffer.nest_start(NftRuleAttr::Expr as u16);

        // Match protocol if specified
        if let Some(proto) = rule.protocol {
            let mut payload = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            payload.buffer.put_attr(NftExprAttr::Name as u16, b"payload");
            let mut data = payload.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, match proto {
                Protocol::Tcp => b"tcp",
                Protocol::Udp => b"udp",
                Protocol::Sctp => b"sctp",
                Protocol::Dccp => b"dccp",
            });
            data.buffer.put_attr(1, b"dport");
            data.finish();
            payload.finish();

            // Compare port if specified
            if let Some(port) = rule.dst_port {
                let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
                cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
                let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
                data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
                data.buffer.put_attr(1, &port.to_ne_bytes());
                data.finish();
                cmp.finish();
            }
        }

        // Match source address if specified
        if let Some(addr) = rule.src_addr {
            let mut payload = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            payload.buffer.put_attr(NftExprAttr::Name as u16, b"payload");
            let mut data = payload.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, match rule.family {
                Family::Ip | Family::Inet => b"ip",
                Family::Ip6 => b"ip6",
                _ => b"ip",
            });
            data.buffer.put_attr(1, b"saddr");
            data.finish();
            payload.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, &addr.to_string().as_bytes());
            data.finish();
            cmp.finish();
        }

        // Match destination address if specified
        if let Some(addr) = rule.dst_addr {
            let mut payload = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            payload.buffer.put_attr(NftExprAttr::Name as u16, b"payload");
            let mut data = payload.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, match rule.family {
                Family::Ip | Family::Inet => b"ip",
                Family::Ip6 => b"ip6",
                _ => b"ip",
            });
            data.buffer.put_attr(1, b"daddr");
            data.finish();
            payload.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, &addr.to_string().as_bytes());
            data.finish();
            cmp.finish();
        }

        // Match input interface if specified
        if let Some(iface) = &rule.in_interface {
            let mut meta = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            meta.buffer.put_attr(NftExprAttr::Name as u16, b"meta");
            let mut data = meta.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, b"iifname");
            data.finish();
            meta.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, iface.as_bytes());
            data.finish();
            cmp.finish();
        }

        // Match output interface if specified
        if let Some(iface) = &rule.out_interface {
            let mut meta = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            meta.buffer.put_attr(NftExprAttr::Name as u16, b"meta");
            let mut data = meta.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, b"oifname");
            data.finish();
            meta.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, iface.as_bytes());
            data.finish();
            cmp.finish();
        }

        // NAT action
        let mut nat = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
        nat.buffer.put_attr(NftExprAttr::Name as u16, match rule.nat_type {
            NatType::Snat => b"snat",
            NatType::Dnat => b"dnat",
        });
        let mut data = nat.buffer.nest_start(NftExprAttr::Data as u16);
        if let Some(addr) = rule.to_addr {
            data.buffer.put_attr(0, &addr.to_string().as_bytes());
        }
        if let Some(port) = rule.to_port {
            data.buffer.put_attr(1, &port.to_ne_bytes());
        }
        if rule.flags.0 != 0 {
            data.buffer.put_attr(2, &rule.flags.0.to_ne_bytes());
        }
        data.finish();
        nat.finish();

        expr_attr.finish();
        rule_attr.finish();

        // Send via batch
        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;
        batch.add(msg)?;
        batch.end()?;
        Ok(())
    }

    fn install_masquerade_rule(&self, rule: &MasqueradeRule, handle: u64) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(rule.family), NfNetlinkMsgType::NewRule, NLM_F_CREATE as u16 | NLM_F_APPEND as u16 | NLM_F_ACK as u16);
        let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
        rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, b"nat");
        rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, b"postrouting");

        let mut expr_attr = rule_attr.buffer.nest_start(NftRuleAttr::Expr as u16);

        // Match source address if specified
        if let Some(addr) = rule.src_addr {
            let mut payload = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            payload.buffer.put_attr(NftExprAttr::Name as u16, b"payload");
            let mut data = payload.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, match rule.family {
                Family::Ip | Family::Inet => b"ip",
                Family::Ip6 => b"ip6",
                _ => b"ip",
            });
            data.buffer.put_attr(1, b"saddr");
            data.finish();
            payload.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, &addr.to_string().as_bytes());
            data.finish();
            cmp.finish();
        }

        // Match output interface if specified
        if let Some(iface) = &rule.out_interface {
            let mut meta = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            meta.buffer.put_attr(NftExprAttr::Name as u16, b"meta");
            let mut data = meta.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, b"oifname");
            data.finish();
            meta.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, iface.as_bytes());
            data.finish();
            cmp.finish();
        }

        // Masquerade action
        let mut masq = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
        masq.buffer.put_attr(NftExprAttr::Name as u16, b"masquerade");
        if rule.to_port.is_some() || rule.flags.0 != 0 {
            let mut data = masq.buffer.nest_start(NftExprAttr::Data as u16);
            if let Some(port) = rule.to_port {
                data.buffer.put_attr(0, &port.to_ne_bytes());
            }
            if rule.flags.0 != 0 {
                data.buffer.put_attr(1, &rule.flags.0.to_ne_bytes());
            }
            data.finish();
        }
        masq.finish();

        expr_attr.finish();
        rule_attr.finish();

        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;
        batch.add(msg)?;
        batch.end()?;
        Ok(())
    }

    fn install_redirect_rule(&self, rule: &RedirectRule, handle: u64) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(rule.family), NfNetlinkMsgType::NewRule, NLM_F_CREATE as u16 | NLM_F_APPEND as u16 | NLM_F_ACK as u16);
        let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
        rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, b"nat");
        rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, b"prerouting");

        let mut expr_attr = rule_attr.buffer.nest_start(NftRuleAttr::Expr as u16);

        // Match protocol
        if let Some(proto) = rule.protocol {
            let mut payload = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            payload.buffer.put_attr(NftExprAttr::Name as u16, b"payload");
            let mut data = payload.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, match proto {
                Protocol::Tcp => b"tcp",
                Protocol::Udp => b"udp",
                _ => b"tcp",
            });
            data.buffer.put_attr(1, b"dport");
            data.finish();
            payload.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, &rule.dst_port.to_ne_bytes());
            data.finish();
            cmp.finish();
        }

        // Match input interface if specified
        if let Some(iface) = &rule.in_interface {
            let mut meta = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            meta.buffer.put_attr(NftExprAttr::Name as u16, b"meta");
            let mut data = meta.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, b"iifname");
            data.finish();
            meta.finish();

            let mut cmp = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
            cmp.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
            let mut data = cmp.buffer.nest_start(NftExprAttr::Data as u16);
            data.buffer.put_attr(0, &(CmpOp::Eq as u32).to_ne_bytes());
            data.buffer.put_attr(1, iface.as_bytes());
            data.finish();
            cmp.finish();
        }

        // Redirect action
        let mut redir = expr_attr.buffer.nest_start(NftExprAttr::Name as u16);
        redir.buffer.put_attr(NftExprAttr::Name as u16, b"redirect");
        let mut data = redir.buffer.nest_start(NftExprAttr::Data as u16);
        data.buffer.put_attr(0, &rule.to_port.to_ne_bytes());
        if rule.flags.0 != 0 {
            data.buffer.put_attr(1, &rule.flags.0.to_ne_bytes());
        }
        data.finish();
        redir.finish();

        expr_attr.finish();
        rule_attr.finish();

        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;
        batch.add(msg)?;
        batch.end()?;
        Ok(())
    }

    fn uninstall_nat_rule(&self, rule: &NatRule, handle: u64) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(rule.family), NfNetlinkMsgType::DelRule, NLM_F_ACK as u16);
        let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
        rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, rule.table.as_bytes());
        rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, rule.chain.as_bytes());
        rule_attr.buffer.put_attr(NftRuleAttr::Handle as u16, &handle.to_ne_bytes());
        rule_attr.finish();

        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;
        batch.add(msg)?;
        batch.end()?;
        Ok(())
    }
}

/// NAT rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NatRule {
    pub nat_type: NatType,
    pub family: Family,
    pub table: String,
    pub chain: String,
    pub protocol: Option<Protocol>,
    pub src_addr: Option<IpAddr>,
    pub dst_addr: Option<IpAddr>,
    pub src_port: Option<u16>,
    pub dst_port: Option<u16>,
    pub to_addr: Option<IpAddr>,
    pub to_port: Option<u16>,
    pub in_interface: Option<String>,
    pub out_interface: Option<String>,
    pub flags: NatFlags,
    pub description: Option<String>,
}

/// NAT type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NatType {
    Snat,
    Dnat,
}

/// NAT flags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NatFlags(pub u32);

impl NatFlags {
    pub const RANDOM: NatFlags = NatFlags(0x1);
    pub const FULLY_RANDOM: NatFlags = NatFlags(0x2);
    pub const PERSISTENT: NatFlags = NatFlags(0x4);
    pub const PROTO_RANDOM: NatFlags = NatFlags(0x10);
}

/// Port forward rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortForward {
    pub family: Family,
    pub protocol: Protocol,
    pub dst_addr: IpAddr,
    pub dst_port: u16,
    pub to_addr: IpAddr,
    pub to_port: u16,
    pub in_interface: Option<String>,
    pub description: Option<String>,
}

/// Masquerade rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasqueradeRule {
    pub family: Family,
    pub src_addr: Option<IpAddr>,
    pub out_interface: Option<String>,
    pub to_port: Option<u16>,
    pub flags: NatFlags,
    pub description: Option<String>,
}

/// Redirect rule (local port redirect)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedirectRule {
    pub family: Family,
    pub protocol: Option<Protocol>,
    pub dst_port: u16,
    pub to_port: u16,
    pub in_interface: Option<String>,
    pub flags: NatFlags,
    pub description: Option<String>,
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

fn family_to_nft(family: Family) -> NftFamily {
    match family {
        Family::Ip => NftFamily::Ipv4,
        Family::Ip6 => NftFamily::Ipv6,
        Family::Inet => NftFamily::Inet,
        Family::Arp => NftFamily::Arp,
        Family::Bridge => NftFamily::Bridge,
        Family::Netdev => NftFamily::Netdev,
    }
}