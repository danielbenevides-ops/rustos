//! nftables schema - type-safe representation of nftables objects

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Address family for tables
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Ip,
    Ip6,
    Inet,
    Arp,
    Bridge,
    Netdev,
}

impl fmt::Display for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Family::Ip => write!(f, "ip"),
            Family::Ip6 => write!(f, "ip6"),
            Family::Inet => write!(f, "inet"),
            Family::Arp => write!(f, "arp"),
            Family::Bridge => write!(f, "bridge"),
            Family::Netdev => write!(f, "netdev"),
        }
    }
}

/// Table flags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableFlags(pub u32);

impl TableFlags {
    pub const DORMANT: TableFlags = TableFlags(0x1);
    pub const OWNER: TableFlags = TableFlags(0x2);
}

impl Default for TableFlags {
    fn default() -> Self {
        TableFlags(0)
    }
}

/// Chain type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChainType {
    Filter,
    Route,
    Nat,
}

impl fmt::Display for ChainType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChainType::Filter => write!(f, "filter"),
            ChainType::Route => write!(f, "route"),
            ChainType::Nat => write!(f, "nat"),
        }
    }
}

/// Chain hook (for base chains)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hook {
    Ingress,
    Prerouting,
    Input,
    Forward,
    Output,
    Postrouting,
    Egress,
}

impl fmt::Display for Hook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Hook::Ingress => write!(f, "ingress"),
            Hook::Prerouting => write!(f, "prerouting"),
            Hook::Input => write!(f, "input"),
            Hook::Forward => write!(f, "forward"),
            Hook::Output => write!(f, "output"),
            Hook::Postrouting => write!(f, "postrouting"),
            Hook::Egress => write!(f, "egress"),
        }
    }
}

/// Chain policy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    Accept,
    Drop,
}

impl fmt::Display for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Policy::Accept => write!(f, "accept"),
            Policy::Drop => write!(f, "drop"),
        }
    }
}

/// Default policy for a zone
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultPolicy {
    pub input: Policy,
    pub forward: Policy,
    pub output: Policy,
}

impl Default for DefaultPolicy {
    fn default() -> Self {
        Self {
            input: Policy::Drop,
            forward: Policy::Drop,
            output: Policy::Accept,
        }
    }
}

/// A complete nftables ruleset
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RuleSet {
    pub tables: Vec<Table>,
}

impl RuleSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_table(&mut self, table: Table) {
        self.tables.push(table);
    }

    pub fn find_table(&self, family: Family, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.family == family && t.name == name)
    }

    pub fn find_table_mut(&mut self, family: Family, name: &str) -> Option<&mut Table> {
        self.tables.iter_mut().find(|t| t.family == family && t.name == name)
    }

    /// Generate nftables-compatible output
    pub fn to_nft(&self) -> String {
        let mut out = String::new();
        for table in &self.tables {
            out.push_str(&table.to_nft());
            out.push('\n');
        }
        out
    }
}

/// nftables table
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Table {
    pub family: Family,
    pub name: String,
    pub flags: TableFlags,
    pub chains: Vec<Chain>,
    pub sets: Vec<Set>,
    pub maps: Vec<Map>,
}

impl Table {
    pub fn new(family: Family, name: impl Into<String>) -> Self {
        Self {
            family,
            name: name.into(),
            flags: TableFlags::default(),
            chains: Vec::new(),
            sets: Vec::new(),
            maps: Vec::new(),
        }
    }

    pub fn add_chain(&mut self, chain: Chain) {
        self.chains.push(chain);
    }

    pub fn add_set(&mut self, set: Set) {
        self.sets.push(set);
    }

    pub fn add_map(&mut self, map: Map) {
        self.maps.push(map);
    }

    pub fn find_chain(&self, name: &str) -> Option<&Chain> {
        self.chains.iter().find(|c| c.name == name)
    }

    pub fn find_chain_mut(&mut self, name: &str) -> Option<&mut Chain> {
        self.chains.iter_mut().find(|c| c.name == name)
    }

    pub fn to_nft(&self) -> String {
        let mut out = format!("table {} {} {{\n", self.family, self.name);

        for set in &self.sets {
            out.push_str(&format!("  {}\n", set.to_nft()));
        }
        for map in &self.maps {
            out.push_str(&format!("  {}\n", map.to_nft()));
        }
        for chain in &self.chains {
            out.push_str(&format!("  {}\n", chain.to_nft()));
        }

        out.push_str("}");
        out
    }
}

/// nftables chain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chain {
    pub name: String,
    pub chain_type: Option<ChainType>,
    pub hook: Option<Hook>,
    pub priority: Option<i32>,
    pub policy: Option<Policy>,
    pub rules: Vec<Rule>,
}

impl Chain {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            chain_type: None,
            hook: None,
            priority: None,
            policy: None,
            rules: Vec::new(),
        }
    }

    pub fn base_chain(name: impl Into<String>, chain_type: ChainType, hook: Hook, priority: i32, policy: Policy) -> Self {
        Self {
            name: name.into(),
            chain_type: Some(chain_type),
            hook: Some(hook),
            priority: Some(priority),
            policy: Some(policy),
            rules: Vec::new(),
        }
    }

    pub fn add_rule(&mut self, rule: Rule) {
        self.rules.push(rule);
    }

    pub fn to_nft(&self) -> String {
        let mut out = String::new();

        if let (Some(chain_type), Some(hook), Some(priority), Some(policy)) =
            (self.chain_type, self.hook, self.priority, self.policy)
        {
            out.push_str(&format!(
                "chain {} {{ type {} hook {} priority {}; policy {};",
                self.name, chain_type, hook, priority, policy
            ));
        } else {
            out.push_str(&format!("chain {} {{", self.name));
        }

        for rule in &self.rules {
            out.push_str(&format!("\n    {}", rule.to_nft()));
        }

        out.push_str("\n  }");
        out
    }
}

