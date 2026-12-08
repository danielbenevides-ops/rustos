//! Ruleset management - high-level API for building and applying nftables rulesets

use std::collections::HashMap;
use std::sync::Arc;
use crate::{Error, Result};
use crate::schema::*;
use crate::netlink::{NetlinkConn, NlMessage, NftFamily, NfNetlinkMsgType, NftAttr, NftTableAttr, NftChainAttr, NftRuleAttr, NftExprAttr, Batch};

/// Ruleset builder and manager
pub struct RulesetManager {
    conn: Arc<NetlinkConn>,
    ruleset: RuleSet,
    pending_changes: Vec<PendingChange>,
}

#[derive(Debug, Clone)]
enum PendingChange {
    AddTable(Table),
    DeleteTable(Family, String),
    AddChain(Family, String, Chain),
    DeleteChain(Family, String, String),
    AddRule(Family, String, String, Rule),
    DeleteRule(Family, String, String, u64),
    AddSet(Family, String, Set),
    DeleteSet(Family, String, String),
    AddSetElements(Family, String, String, Vec<SetElement>),
    DeleteSetElements(Family, String, String, Vec<Value>),
}

impl RulesetManager {
    /// Create a new ruleset manager
    pub fn new(conn: Arc<NetlinkConn>) -> Self {
        Self {
            conn,
            ruleset: RuleSet::new(),
            pending_changes: Vec::new(),
        }
    }

    /// Get the current ruleset
    pub fn ruleset(&self) -> &RuleSet {
        &self.ruleset
    }

    /// Get mutable ruleset
    pub fn ruleset_mut(&mut self) -> &mut RuleSet {
        &mut self.ruleset
    }

    /// Add a table to the ruleset
    pub fn add_table(&mut self, table: Table) {
        self.ruleset.add_table(table.clone());
        self.pending_changes.push(PendingChange::AddTable(table));
    }

    /// Delete a table
    pub fn delete_table(&mut self, family: Family, name: &str) {
        self.ruleset.tables.retain(|t| !(t.family == family && t.name == name));
        self.pending_changes.push(PendingChange::DeleteTable(family, name.to_string()));
    }

    /// Add a chain to a table
    pub fn add_chain(&mut self, family: Family, table_name: &str, chain: Chain) -> Result<()> {
        if let Some(table) = self.ruleset.find_table_mut(family, table_name) {
            table.add_chain(chain.clone());
            self.pending_changes.push(PendingChange::AddChain(family, table_name.to_string(), chain));
            Ok(())
        } else {
            Err(Error::NotFound(format!("Table {}/{}", family, table_name)))
        }
    }

    /// Delete a chain
    pub fn delete_chain(&mut self, family: Family, table_name: &str, chain_name: &str) -> Result<()> {
        if let Some(table) = self.ruleset.find_table_mut(family, table_name) {
            table.chains.retain(|c| c.name != chain_name);
            self.pending_changes.push(PendingChange::DeleteChain(family, table_name.to_string(), chain_name.to_string()));
            Ok(())
        } else {
            Err(Error::NotFound(format!("Table {}/{}", family, table_name)))
        }
    }

    /// Add a rule to a chain
    pub fn add_rule(&mut self, family: Family, table_name: &str, chain_name: &str, rule: Rule) -> Result<()> {
        if let Some(table) = self.ruleset.find_table_mut(family, table_name) {
            if let Some(chain) = table.find_chain_mut(chain_name) {
                chain.add_rule(rule.clone());
                self.pending_changes.push(PendingChange::AddRule(family, table_name.to_string(), chain_name.to_string(), rule));
                Ok(())
            } else {
                Err(Error::NotFound(format!("Chain {}", chain_name)))
            }
        } else {
            Err(Error::NotFound(format!("Table {}/{}", family, table_name)))
        }
    }

    /// Delete a rule by handle
    pub fn delete_rule(&mut self, family: Family, table_name: &str, chain_name: &str, handle: u64) -> Result<()> {
        if let Some(table) = self.ruleset.find_table_mut(family, table_name) {
            if let Some(chain) = table.find_chain_mut(chain_name) {
                chain.rules.retain(|r| r.handle != Some(handle));
                self.pending_changes.push(PendingChange::DeleteRule(family, table_name.to_string(), chain_name.to_string(), handle));
                Ok(())
            } else {
                Err(Error::NotFound(format!("Chain {}", chain_name)))
            }
        } else {
            Err(Error::NotFound(format!("Table {}/{}", family, table_name)))
        }
    }

