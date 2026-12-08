//! Configuration types for systemd-networkd compatible daemon

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use ipnet::{IpNet, Ipv4Net, Ipv6Net};

/// Main networkd configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkdConfig {
    pub links: HashMap<String, LinkConfig>,
    pub netdevs: HashMap<String, NetdevConfig>,
    pub networks: HashMap<String, NetworkConfig>,
    pub global: GlobalConfig,
}

/// Global configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalConfig {
    pub manage_foreign_routes: bool,
    pub manage_foreign_addresses: bool,
    pub configure_without_carrier: bool,
    pub ignore_carrier_loss: bool,
    pub keep_configuration: bool,
    pub llmnr: bool,
    pub mdns: bool,
    pub dnssec: DnsSecMode,
    pub dns_over_tls: DnsOverTlsMode,
    pub fallback_dns: Vec<IpAddr>,
    pub fallback_domains: Vec<String>,
    pub runtime_directory: PathBuf,
    pub state_directory: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsSecMode {
    Off,
    AllowDowngrade,
    Require,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsOverTlsMode {
    No,
    Yes,
    Opportunistic,
}

/// .link file configuration - udev link configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LinkConfig {
    #[serde(flatten)]
    pub match_: LinkMatch,
    pub link: LinkSection,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LinkMatch {
    pub mac_address: Option<String>,
    pub mac_address_policy: Option<MacAddressPolicy>,
    pub driver: Option<String>,
    pub type_: Option<String>,
    pub name: Option<String>,
    pub host: Option<String>,
    pub virtualization: Option<String>,
    pub kernel_command_line: Option<String>,
    pub architecture: Option<String>,
    pub pci_id: Option<String>,
    pub usb_id: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MacAddressPolicy {
    Persistent,
    Random,
    None,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LinkSection {
    pub description: Option<String>,
    pub mac_address: Option<String>,
    pub mac_address_policy: Option<MacAddressPolicy>,
    pub mtu: Option<u32>,
    pub bits_per_second: Option<u64>,
    pub duplex: Option<Duplex>,
    pub auto_negotiation: Option<bool>,
    pub wake_on_lan: Option<WakeOnLan>,
    pub alias: Option<String>,
    pub name_policy: Vec<NamePolicy>,
    pub alternative_names_policy: Vec<NamePolicy>,
    pub name: Option<String>,
    pub vlan_id: Option<u16>,
    pub vlan_protocol: Option<String>,
    pub vlan_flags: VlanFlags,
    pub sr_iov_vfs: Option<u32>,
    pub sr_iov_vf_mac_addresses: Vec<String>,
    pub sr_iov_vf_vlans: Vec<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Duplex {
    Half,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WakeOnLan {
    Phy,
    Magic,
    Disable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NamePolicy {
    Kernel,
    Database,
    Onboard,
    Slot,
    Path,
    Mac,
    Driver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VlanFlags(pub u16);

impl VlanFlags {
    pub const REORDER_HDR: VlanFlags = VlanFlags(0x1);
    pub const GVRP: VlanFlags = VlanFlags(0x2);
    pub const LOOSE_BINDING: VlanFlags = VlanFlags(0x4);
    pub const MVRP: VlanFlags = VlanFlags(0x8);
}

impl Default for VlanFlags {
    fn default() -> Self {
        VlanFlags(0)
    }
}

/// .netdev file configuration - virtual device creation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetdevConfig {
    #[serde(flatten)]
    pub match_: NetdevMatch,
    pub netdev: NetdevSection,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetdevMatch {
    pub host: Option<String>,
    pub virtualization: Option<String>,
    pub kernel_command_line: Option<String>,
    pub architecture: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum NetdevSection {
    Bridge(BridgeNetdev),
    Bond(BondNetdev),
    Vlan(VlanNetdev),
    Vxlan(VxlanNetdev),
    Gre(GreNetdev),
    IpIp(IpIpNetdev),
    Sit(SitNetdev),
    Vrf(VrfNetdev),
    Macvlan(MacvlanNetdev),
    Veth(VethNetdev),
    Macsec(MacsecNetdev),
    WireGuard(WireGuardNetdev),
    Tunnel(TunnelNetdev),
    Tap(TapNetdev),
    Dummy(DummyNetdev),
    #[serde(other)]
    Other(OtherNetdev),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BridgeNetdev {
    pub name: Option<String>,
    pub mac_address: Option<String>,
    pub stp: Option<bool>,
    pub forward_delay: Option<u16>,
    pub hello_time: Option<u16>,
    pub max_age: Option<u16>,
    pub ageing_time: Option<u32>,
    pub priority: Option<u16>,
    pub group_fwd_mask: Option<u16>,
    pub multicast_snooping: Option<bool>,
    pub vlan_filtering: Option<bool>,
    pub vlan_default_pvid: Option<u16>,
    pub vlan_protocol: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BondNetdev {
    pub name: Option<String>,
    pub mode: Option<BondMode>,
    pub primary: Option<String>,
    pub primary_reselect: Option<BondPrimaryReselect>,
    pub miimon: Option<u32>,
    pub updelay: Option<u32>,
    pub downdelay: Option<u32>,
    pub use_carrier: Option<bool>,
    pub arp_interval: Option<u32>,
    pub arp_ip_targets: Vec<Ipv4Addr>,
    pub arp_validate: Option<BondArpValidate>,
    pub fail_over_mac: Option<BondFailOverMac>,
    pub xmit_hash_policy: Option<BondXmitHashPolicy>,
    pub resend_igmp: Option<u32>,
    pub num_peer_notif: Option<u32>,
    pub all_slaves_active: Option<bool>,
    pub min_links: Option<u32>,
    pub lp_interval: Option<u32>,
    pub packets_per_slave: Option<u32>,
    pub lacp_rate: Option<BondLacpRate>,
    pub ad_select: Option<BondAdSelect>,
    pub tlb_dynamic_lb: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondMode {
    BalanceRr,
    ActiveBackup,
    BalanceXor,
    Broadcast,
    EightZeroTwoThreeAd,
    BalanceTlb,
    BalanceAlb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondPrimaryReselect {
    Always,
    Better,
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondArpValidate {
    None,
    Active,
    Backup,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondFailOverMac {
    None,
    Active,
    Follow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondXmitHashPolicy {
    Layer2,
    Layer23,
    Layer34,
    Encap23,
    Encap34,
    VlanSrcmac,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondLacpRate {
    Slow,
    Fast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BondAdSelect {
    Stable,
    Bandwidth,
    Count,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VlanNetdev {
    pub name: Option<String>,
    pub id: u16,
    pub link: String,
    pub protocol: Option<String>,
    pub flags: VlanFlags,
    pub ingress_priority_map: Vec<(u32, u32)>,
    pub egress_priority_map: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VxlanNetdev {
    pub name: Option<String>,
    pub id: u32,
    pub local: Option<IpAddr>,
    pub remote: Option<IpAddr>,
    pub dev: Option<String>,
    pub src_port: Option<u16>,
    pub dst_port: Option<u16>,
    pub ttl: Option<u8>,
    pub tos: Option<u8>,
    pub learning: Option<bool>,
    pub proxy: Option<bool>,
    pub rsc: Option<bool>,
    pub l2miss: Option<bool>,
    pub l3miss: Option<bool>,
    pub ageing: Option<u32>,
    pub limit: Option<u32>,
    pub gbp: Option<bool>,
    pub remote_csum_tx: Option<bool>,
    pub remote_csum_rx: Option<bool>,
    pub udp_zero_csum_tx: Option<bool>,
    pub udp_zero_csum_rx: Option<bool>,
    pub remcsum_tx: Option<bool>,
    pub remcsum_rx: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GreNetdev {
    pub name: Option<String>,
    pub local: Option<IpAddr>,
    pub remote: Option<IpAddr>,
    pub dev: Option<String>,
    pub ttl: Option<u8>,
    pub tos: Option<u8>,
    pub key: Option<u32>,
    pub ikey: Option<u32>,
    pub okey: Option<u32>,
    pub seq: Option<bool>,
    pub csum: Option<bool>,
    pub icsum: Option<bool>,
    pub ocsum: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IpIpNetdev {
    pub name: Option<String>,
    pub local: Option<IpAddr>,
    pub remote: Option<IpAddr>,
    pub dev: Option<String>,
    pub ttl: Option<u8>,
    pub tos: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SitNetdev {
    pub name: Option<String>,
    pub local: Option<IpAddr>,
    pub remote: Option<IpAddr>,
    pub dev: Option<String>,
    pub ttl: Option<u8>,
    pub tos: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VrfNetdev {
    pub name: Option<String>,
    pub table: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacvlanNetdev {
    pub name: Option<String>,
    pub link: String,
    pub mode: Option<MacvlanMode>,
    pub mac_address: Option<String>,
    pub flags: MacvlanFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MacvlanMode {
    Private,
    Vepa,
    Bridge,
    Passthru,
    Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacvlanFlags(pub u16);

impl MacvlanFlags {
    pub const NO_PROMISC: MacvlanFlags = MacvlanFlags(0x1);
}

impl Default for MacvlanFlags {
    fn default() -> Self {
        MacvlanFlags(0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VethNetdev {
    pub name: Option<String>,
    pub peer_name: Option<String>,
    pub peer_mac_address: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacsecNetdev {
    pub name: Option<String>,
    pub link: String,
    pub cipher_suite: Option<String>,
    pub icv_length: Option<u8>,
    pub window: Option<u32>,
    pub encoding_sa: Option<u8>,
    pub encrypt: Option<bool>,
    pub send_sci: Option<bool>,
    pub end_station: Option<bool>,
    pub scb: Option<bool>,
    pub protect_frames: Option<bool>,
    pub replay_protect: Option<bool>,
    pub validation: Option<MacsecValidation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MacsecValidation {
    Strict,
    Check,
    Disabled,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WireGuardNetdev {
    pub name: Option<String>,
    pub private_key: String,
    pub listen_port: Option<u16>,
    pub fwmark: Option<u32>,
    pub peers: Vec<WireGuardPeerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireGuardPeerConfig {
    pub public_key: String,
    pub preshared_key: Option<String>,
    pub endpoint: Option<String>,
    pub allowed_ips: Vec<IpNet>,
    pub keepalive: Option<u16>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TunnelNetdev {
    pub name: Option<String>,
    pub local: Option<IpAddr>,
    pub remote: Option<IpAddr>,
    pub dev: Option<String>,
    pub ttl: Option<u8>,
    pub tos: Option<u8>,
    pub mode: Option<TunnelMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TunnelMode {
    IpIp,
    Gre,
    Sit,
    Vti,
    Ip6Gretap,
    Ip6Tnl,
    Vxlan,
    Geneve,
    Erg,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TapNetdev {
    pub name: Option<String>,
    pub owner: Option<u32>,
    pub group: Option<u32>,
    pub multi_queue: Option<bool>,
    pub no_pi: Option<bool>,
    pub vnet_hdr: Option<bool>,
    pub persist: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DummyNetdev {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OtherNetdev {
    pub name: Option<String>,
    pub kind: String,
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// .network file configuration - network configuration for interfaces
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    #[serde(flatten)]
    pub match_: NetworkMatch,
    pub network: NetworkSection,
    pub dhcp: Option<DhcpSection>,
    pub dhcp_server: Option<DhcpServerSection>,
    pub ipv6_accept_ra: Option<Ipv6AcceptRaSection>,
    pub ipv6_send_ra: Option<Ipv6SendRaSection>,
    pub link_local_addressing: Option<LinkLocalAddressing>,
    pub addresses: Vec<AddressConfig>,
    pub routes: Vec<RouteConfig>,
    pub route_tables: Vec<RouteTableConfig>,
    pub neighbor: Vec<NeighborConfig>,
    pub dns: Vec<IpAddr>,
    pub dns_search: Vec<String>,
    pub dns_options: Vec<String>,
    pub llmnr: Option<bool>,
    pub mdns: Option<bool>,
    pub dnssec: Option<DnsSecMode>,
    pub dns_over_tls: Option<DnsOverTlsMode>,
    pub ntp: Vec<String>,
    pub ipv4_ll_route: Option<bool>,
    pub ipv6_ll_route: Option<bool>,
    pub captive_portal: Option<String>,
    pub ignore_carrier_loss: Option<bool>,
    pub configure_without_carrier: Option<bool>,
    pub dhcp_identifier: Option<DhcpIdentifier>,
    pub dhcp_vendor_class: Option<String>,
    pub dhcp_iaid: Option<u32>,
    pub dhcp_client_id: Option<String>,
    pub dhcp_send_hostname: Option<bool>,
    pub dhcp_hostname: Option<String>,
    pub dhcp_use_dns: Option<bool>,
    pub dhcp_use_ntp: Option<bool>,
    pub dhcp_use_mtu: Option<bool>,
    pub dhcp_use_domains: Option<bool>,
    pub dhcp_use_routes: Option<bool>,
    pub dhcp_use_timezone: Option<bool>,
    pub dhcp_use_hostname: Option<bool>,
    pub dhcp_routes: Vec<DhcpRouteConfig>,
    pub dhcp_route_metric: Option<u32>,
    pub dhcp_gateway: Option<IpAddr>,
    pub dhcp_server_options: HashMap<u8, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkMatch {
    pub name: Option<String>,
    pub mac_address: Option<String>,
    pub driver: Option<String>,
    pub type_: Option<String>,
    pub host: Option<String>,
    pub virtualization: Option<String>,
    pub kernel_command_line: Option<String>,
    pub architecture: Option<String>,
    pub pci_id: Option<String>,
    pub usb_id: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkSection {
    pub description: Option<String>,
    pub dhcp: Option<DhcpMode>,
    pub dhcp_server: Option<bool>,
    pub ipv6_accept_ra: Option<bool>,
    pub ipv6_send_ra: Option<bool>,
    pub link_local_addressing: Option<LinkLocalAddressing>,
    pub llmnr: Option<bool>,
    pub mdns: Option<bool>,
    pub dnssec: Option<DnsSecMode>,
    pub dns_over_tls: Option<DnsOverTlsMode>,
    pub ntp: Vec<String>,
    pub ipv4_ll_route: Option<bool>,
    pub ipv6_ll_route: Option<bool>,
    pub captive_portal: Option<String>,
    pub ignore_carrier_loss: Option<bool>,
    pub configure_without_carrier: Option<bool>,
    pub dhcp_identifier: Option<DhcpIdentifier>,
    pub dhcp_vendor_class: Option<String>,
    pub dhcp_iaid: Option<u32>,
    pub dhcp_client_id: Option<String>,
    pub dhcp_send_hostname: Option<bool>,
    pub dhcp_hostname: Option<String>,
    pub dhcp_use_dns: Option<bool>,
    pub dhcp_use_ntp: Option<bool>,
    pub dhcp_use_mtu: Option<bool>,
    pub dhcp_use_domains: Option<bool>,
    pub dhcp_use_routes: Option<bool>,
    pub dhcp_use_timezone: Option<bool>,
    pub dhcp_use_hostname: Option<bool>,
    pub dhcp_route_metric: Option<u32>,
    pub dhcp_gateway: Option<IpAddr>,
    pub dhcp_server_options: HashMap<u8, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DhcpMode {
    Yes,
    No,
    IPv4,
    IPv6,
    Static,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkLocalAddressing {
    Yes,
    No,
    IPv4,
    IPv6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DhcpIdentifier {
    Mac,
    DuId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressConfig {
    pub address: IpNet,
    pub peer: Option<IpAddr>,
    pub broadcast: Option<IpAddr>,
    pub label: Option<String>,
    pub scope: Option<IpAddressScope>,
    pub preferred_lifetime: Option<Duration>,
    pub valid_lifetime: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IpAddressScope {
    Global,
    Link,
    Host,
    Site,
    Compat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    pub destination: IpNet,
    pub gateway: Option<IpAddr>,
    pub source: Option<IpAddr>,
    pub metric: Option<u32>,
    pub table: Option<u32>,
    pub scope: Option<RouteScope>,
    pub protocol: Option<RouteProtocol>,
    pub type_: Option<RouteType>,
    pub mtu: Option<u32>,
    pub window: Option<u32>,
    pub rtt: Option<u32>,
    pub rttvar: Option<u32>,
    pub hoplimit: Option<u32>,
    pub pref: Option<RoutePref>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteScope {
    Global,
    Link,
    Host,
    Site,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteProtocol {
    Static,
    Kernel,
    Boot,
    Dhcp,
    Ra,
    Redirect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteType {
    Unicast,
    Local,
    Broadcast,
    Multicast,
    Throw,
    Unreachable,
    Prohibit,
    Blackhole,
    Xresolve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoutePref {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteTableConfig {
    pub table: u32,
    pub routes: Vec<RouteConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeighborConfig {
    pub address: IpAddr,
    pub link_layer_address: Option<String>,
    pub state: Option<NeighborState>,
    pub flags: NeighborFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeighborState {
    Permanent,
    Noarp,
    Stale,
    Reachable,
    Delay,
    Probe,
    Failed,
    Incomplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeighborFlags(pub u8);

impl NeighborFlags {
    pub const USE: NeighborFlags = NeighborFlags(0x1);
    pub const SELF: NeighborFlags = NeighborFlags(0x2);
    pub const MASTER: NeighborFlags = NeighborFlags(0x4);
    pub const PROXY: NeighborFlags = NeighborFlags(0x8);
    pub const ROUTER: NeighborFlags = NeighborFlags(0x10),
}

impl Default for NeighborFlags {
    fn default() -> Self {
        NeighborFlags(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpSection {
    pub use_dns: Option<bool>,
    pub use_ntp: Option<bool>,
    pub use_mtu: Option<bool>,
    pub use_domains: Option<bool>,
    pub use_routes: Option<bool>,
    pub use_timezone: Option<bool>,
    pub use_hostname: Option<bool>,
    pub route_metric: Option<u32>,
    pub gateway: Option<IpAddr>,
    pub client_id: Option<String>,
    pub vendor_class: Option<String>,
    pub iaid: Option<u32>,
    pub send_hostname: Option<bool>,
    pub hostname: Option<String>,
    pub routes: Vec<DhcpRouteConfig>,
    pub server_options: HashMap<u8, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpRouteConfig {
    pub destination: IpNet,
    pub metric: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpServerSection {
    pub enabled: bool,
    pub pool_offset: Option<u32>,
    pub pool_size: Option<u32>,
    pub default_lease_time: Option<Duration>,
    pub max_lease_time: Option<Duration>,
    pub emit_dns: Option<bool>,
    pub emit_ntp: Option<bool>,
    pub emit_router: Option<bool>,
    pub dns: Vec<IpAddr>,
    pub ntp: Vec<IpAddr>,
    pub domain: Option<String>,
    pub options: HashMap<u8, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ipv6AcceptRaSection {
    pub use_dns: Option<bool>,
    pub use_domains: Option<bool>,
    pub use_routes: Option<bool>,
    pub route_metric: Option<u32>,
    pub gateway: Option<IpAddr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ipv6SendRaSection {
    pub enabled: bool,
    pub managed: Option<bool>,
    pub other_config: Option<bool>,
    pub max_interval: Option<Duration>,
    pub min_interval: Option<Duration>,
    pub lifetime: Option<Duration>,
    pub hop_limit: Option<u8>,
    pub reachable_time: Option<Duration>,
    pub retransmit_time: Option<Duration>,
    pub router_preference: Option<RouterPreference>,
    pub dns: Vec<IpAddr>,
    pub domains: Vec<String>,
    pub prefixes: Vec<RaPrefixConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouterPreference {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaPrefixConfig {
    pub prefix: Ipv6Net,
    pub preferred_lifetime: Option<Duration>,
    pub valid_lifetime: Option<Duration>,
    pub on_link: Option<bool>,
    pub autonomous: Option<bool>,
}

impl Default for NetworkdConfig {
    fn default() -> Self {
        Self {
            links: HashMap::new(),
            netdevs: HashMap::new(),
            networks: HashMap::new(),
            global: GlobalConfig::default(),
        }
    }
}