/// nftables set
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Set {
    pub name: String,
    pub set_type: SetType,
    pub flags: SetFlags,
    pub elements: Vec<SetElement>,
    pub timeout: Option<u64>,
    pub gc_interval: Option<u64>,
    pub size: Option<u32>,
    pub policy: Option<SetPolicy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SetType {
    Ipv4Addr,
    Ipv6Addr,
    EtherAddr,
    InetProto,
    InetService,
    Mark,
    Ifname,
    Ifindex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetFlags(pub u32);

impl SetFlags {
    pub const CONSTANT: SetFlags = SetFlags(0x1);
    pub const INTERVAL: SetFlags = SetFlags(0x2);
    pub const TIMEOUT: SetFlags = SetFlags(0x4);
    pub const GC: SetFlags = SetFlags(0x8);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SetPolicy {
    Performance,
    Memory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetElement {
    pub key: Value,
    pub timeout: Option<u64>,
    pub comment: Option<String>,
}

impl Set {
    pub fn new(name: impl Into<String>, set_type: SetType) -> Self {
        Self {
            name: name.into(),
            set_type,
            flags: SetFlags(0),
            elements: Vec::new(),
            timeout: None,
            gc_interval: None,
            size: None,
            policy: None,
        }
    }

    pub fn add_element(&mut self, element: SetElement) {
        self.elements.push(element);
    }

    pub fn to_nft(&self) -> String {
        let mut flags = Vec::new();
        if self.flags.0 & SetFlags::CONSTANT.0 != 0 { flags.push("constant"); }
        if self.flags.0 & SetFlags::INTERVAL.0 != 0 { flags.push("interval"); }
        if self.flags.0 & SetFlags::TIMEOUT.0 != 0 { flags.push("timeout"); }
        if self.flags.0 & SetFlags::GC.0 != 0 { flags.push("gc"); }

        let mut out = format!("set {} {{ type {};", self.name, self.set_type_str());
        if !flags.is_empty() {
            out.push_str(&format!(" flags {};", flags.join(", ")));
        }
        if let Some(timeout) = self.timeout {
            out.push_str(&format!(" timeout {};", timeout));
        }
        if let Some(gc) = self.gc_interval {
            out.push_str(&format!(" gc-interval {};", gc));
        }
        if let Some(size) = self.size {
            out.push_str(&format!(" size {};", size));
        }
        if let Some(policy) = self.policy {
            out.push_str(&format!(" policy {};", match policy { SetPolicy::Performance => "performance", SetPolicy::Memory => "memory" }));
        }
        if !self.elements.is_empty() {
            out.push_str(" elements = { ");
            for (i, elem) in self.elements.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                out.push_str(&elem.key.to_nft());
                if let Some(t) = elem.timeout {
                    out.push_str(&format!(" timeout {}", t));
                }
                if let Some(c) = &elem.comment {
                    out.push_str(&format!(" comment \"{}\"", c));
                }
            }
            out.push_str(" }");
        }
        out.push_str(" }");
        out
    }

    fn set_type_str(&self) -> &'static str {
        match self.set_type {
            SetType::Ipv4Addr => "ipv4_addr",
            SetType::Ipv6Addr => "ipv6_addr",
            SetType::EtherAddr => "ether_addr",
            SetType::InetProto => "inet_proto",
            SetType::InetService => "inet_service",
            SetType::Mark => "mark",
            SetType::Ifname => "ifname",
            SetType::Ifindex => "ifindex",
        }
    }
}

/// nftables map
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Map {
    pub name: String,
    pub key_type: SetType,
    pub value_type: SetType,
    pub flags: SetFlags,
    pub elements: Vec<MapElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapElement {
    pub key: Value,
    pub value: Value,
}

impl Map {
    pub fn new(name: impl Into<String>, key_type: SetType, value_type: SetType) -> Self {
        Self {
            name: name.into(),
            key_type,
            value_type,
            flags: SetFlags(0),
            elements: Vec::new(),
        }
    }

    pub fn add_element(&mut self, element: MapElement) {
        self.elements.push(element);
    }

    pub fn to_nft(&self) -> String {
        let mut out = format!(
            "map {} {{ type {} : {};",
            self.name,
            self.key_type_str(),
            self.value_type_str()
        );
        if !self.elements.is_empty() {
            out.push_str(" elements = { ");
            for (i, elem) in self.elements.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                out.push_str(&format!("{} : {}", elem.key.to_nft(), elem.value.to_nft()));
            }
            out.push_str(" }");
        }
        out.push_str(" }");
        out
    }

    fn key_type_str(&self) -> &'static str {
        match self.key_type {
            SetType::Ipv4Addr => "ipv4_addr",
            SetType::Ipv6Addr => "ipv6_addr",
            SetType::EtherAddr => "ether_addr",
            SetType::InetProto => "inet_proto",
            SetType::InetService => "inet_service",
            SetType::Mark => "mark",
            SetType::Ifname => "ifname",
            SetType::Ifindex => "ifindex",
        }
    }

    fn value_type_str(&self) -> &'static str {
        self.key_type_str()
    }
}