    /// Add a set to a table
    pub fn add_set(&mut self, family: Family, table_name: &str, set: Set) -> Result<()> {
        if let Some(table) = self.ruleset.find_table_mut(family, table_name) {
            table.add_set(set.clone());
            self.pending_changes.push(PendingChange::AddSet(family, table_name.to_string(), set));
            Ok(())
        } else {
            Err(Error::NotFound(format!("Table {}/{}", family, table_name)))
        }
    }

    /// Apply all pending changes atomically using a batch
    pub fn commit(&mut self) -> Result<()> {
        if self.pending_changes.is_empty() {
            return Ok(());
        }

        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;

        for change in &self.pending_changes {
            self.apply_change(&mut batch, change)?;
        }

        batch.end()?;
        self.pending_changes.clear();
        Ok(())
    }

    fn apply_change(&self, batch: &mut Batch, change: &PendingChange) -> Result<()> {
        match change {
            PendingChange::AddTable(table) => self.send_add_table(batch, table),
            PendingChange::DeleteTable(family, name) => self.send_delete_table(batch, *family, name),
            PendingChange::AddChain(family, table, chain) => self.send_add_chain(batch, *family, table, chain),
            PendingChange::DeleteChain(family, table, chain) => self.send_delete_chain(batch, *family, table, chain),
            PendingChange::AddRule(family, table, chain, rule) => self.send_add_rule(batch, *family, table, chain, rule),
            PendingChange::DeleteRule(family, table, chain, handle) => self.send_delete_rule(batch, *family, table, chain, *handle),
            PendingChange::AddSet(family, table, set) => self.send_add_set(batch, *family, table, set),
            PendingChange::DeleteSet(family, table, name) => self.send_delete_set(batch, *family, table, name),
            PendingChange::AddSetElements(family, table, set, elements) => self.send_add_set_elements(batch, *family, table, set, elements),
            PendingChange::DeleteSetElements(family, table, set, elements) => self.send_delete_set_elements(batch, *family, table, set, elements),
        }
    }