/// nftables rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub expressions: Vec<Expression>,
    pub comment: Option<String>,
    pub handle: Option<u64>,
    pub index: Option<u64>,
}

impl Rule {
    pub fn new() -> Self {
        Self {
            expressions: Vec::new(),
            comment: None,
            handle: None,
            index: None,
        }
    }

    pub fn add_expr(&mut self, expr: Expression) {
        self.expressions.push(expr);
    }

    pub fn with_comment(mut self, comment: impl Into<String>) -> Self {
        self.comment = Some(comment.into());
        self
    }

    pub fn to_nft(&self) -> String {
        let mut out = String::new();
        for (i, expr) in self.expressions.iter().enumerate() {
            if i > 0 { out.push(' '); }
            out.push_str(&expr.to_nft());
        }
        if let Some(c) = &self.comment {
            out.push_str(&format!(" comment \"{}\"", c));
        }
        out
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self::new()
    }
}

/// nftables expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Expression {
    // Payload expressions
    Payload(PayloadExpr),
    // Meta expressions
    Meta(MetaExpr),
    // Comparison expressions
    Cmp(CmpExpr),
    // Lookup expressions
    Lookup(LookupExpr),
    // Immediate/verdict expressions
    Verdict(VerdictExpr),
    // Counter
    Counter,
    // Limit
    Limit(LimitExpr),
    // Log
    Log(LogExpr),
    // NAT
    Nat(NatExpr),
    // Masquerade
    Masquerade(MasqueradeExpr),
    // Redirect
    Redirect(RedirectExpr),
    // Queue
    Queue(QueueExpr),
    // Reject
    Reject(RejectExpr),
    // Dup
    Dup(DupExpr),
    // Fwd
    Fwd(FwdExpr),
    // Ct (conntrack)
    Ct(CtExpr),
    // Hash
    Hash(HashExpr),
    // Numgen
    Numgen(NumgenExpr),
    // Fib
    Fib(FibExpr),
    // Osf
    Osf(OsfExpr),
    // Xfrm
    Xfrm(XfrmExpr),
    // Socket
    Socket(SocketExpr),
}

impl Expression {
    pub fn to_nft(&self) -> String {
        match self {
            Expression::Payload(p) => p.to_nft(),
            Expression::Meta(m) => m.to_nft(),
            Expression::Cmp(c) => c.to_nft(),
            Expression::Lookup(l) => l.to_nft(),
            Expression::Verdict(v) => v.to_nft(),
            Expression::Counter => "counter".to_string(),
            Expression::Limit(l) => l.to_nft(),
            Expression::Log(l) => l.to_nft(),
            Expression::Nat(n) => n.to_nft(),
            Expression::Masquerade(m) => m.to_nft(),
            Expression::Redirect(r) => r.to_nft(),
            Expression::Queue(q) => q.to_nft(),
            Expression::Reject(r) => r.to_nft(),
            Expression::Dup(d) => d.to_nft(),
            Expression::Fwd(f) => f.to_nft(),
            Expression::Ct(c) => c.to_nft(),
            Expression::Hash(h) => h.to_nft(),
            Expression::Numgen(n) => n.to_nft(),
            Expression::Fib(f) => f.to_nft(),
            Expression::Osf(o) => o.to_nft(),
            Expression::Xfrm(x) => x.to_nft(),
            Expression::Socket(s) => s.to_nft(),
        }
    }
}

/// Payload expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayloadExpr {
    pub protocol: PayloadProtocol,
    pub field: String,
    pub offset: Option<u32>,
    pub len: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PayloadProtocol {
    Ether,
    Vlan,
    Arp,
    Ip,
    Ip6,
    Icmp,
    Icmp6,
    Tcp,
    Udp,
    UdpLite,
    Sctp,
    Dccp,
    Ah,
    Esp,
    Comp,
    UdpTunnel,
    IpTunnel,
    Vxlan,
    Geneve,
}

impl PayloadExpr {
    pub fn to_nft(&self) -> String {
        let mut out = format!("{} {}", self.protocol_str(), self.field);
        if let Some(offset) = self.offset {
            out.push_str(&format!(" @ {}", offset));
        }
        if let Some(len) = self.len {
            out.push_str(&format!(" {}", len));
        }
        out
    }

    fn protocol_str(&self) -> &'static str {
        match self.protocol {
            PayloadProtocol::Ether => "ether",
            PayloadProtocol::Vlan => "vlan",
            PayloadProtocol::Arp => "arp",
            PayloadProtocol::Ip => "ip",
            PayloadProtocol::Ip6 => "ip6",
            PayloadProtocol::Icmp => "icmp",
            PayloadProtocol::Icmp6 => "icmpv6",
            PayloadProtocol::Tcp => "tcp",
            PayloadProtocol::Udp => "udp",
            PayloadProtocol::UdpLite => "udplite",
            PayloadProtocol::Sctp => "sctp",
            PayloadProtocol::Dccp => "dccp",
            PayloadProtocol::Ah => "ah",
            PayloadProtocol::Esp => "esp",
            PayloadProtocol::Comp => "comp",
            PayloadProtocol::UdpTunnel => "udp_tunnel",
            PayloadProtocol::IpTunnel => "ip_tunnel",
            PayloadProtocol::Vxlan => "vxlan",
            PayloadProtocol::Geneve => "geneve",
        }
    }
}

/// Meta expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaExpr {
    pub key: MetaKey,
    pub setter: bool, // true for "meta set"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MetaKey {
    Length,
    Protocol,
    Priority,
    Mark,
    Iif,
    Iifname,
    Iiftype,
    Oif,
    Oifname,
    Oiftype,
    Skuid,
    Skgid,
    Nftrace,
    Rtclassid,
    Ibriport,
    Obriport,
    Pkttype,
    Cpu,
    Iifgroup,
    Oifgroup,
    Cgroup,
    Random,
    Secmark,
    Secctx,
    Nfproto,
    L4proto,
    Sdif,
    Sdifname,
}

impl MetaExpr {
    pub fn to_nft(&self) -> String {
        if self.setter {
            format!("meta set {} {}", self.key_str(), "{...}")
        } else {
            format!("meta {}", self.key_str())
        }
    }

    fn key_str(&self) -> &'static str {
        match self.key {
            MetaKey::Length => "length",
            MetaKey::Protocol => "protocol",
            MetaKey::Priority => "priority",
            MetaKey::Mark => "mark",
            MetaKey::Iif => "iif",
            MetaKey::Iifname => "iifname",
            MetaKey::Iiftype => "iiftype",
            MetaKey::Oif => "oif",
            MetaKey::Oifname => "oifname",
            MetaKey::Oiftype => "oiftype",
            MetaKey::Skuid => "skuid",
            MetaKey::Skgid => "skgid",
            MetaKey::Nftrace => "nftrace",
            MetaKey::Rtclassid => "rtclassid",
            MetaKey::Ibriport => "ibriport",
            MetaKey::Obriport => "obriport",
            MetaKey::Pkttype => "pkttype",
            MetaKey::Cpu => "cpu",
            MetaKey::Iifgroup => "iifgroup",
            MetaKey::Oifgroup => "oifgroup",
            MetaKey::Cgroup => "cgroup",
            MetaKey::Random => "random",
            MetaKey::Secmark => "secmark",
            MetaKey::Secctx => "secctx",
            MetaKey::Nfproto => "nfproto",
            MetaKey::L4proto => "l4proto",
            MetaKey::Sdif => "sdif",
            MetaKey::Sdifname => "sdifname",
        }
    }
}

/// Comparison expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CmpExpr {
    pub op: CmpOp,
    pub left: Value,
    pub right: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CmpOp {
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    Range,
    Flag,
}

impl CmpExpr {
    pub fn to_nft(&self) -> String {
        let op_str = match self.op {
            CmpOp::Eq => "==",
            CmpOp::Neq => "!=",
            CmpOp::Lt => "<",
            CmpOp::Lte => "<=",
            CmpOp::Gt => ">",
            CmpOp::Gte => ">=",
            CmpOp::Range => "!=",
            CmpOp::Flag => "&",
        };
        format!("{} {} {}", self.left.to_nft(), op_str, self.right.to_nft())
    }
}

/// Lookup expression (set/map lookup)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupExpr {
    pub set: String,
    pub key: Value,
    pub inv: bool,
}

impl LookupExpr {
    pub fn to_nft(&self) -> String {
        if self.inv {
            format!("{} != @{}", self.key.to_nft(), self.set)
        } else {
            format!("{} @{}", self.key.to_nft(), self.set)
        }
    }
}

/// Verdict expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictExpr {
    pub verdict: Verdict,
    pub chain: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Accept,
    Drop,
    Queue,
    Continue,
    Return,
    Jump,
    Goto,
}

impl VerdictExpr {
    pub fn to_nft(&self) -> String {
        match self.verdict {
            Verdict::Accept => "accept".to_string(),
            Verdict::Drop => "drop".to_string(),
            Verdict::Queue => "queue".to_string(),
            Verdict::Continue => "continue".to_string(),
            Verdict::Return => "return".to_string(),
            Verdict::Jump => format!("jump {}", self.chain.as_deref().unwrap_or("")),
            Verdict::Goto => format!("goto {}", self.chain.as_deref().unwrap_or("")),
        }
    }
}

/// Limit expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitExpr {
    pub rate: Rate,
    pub burst: Option<u32>,
    pub inv: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rate {
    pub count: u64,
    pub unit: RateUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RateUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
}

impl LimitExpr {
    pub fn to_nft(&self) -> String {
        let mut out = String::new();
        if self.inv { out.push_str("limit rate over "); }
        else { out.push_str("limit rate "); }
        out.push_str(&format!("{}/{}", self.rate.count, self.rate.unit_str()));
        if let Some(burst) = self.burst {
            out.push_str(&format!(" burst {}", burst));
        }
        out
    }

    fn unit_str(&self) -> &'static str {
        match self.rate.unit {
            RateUnit::Second => "second",
            RateUnit::Minute => "minute",
            RateUnit::Hour => "hour",
            RateUnit::Day => "day",
            RateUnit::Week => "week",
        }
    }
}