    fn send_add_table(&self, batch: &mut Batch, table: &Table) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(table.family), NfNetlinkMsgType::NewTable, NLM_F_CREATE as u16 | NLM_F_EXCL as u16 | NLM_F_ACK as u16);
        let mut table_attr = msg.nest_start(NftAttr::Table as u16);
        table_attr.buffer.put_attr(NftTableAttr::Name as u16, table.name.as_bytes());
        table_attr.buffer.put_attr(NftTableAttr::Family as u16, &(table.family as u32).to_ne_bytes());
        table_attr.buffer.put_attr(NftTableAttr::Flags as u16, &table.flags.0.to_ne_bytes());
        table_attr.finish();
        batch.add(msg)
    }

    fn send_delete_table(&self, batch: &mut Batch, family: Family, name: &str) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::DelTable, NLM_F_ACK as u16);
        let mut table_attr = msg.nest_start(NftAttr::Table as u16);
        table_attr.buffer.put_attr(NftTableAttr::Name as u16, name.as_bytes());
        table_attr.buffer.put_attr(NftTableAttr::Family as u16, &(family as u32).to_ne_bytes());
        table_attr.finish();
        batch.add(msg)
    }

    fn send_add_chain(&self, batch: &mut Batch, family: Family, table_name: &str, chain: &Chain) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::NewChain, NLM_F_CREATE as u16 | NLM_F_EXCL as u16 | NLM_F_ACK as u16);
        let mut chain_attr = msg.nest_start(NftAttr::Chain as u16);
        chain_attr.buffer.put_attr(NftChainAttr::Table as u16, table_name.as_bytes());
        chain_attr.buffer.put_attr(NftChainAttr::Name as u16, chain.name.as_bytes());
        if let Some(ct) = chain.chain_type {
            chain_attr.buffer.put_attr(NftChainAttr::Type as u16, ct.to_string().as_bytes());
        }
        if let Some(hook) = chain.hook {
            chain_attr.buffer.put_attr(NftChainAttr::Hooknum as u16, &(hook as u32).to_ne_bytes());
        }
        if let Some(prio) = chain.priority {
            chain_attr.buffer.put_attr(NftChainAttr::Prio as u16, &prio.to_ne_bytes());
        }
        if let Some(policy) = chain.policy {
            chain_attr.buffer.put_attr(NftChainAttr::Policy as u16, &(policy as u32).to_ne_bytes());
        }
        chain_attr.finish();
        batch.add(msg)
    }

    fn send_delete_chain(&self, batch: &mut Batch, family: Family, table_name: &str, chain_name: &str) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::DelChain, NLM_F_ACK as u16);
        let mut chain_attr = msg.nest_start(NftAttr::Chain as u16);
        chain_attr.buffer.put_attr(NftChainAttr::Table as u16, table_name.as_bytes());
        chain_attr.buffer.put_attr(NftChainAttr::Name as u16, chain_name.as_bytes());
        chain_attr.finish();
        batch.add(msg)
    }

    fn send_add_rule(&self, batch: &mut Batch, family: Family, table_name: &str, chain_name: &str, rule: &Rule) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::NewRule, NLM_F_CREATE as u16 | NLM_F_APPEND as u16 | NLM_F_ACK as u16);
        let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
        rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, table_name.as_bytes());
        rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, chain_name.as_bytes());
        if !rule.expressions.is_empty() {
            let mut expr_attr = rule_attr.buffer.nest_start(NftRuleAttr::Expr as u16);
            for expr in &rule.expressions {
                self.encode_expression(expr_attr.buffer, expr)?;
            }
            expr_attr.finish();
        }
        rule_attr.finish();
        batch.add(msg)
    }

    fn send_delete_rule(&self, batch: &mut Batch, family: Family, table_name: &str, chain_name: &str, handle: u64) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::DelRule, NLM_F_ACK as u16);
        let mut rule_attr = msg.nest_start(NftAttr::Rule as u16);
        rule_attr.buffer.put_attr(NftRuleAttr::Table as u16, table_name.as_bytes());
        rule_attr.buffer.put_attr(NftRuleAttr::Chain as u16, chain_name.as_bytes());
        rule_attr.buffer.put_attr(NftRuleAttr::Handle as u16, &handle.to_ne_bytes());
        rule_attr.finish();
        batch.add(msg)
    }

    fn send_add_set(&self, batch: &mut Batch, family: Family, table_name: &str, set: &Set) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::NewSet, NLM_F_CREATE as u16 | NLM_F_EXCL as u16 | NLM_F_ACK as u16);
        let mut set_attr = msg.nest_start(NftAttr::Set as u16);
        set_attr.buffer.put_attr(NftTableAttr::Name as u16, table_name.as_bytes());
        set_attr.buffer.put_attr(NftTableAttr::Name as u16, set.name.as_bytes());
        // Set attributes would go here
        set_attr.finish();
        batch.add(msg)
    }

    fn send_delete_set(&self, batch: &mut Batch, family: Family, table_name: &str, set_name: &str) -> Result<()> {
        let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::DelSet, NLM_F_ACK as u16);
        let mut set_attr = msg.nest_start(NftAttr::Set as u16);
        set_attr.buffer.put_attr(NftTableAttr::Name as u16, table_name.as_bytes());
        set_attr.buffer.put_attr(NftTableAttr::Name as u16, set_name.as_bytes());
        set_attr.finish();
        batch.add(msg)
    }

    fn send_add_set_elements(&self, _batch: &mut Batch, _family: Family, _table: &str, _set: &str, _elements: &[SetElement]) -> Result<()> {
        // Implementation for adding set elements
        Ok(())
    }

    fn send_delete_set_elements(&self, _batch: &mut Batch, _family: Family, _table: &str, _set: &str, _elements: &[Value]) -> Result<()> {
        // Implementation for deleting set elements
        Ok(())
    }

    fn encode_expression(&self, msg: &mut NlMessage, expr: &Expression) -> Result<()> {
        let mut expr_nest = msg.nest_start(NftExprAttr::Name as u16);
        match expr {
            Expression::Verdict(v) => {
                expr_nest.buffer.put_attr(NftExprAttr::Name as u16, b"verdict");
                let mut data = expr_nest.buffer.nest_start(NftExprAttr::Data as u16);
                data.buffer.put_attr(0, &(v.verdict as u32).to_ne_bytes());
                if let Some(chain) = &v.chain {
                    data.buffer.put_attr(1, chain.as_bytes());
                }
                data.finish();
            }
            Expression::Counter => {
                expr_nest.buffer.put_attr(NftExprAttr::Name as u16, b"counter");
            }
            Expression::Payload(p) => {
                expr_nest.buffer.put_attr(NftExprAttr::Name as u16, b"payload");
                let mut data = expr_nest.buffer.nest_start(NftExprAttr::Data as u16);
                data.buffer.put_attr(0, p.protocol.to_string().as_bytes());
                data.buffer.put_attr(1, p.field.as_bytes());
                if let Some(offset) = p.offset {
                    data.buffer.put_attr(2, &offset.to_ne_bytes());
                }
                if let Some(len) = p.len {
                    data.buffer.put_attr(3, &len.to_ne_bytes());
                }
                data.finish();
            }
            Expression::Cmp(c) => {
                expr_nest.buffer.put_attr(NftExprAttr::Name as u16, b"cmp");
                let mut data = expr_nest.buffer.nest_start(NftExprAttr::Data as u16);
                data.buffer.put_attr(0, &(c.op as u32).to_ne_bytes());
                // left and right values would be encoded here
                data.finish();
            }
            Expression::Lookup(l) => {
                expr_nest.buffer.put_attr(NftExprAttr::Name as u16, b"lookup");
                let mut data = expr_nest.buffer.nest_start(NftExprAttr::Data as u16);
                data.buffer.put_attr(0, l.set.as_bytes());
                data.buffer.put_attr(1, &(l.inv as u32).to_ne_bytes());
                data.finish();
            }
            _ => {
                // Other expressions
            }
        }
        expr_nest.finish();
        Ok(())
    }

    /// Flush all rules from a table
    pub fn flush_table(&mut self, family: Family, table_name: &str) -> Result<()> {
        let mut batch = Batch::new(self.conn.clone());
        batch.begin()?;

        // Delete all chains (which deletes rules)
        if let Some(table) = self.ruleset.find_table(family, table_name) {
            for chain in &table.chains {
                let mut msg = NlMessage::new(family_to_nft(family), NfNetlinkMsgType::DelChain, NLM_F_ACK as u16);
                let mut chain_attr = msg.nest_start(NftAttr::Chain as u16);
                chain_attr.buffer.put_attr(NftChainAttr::Table as u16, table_name.as_bytes());
                chain_attr.buffer.put_attr(NftChainAttr::Name as u16, chain.name.as_bytes());
                chain_attr.finish();
                batch.add(msg)?;
            }
        }

        batch.end()?;
        // Recreate base chains
        self.recreate_base_chains(family, table_name)?;
        Ok(())
    }

    fn recreate_base_chains(&mut self, family: Family, table_name: &str) -> Result<()> {
        // Recreate standard chains based on family
        if let Some(table) = self.ruleset.find_table_mut(family, table_name) {
            let chains = match family {
                Family::Inet | Family::Ip | Family::Ip6 => vec![
                    Chain::base_chain("input", ChainType::Filter, Hook::Input, 0, Policy::Drop),
                    Chain::base_chain("forward", ChainType::Filter, Hook::Forward, 0, Policy::Drop),
                    Chain::base_chain("output", ChainType::Filter, Hook::Output, 0, Policy::Accept),
                ],
                Family::Netdev => vec![
                    Chain::base_chain("ingress", ChainType::Filter, Hook::Ingress, 0, Policy::Accept),
                ],
                _ => vec![],
            };
            for chain in chains {
                table.add_chain(chain);
            }
        }
        Ok(())
    }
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