/// Log expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogExpr {
    pub prefix: Option<String>,
    pub level: Option<LogLevel>,
    pub group: Option<u32>,
    pub snaplen: Option<u32>,
    pub queue_threshold: Option<u32>,
    pub flags: LogFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Emerg,
    Alert,
    Crit,
    Err,
    Warning,
    Notice,
    Info,
    Debug,
    Audit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogFlags(pub u32);

impl LogFlags {
    pub const TCP_SEQUENCE: LogFlags = LogFlags(0x1);
    pub const TCP_OPTIONS: LogFlags = LogFlags(0x2);
    pub const IP_OPTIONS: LogFlags = LogFlags(0x4);
    pub const SKUID: LogFlags = LogFlags(0x8);
    pub const SKGID: LogFlags = LogFlags(0x10);
    pub const NFLOG: LogFlags = LogFlags(0x20);
    pub const UID: LogFlags = LogFlags(0x40);
    pub const MAC: LogFlags = LogFlags(0x80);
    pub const NETLINK: LogFlags = LogFlags(0x100);
}

impl LogExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec!["log".to_string()];
        if let Some(p) = &self.prefix {
            parts.push(format!("prefix \"{}\"", p));
        }
        if let Some(l) = self.level {
            parts.push(format!("level {}", l.level_str()));
        }
        if let Some(g) = self.group {
            parts.push(format!("group {}", g));
        }
        if let Some(s) = self.snaplen {
            parts.push(format!("snaplen {}", s));
        }
        if let Some(q) = self.queue_threshold {
            parts.push(format!("queue-threshold {}", q));
        }
        if self.flags.0 != 0 {
            let mut flags = Vec::new();
            if self.flags.0 & LogFlags::TCP_SEQUENCE.0 != 0 { flags.push("tcp sequence"); }
            if self.flags.0 & LogFlags::TCP_OPTIONS.0 != 0 { flags.push("tcp options"); }
            if self.flags.0 & LogFlags::IP_OPTIONS.0 != 0 { flags.push("ip options"); }
            if self.flags.0 & LogFlags::SKUID.0 != 0 { flags.push("skuid"); }
            if self.flags.0 & LogFlags::SKGID.0 != 0 { flags.push("skgid"); }
            if self.flags.0 & LogFlags::NFLOG.0 != 0 { flags.push("nflog"); }
            if self.flags.0 & LogFlags::UID.0 != 0 { flags.push("uid"); }
            if self.flags.0 & LogFlags::MAC.0 != 0 { flags.push("mac"); }
            if self.flags.0 & LogFlags::NETLINK.0 != 0 { flags.push("netlink"); }
            parts.push(format!("flags {}", flags.join(", ")));
        }
        parts.join(" ")
    }
}

impl LogLevel {
    fn level_str(&self) -> &'static str {
        match self {
            LogLevel::Emerg => "emerg",
            LogLevel::Alert => "alert",
            LogLevel::Crit => "crit",
            LogLevel::Err => "err",
            LogLevel::Warning => "warning",
            LogLevel::Notice => "notice",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
            LogLevel::Audit => "audit",
        }
    }
}

/// NAT expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NatExpr {
    pub nat_type: NatType,
    pub family: Option<Family>,
    pub addr: Option<Value>,
    pub port: Option<Value>,
    pub flags: NatFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NatType {
    Snat,
    Dnat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NatFlags(pub u32);

impl NatFlags {
    pub const RANDOM: NatFlags = NatFlags(0x1);
    pub const FULLY_RANDOM: NatFlags = NatFlags(0x2);
    pub const PERSISTENT: NatFlags = NatFlags(0x4);
    pub const RANDOM_FULLY: NatFlags = NatFlags(0x8);
    pub const PROTO_RANDOM: NatFlags = NatFlags(0x10);
}

impl NatExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec![self.nat_type_str().to_string()];
        if let Some(fam) = &self.family {
            parts.push(fam.to_string());
        }
        if let Some(addr) = &self.addr {
            parts.push(addr.to_nft());
        }
        if let Some(port) = &self.port {
            parts.push(port.to_nft());
        }
        if self.flags.0 != 0 {
            let mut flags = Vec::new();
            if self.flags.0 & NatFlags::RANDOM.0 != 0 { flags.push("random"); }
            if self.flags.0 & NatFlags::FULLY_RANDOM.0 != 0 { flags.push("fully-random"); }
            if self.flags.0 & NatFlags::PERSISTENT.0 != 0 { flags.push("persistent"); }
            if self.flags.0 & NatFlags::RANDOM_FULLY.0 != 0 { flags.push("random-fully"); }
            if self.flags.0 & NatFlags::PROTO_RANDOM.0 != 0 { flags.push("proto-random"); }
            parts.push(format!("flags {}", flags.join(", ")));
        }
        parts.join(" ")
    }

    fn nat_type_str(&self) -> &'static str {
        match self.nat_type {
            NatType::Snat => "snat",
            NatType::Dnat => "dnat",
        }
    }
}

/// Masquerade expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasqueradeExpr {
    pub to_port: Option<Value>,
    pub flags: NatFlags,
    pub family: Option<Family>,
}

impl MasqueradeExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec!["masquerade".to_string()];
        if let Some(fam) = &self.family {
            parts.push(fam.to_string());
        }
        if let Some(port) = &self.to_port {
            parts.push(format!("to {}", port.to_nft()));
        }
        if self.flags.0 != 0 {
            let mut flags = Vec::new();
            if self.flags.0 & NatFlags::RANDOM.0 != 0 { flags.push("random"); }
            if self.flags.0 & NatFlags::FULLY_RANDOM.0 != 0 { flags.push("fully-random"); }
            if self.flags.0 & NatFlags::PERSISTENT.0 != 0 { flags.push("persistent"); }
            parts.push(format!("flags {}", flags.join(", ")));
        }
        parts.join(" ")
    }
}

/// Redirect expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedirectExpr {
    pub to_port: Option<Value>,
    pub flags: NatFlags,
}

impl RedirectExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec!["redirect".to_string()];
        if let Some(port) = &self.to_port {
            parts.push(format!("to {}", port.to_nft()));
        }
        if self.flags.0 != 0 {
            let mut flags = Vec::new();
            if self.flags.0 & NatFlags::RANDOM.0 != 0 { flags.push("random"); }
            if self.flags.0 & NatFlags::FULLY_RANDOM.0 != 0 { flags.push("fully-random"); }
            if self.flags.0 & NatFlags::PERSISTENT.0 != 0 { flags.push("persistent"); }
            parts.push(format!("flags {}", flags.join(", ")));
        }
        parts.join(" ")
    }
}

/// Queue expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueExpr {
    pub num: Option<u16>,
    pub total: Option<u16>,
    pub flags: QueueFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueFlags(pub u16);

impl QueueFlags {
    pub const BYPASS: QueueFlags = QueueFlags(0x1);
    pub const FANOUT: QueueFlags = QueueFlags(0x2);
    pub const CPU_FANOUT: QueueFlags = QueueFlags(0x4);
}

impl QueueExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec!["queue".to_string()];
        if let Some(num) = self.num {
            parts.push(num.to_string());
        }
        if let Some(total) = self.total {
            parts.push(format!("-{}", total));
        }
        if self.flags.0 != 0 {
            let mut flags = Vec::new();
            if self.flags.0 & QueueFlags::BYPASS.0 != 0 { flags.push("bypass"); }
            if self.flags.0 & QueueFlags::FANOUT.0 != 0 { flags.push("fanout"); }
            if self.flags.0 & QueueFlags::CPU_FANOUT.0 != 0 { flags.push("cpu-fanout"); }
            parts.push(format!("flags {}", flags.join(", ")));
        }
        parts.join(" ")
    }
}

/// Reject expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectExpr {
    pub type_: RejectType,
    pub icmp_code: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RejectType {
    IcmpUnreach,
    IcmpAdminProhibited,
    IcmpPortUnreach,
    IcmpNetUnreach,
    IcmpHostUnreach,
    IcmpNetProhibited,
    IcmpHostProhibited,
    TcpReset,
    IcmpXUnreach,
    IcmpXAdminProhibited,
    IcmpXPortUnreach,
    IcmpXNoRoute,
    IcmpXHostUnreach,
    IcmpXAdminProhibitedV6,
}

impl RejectExpr {
    pub fn to_nft(&self) -> String {
        let mut out = format!("reject with {}", self.type_str());
        if let Some(code) = self.icmp_code {
            out.push_str(&format!(" {}", code));
        }
        out
    }

    fn type_str(&self) -> &'static str {
        match self.type_ {
            RejectType::IcmpUnreach => "icmp type unreachable",
            RejectType::IcmpAdminProhibited => "icmp type admin-prohibited",
            RejectType::IcmpPortUnreach => "icmp type port-unreachable",
            RejectType::IcmpNetUnreach => "icmp type net-unreachable",
            RejectType::IcmpHostUnreach => "icmp type host-unreachable",
            RejectType::IcmpNetProhibited => "icmp type net-prohibited",
            RejectType::IcmpHostProhibited => "icmp type host-prohibited",
            RejectType::TcpReset => "tcp reset",
            RejectType::IcmpXUnreach => "icmpx type unreachable",
            RejectType::IcmpXAdminProhibited => "icmpx type admin-prohibited",
            RejectType::IcmpXPortUnreach => "icmpx type port-unreachable",
            RejectType::IcmpXNoRoute => "icmpx type no-route",
            RejectType::IcmpXHostUnreach => "icmpx type host-unreachable",
            RejectType::IcmpXAdminProhibitedV6 => "icmpv6 type admin-prohibited",
        }
    }
}

/// Dup expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DupExpr {
    pub to: Value,
    pub device: Option<Value>,
}

impl DupExpr {
    pub fn to_nft(&self) -> String {
        if let Some(dev) = &self.device {
            format!("dup to {} device {}", self.to.to_nft(), dev.to_nft())
        } else {
            format!("dup to {}", self.to.to_nft())
        }
    }
}

/// Fwd expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FwdExpr {
    pub device: Value,
}

impl FwdExpr {
    pub fn to_nft(&self) -> String {
        format!("fwd to {}", self.device.to_nft())
    }
}