/// High-level firewall configuration builder
pub struct FirewallBuilder {
    ruleset: RuleSet,
}

impl FirewallBuilder {
    pub fn new() -> Self {
        Self {
            ruleset: RuleSet::new(),
        }
    }

    /// Create a standard desktop firewall
    pub fn desktop() -> Self {
        let mut builder = Self::new();
        builder.setup_desktop();
        builder
    }

    /// Create a standard server firewall
    pub fn server() -> Self {
        let mut builder = Self::new();
        builder.setup_server();
        builder
    }

    /// Create a minimal firewall (only allow established/related)
    pub fn minimal() -> Self {
        let mut builder = Self::new();
        builder.setup_minimal();
        builder
    }

    fn setup_desktop(&mut self) {
        // IPv4/IPv6 dual-stack table
        let mut table = Table::new(Family::Inet, "filter");

        // Input chain
        let mut input = Chain::base_chain("input", ChainType::Filter, Hook::Input, 0, Policy::Drop);
        // Allow loopback
        input.add_rule(Rule::new()
            .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Iifname, setter: false }))
            .add_expr(Expression::Cmp(CmpExpr {
                op: CmpOp::Eq,
                left: Value::String("lo".to_string()),
                right: Value::String("lo".to_string()),
            }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow loopback"));
        // Allow established/related
        input.add_rule(Rule::new()
            .add_expr(Expression::Ct(CtExpr { key: CtKey::State, dir: None, setter: false }))
            .add_expr(Expression::Cmp(CmpExpr {
                op: CmpOp::Eq,
                left: Value::String("established,related".to_string()),
                right: Value::String("established,related".to_string()),
            }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow established/related"));
        // Allow ICMP
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip, field: "protocol".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(1), right: Value::Unsigned(1) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow IPv4 ICMP"));
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip6, field: "nexthdr".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(58), right: Value::Unsigned(58) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow IPv6 ICMPv6"));
        // Allow DHCP client
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Udp, field: "dport".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(68), right: Value::Unsigned(68) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow DHCP client"));
        // Allow mDNS
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Udp, field: "dport".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(5353), right: Value::Unsigned(5353) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow mDNS"));
        table.add_chain(input);

        // Forward chain
        let forward = Chain::base_chain("forward", ChainType::Filter, Hook::Forward, 0, Policy::Drop);
        table.add_chain(forward);

        // Output chain
        let output = Chain::base_chain("output", ChainType::Filter, Hook::Output, 0, Policy::Accept);
        table.add_chain(output);

        self.ruleset.add_table(table);
    }

    fn setup_server(&mut self) {
        let mut table = Table::new(Family::Inet, "filter");

        let mut input = Chain::base_chain("input", ChainType::Filter, Hook::Input, 0, Policy::Drop);
        input.add_rule(Rule::new()
            .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Iifname, setter: false }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String("lo".to_string()), right: Value::String("lo".to_string()) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow loopback"));
        input.add_rule(Rule::new()
            .add_expr(Expression::Ct(CtExpr { key: CtKey::State, dir: None, setter: false }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String("established,related".to_string()), right: Value::String("established,related".to_string()) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow established/related"));
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip, field: "protocol".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(1), right: Value::Unsigned(1) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow IPv4 ICMP"));
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Ip6, field: "nexthdr".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(58), right: Value::Unsigned(58) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow IPv6 ICMPv6"));
        // SSH
        input.add_rule(Rule::new()
            .add_expr(Expression::Payload(PayloadExpr { protocol: PayloadProtocol::Tcp, field: "dport".to_string(), offset: None, len: None }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::Unsigned(22), right: Value::Unsigned(22) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow SSH"));
        table.add_chain(input);

        let forward = Chain::base_chain("forward", ChainType::Filter, Hook::Forward, 0, Policy::Drop);
        table.add_chain(forward);

        let output = Chain::base_chain("output", ChainType::Filter, Hook::Output, 0, Policy::Accept);
        table.add_chain(output);

        self.ruleset.add_table(table);
    }

    fn setup_minimal(&mut self) {
        let mut table = Table::new(Family::Inet, "filter");

        let mut input = Chain::base_chain("input", ChainType::Filter, Hook::Input, 0, Policy::Drop);
        input.add_rule(Rule::new()
            .add_expr(Expression::Meta(MetaExpr { key: MetaKey::Iifname, setter: false }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String("lo".to_string()), right: Value::String("lo".to_string()) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow loopback"));
        input.add_rule(Rule::new()
            .add_expr(Expression::Ct(CtExpr { key: CtKey::State, dir: None, setter: false }))
            .add_expr(Expression::Cmp(CmpExpr { op: CmpOp::Eq, left: Value::String("established,related".to_string()), right: Value::String("established,related".to_string()) }))
            .add_expr(Expression::Verdict(VerdictExpr { verdict: Verdict::Accept, chain: None }))
            .with_comment("Allow established/related"));
        table.add_chain(input);

        let forward = Chain::base_chain("forward", ChainType::Filter, Hook::Forward, 0, Policy::Drop);
        table.add_chain(forward);

        let output = Chain::base_chain("output", ChainType::Filter, Hook::Output, 0, Policy::Accept);
        table.add_chain(output);

        self.ruleset.add_table(table);
    }

    /// Build the ruleset
    pub fn build(self) -> RuleSet {
        self.ruleset
    }
}

impl Default for FirewallBuilder {
    fn default() -> Self {
        Self::new()
    }
}