/// Conntrack expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CtExpr {
    pub key: CtKey,
    pub dir: Option<CtDir>,
    pub setter: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CtKey {
    State,
    Direction,
    Status,
    Mark,
    Expiration,
    Helper,
    L3proto,
    Saddr,
    Daddr,
    Protocol,
    ProtoSrc,
    ProtoDst,
    Label,
    Eventmask,
    Timeout,
    Zone,
    Secmark,
    Secctx,
    OriginalSaddr,
    OriginalDaddr,
    ReplySaddr,
    ReplyDaddr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CtDir {
    Original,
    Reply,
}

impl CtExpr {
    pub fn to_nft(&self) -> String {
        if self.setter {
            format!("ct set {} {}", self.key_str(), "{...}")
        } else {
            let mut out = format!("ct {}", self.key_str());
            if let Some(dir) = self.dir {
                out.push_str(&format!(" dir {}", dir.dir_str()));
            }
            out
        }
    }

    fn key_str(&self) -> &'static str {
        match self.key {
            CtKey::State => "state",
            CtKey::Direction => "direction",
            CtKey::Status => "status",
            CtKey::Mark => "mark",
            CtKey::Expiration => "expiration",
            CtKey::Helper => "helper",
            CtKey::L3proto => "l3proto",
            CtKey::Saddr => "saddr",
            CtKey::Daddr => "daddr",
            CtKey::Protocol => "protocol",
            CtKey::ProtoSrc => "proto-src",
            CtKey::ProtoDst => "proto-dst",
            CtKey::Label => "label",
            CtKey::Eventmask => "eventmask",
            CtKey::Timeout => "timeout",
            CtKey::Zone => "zone",
            CtKey::Secmark => "secmark",
            CtKey::Secctx => "secctx",
            CtKey::OriginalSaddr => "original saddr",
            CtKey::OriginalDaddr => "original daddr",
            CtKey::ReplySaddr => "reply saddr",
            CtKey::ReplyDaddr => "reply daddr",
        }
    }
}

impl CtDir {
    fn dir_str(&self) -> &'static str {
        match self {
            CtDir::Original => "original",
            CtDir::Reply => "reply",
        }
    }
}

/// Hash expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HashExpr {
    pub expr: Box<Expression>,
    pub mod_: u32,
    pub offset: u32,
    pub seed: Option<u32>,
    pub type_: HashType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HashType {
    Symmetric,
    Jenkin,
}

impl HashExpr {
    pub fn to_nft(&self) -> String {
        let mut out = format!("hash {} mod {} offset {}", self.expr.to_nft(), self.mod_, self.offset);
        if let Some(seed) = self.seed {
            out.push_str(&format!(" seed {}", seed));
        }
        out.push_str(&format!(" type {}", match self.type_ { HashType::Symmetric => "symmetric", HashType::Jenkin => "jenkin" }));
        out
    }
}

/// Numgen expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NumgenExpr {
    pub type_: NumgenType,
    pub mod_: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumgenType {
    Inc,
    Random,
}

impl NumgenExpr {
    pub fn to_nft(&self) -> String {
        format!("numgen {} mod {} offset {}", self.type_str(), self.mod_, self.offset)
    }

    fn type_str(&self) -> &'static str {
        match self.type_ {
            NumgenType::Inc => "inc",
            NumgenType::Random => "random",
        }
    }
}

/// Fib expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FibExpr {
    pub result: FibResult,
    pub flags: FibFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FibResult {
    Oif,
    Oifname,
    Type,
    Mark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FibFlags(pub u32);

impl FibFlags {
    pub const SADDR: FibFlags = FibFlags(0x1);
    pub const DADDR: FibFlags = FibFlags(0x2);
    pub const MARK: FibFlags = FibFlags(0x4);
    pub const IIF: FibFlags = FibFlags(0x8);
    pub const OIF: FibFlags = FibFlags(0x10);
}

impl FibExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec!["fib".to_string(), self.result_str().to_string()];
        if self.flags.0 != 0 {
            let mut flags = Vec::new();
            if self.flags.0 & FibFlags::SADDR.0 != 0 { flags.push("saddr"); }
            if self.flags.0 & FibFlags::DADDR.0 != 0 { flags.push("daddr"); }
            if self.flags.0 & FibFlags::MARK.0 != 0 { flags.push("mark"); }
            if self.flags.0 & FibFlags::IIF.0 != 0 { flags.push("iif"); }
            if self.flags.0 & FibFlags::OIF.0 != 0 { flags.push("oif"); }
            parts.push(format!("flags {}", flags.join(", ")));
        }
        parts.join(" ")
    }

    fn result_str(&self) -> &'static str {
        match self.result {
            FibResult::Oif => "oif",
            FibResult::Oifname => "oifname",
            FibResult::Type => "type",
            FibResult::Mark => "mark",
        }
    }
}

/// Osf expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsfExpr {
    pub ttl: bool,
    pub version: bool,
}

impl OsfExpr {
    pub fn to_nft(&self) -> String {
        let mut parts = vec!["osf".to_string()];
        if self.ttl { parts.push("ttl".to_string()); }
        if self.version { parts.push("version".to_string()); }
        parts.join(" ")
    }
}

/// Xfrm expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XfrmExpr {
    pub key: XfrmKey,
    pub dir: XfrmDir,
    pub setter: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XfrmKey {
    Spi,
    Daddr,
    Proto,
    Mode,
    Reqid,
    Tunnel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XfrmDir {
    In,
    Out,
}

impl XfrmExpr {
    pub fn to_nft(&self) -> String {
        if self.setter {
            format!("xfrm set {} {} {}", self.key_str(), self.dir_str(), "{...}")
        } else {
            format!("xfrm {} {}", self.key_str(), self.dir_str())
        }
    }

    fn key_str(&self) -> &'static str {
        match self.key {
            XfrmKey::Spi => "spi",
            XfrmKey::Daddr => "daddr",
            XfrmKey::Proto => "proto",
            XfrmKey::Mode => "mode",
            XfrmKey::Reqid => "reqid",
            XfrmKey::Tunnel => "tunnel",
        }
    }

    fn dir_str(&self) -> &'static str {
        match self.dir {
            XfrmDir::In => "in",
            XfrmDir::Out => "out",
        }
    }
}

/// Socket expression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocketExpr {
    pub key: SocketKey,
    pub setter: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SocketKey {
    Transparent,
    Mark,
    Priority,
    Rcvbuf,
    Sndbuf,
}

impl SocketExpr {
    pub fn to_nft(&self) -> String {
        if self.setter {
            format!("socket set {} {}", self.key_str(), "{...}")
        } else {
            format!("socket {}", self.key_str())
        }
    }

    fn key_str(&self) -> &'static str {
        match self.key {
            SocketKey::Transparent => "transparent",
            SocketKey::Mark => "mark",
            SocketKey::Priority => "priority",
            SocketKey::Rcvbuf => "rcvbuf",
            SocketKey::Sndbuf => "sndbuf",
        }
    }
}

/// Values used in expressions
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    String(String),
    Integer(i64),
    Unsigned(u64),
    Boolean(bool),
    IpAddr(std::net::IpAddr),
    IpNetwork(IpNetwork),
    EtherAddr(EtherAddr),
    List(Vec<Value>),
    Range(Box<Value>, Box<Value>),
    SetRef(String),
    MapRef(String),
    Concat(Vec<Value>),
    Verdict(Verdict),
}

impl Value {
    pub fn to_nft(&self) -> String {
        match self {
            Value::String(s) => format!("\"{}\"", s),
            Value::Integer(i) => i.to_string(),
            Value::Unsigned(u) => u.to_string(),
            Value::Boolean(b) => b.to_string(),
            Value::IpAddr(ip) => ip.to_string(),
            Value::IpNetwork(net) => net.to_string(),
            Value::EtherAddr(mac) => mac.to_string(),
            Value::List(items) => {
                let items: Vec<String> = items.iter().map(|v| v.to_nft()).collect();
                format!("{{ {} }}", items.join(", "))
            }
            Value::Range(start, end) => format!("{} - {}", start.to_nft(), end.to_nft()),
            Value::SetRef(name) => format!("@{}", name),
            Value::MapRef(name) => format!("%{}", name),
            Value::Concat(items) => {
                let items: Vec<String> = items.iter().map(|v| v.to_nft()).collect();
                items.join(" . ")
            }
            Value::Verdict(v) => v.to_string(),
        }
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::String(s)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::String(s.to_string())
    }
}

impl From<i64> for Value {
    fn from(i: i64) -> Self {
        Value::Integer(i)
    }
}

impl From<u64> for Value {
    fn from(u: u64) -> Self {
        Value::Unsigned(u)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Boolean(b)
    }
}

impl From<std::net::IpAddr> for Value {
    fn from(ip: std::net::IpAddr) -> Self {
        Value::IpAddr(ip)
    }
}

impl From<std::net::Ipv4Addr> for Value {
    fn from(ip: std::net::Ipv4Addr) -> Self {
        Value::IpAddr(std::net::IpAddr::V4(ip))
    }
}

impl From<std::net::Ipv6Addr> for Value {
    fn from(ip: std::net::Ipv6Addr) -> Self {
        Value::IpAddr(std::net::IpAddr::V6(ip))
    }
}

/// IP network (CIDR)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpNetwork {
    pub addr: std::net::IpAddr,
    pub prefix_len: u8,
}

impl fmt::Display for IpNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix_len)
    }
}

/// Ethernet address
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EtherAddr(pub [u8; 6]);

impl fmt::Display for EtherAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5])
    }
}

/// Statement in a rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Statement {
    Expression(Expression),
    Verdict(VerdictExpr),
    Counter,
    Limit(LimitExpr),
    Log(LogExpr),
    Reject(RejectExpr),
    Nat(NatExpr),
    Masquerade(MasqueradeExpr),
    Redirect(RedirectExpr),
    Queue(QueueExpr),
    Dup(DupExpr),
    Fwd(FwdExpr),
}

impl Statement {
    pub fn to_nft(&self) -> String {
        match self {
            Statement::Expression(e) => e.to_nft(),
            Statement::Verdict(v) => v.to_nft(),
            Statement::Counter => "counter".to_string(),
            Statement::Limit(l) => l.to_nft(),
            Statement::Log(l) => l.to_nft(),
            Statement::Reject(r) => r.to_nft(),
            Statement::Nat(n) => n.to_nft(),
            Statement::Masquerade(m) => m.to_nft(),
            Statement::Redirect(r) => r.to_nft(),
            Statement::Queue(q) => q.to_nft(),
            Statement::Dup(d) => d.to_nft(),
            Statement::Fwd(f) => f.to_nft(),
        }
    }
}