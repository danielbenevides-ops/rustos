//! Configuration types for network manager

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use ipnet::{Ipv4Net, Ipv6Net};
use crate::device::DeviceType;

/// Main manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerConfig {
    pub devices: HashMap<String, DeviceConfig>,
    pub connections: HashMap<String, ConnectionConfig>,
    pub dhcp: DhcpConfig,
    pub wifi: WifiConfig,
    pub vpn: VpnConfig,
    pub dns: DnsConfig,
    pub global: GlobalConfig,
}

impl Default for ManagerConfig {
    fn default() -> Self {
        Self {
            devices: HashMap::new(),
            connections: HashMap::new(),
            dhcp: DhcpConfig::default(),
            wifi: WifiConfig::default(),
            vpn: VpnConfig::default(),
            dns: DnsConfig::default(),
            global: GlobalConfig::default(),
        }
    }
}

/// Global configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalConfig {
    pub hostname: Option<String>,
    pub enable_ipv4: bool,
    pub enable_ipv6: bool,
    pub manage_interfaces: bool,
    pub log_level: String,
    pub state_dir: PathBuf,
    pub run_dir: PathBuf,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            hostname: None,
            enable_ipv4: true,
            enable_ipv6: true,
            manage_interfaces: true,
            log_level: "info".to_string(),
            state_dir: PathBuf::from("/var/lib/rustos-network"),
            run_dir: PathBuf::from("/run/rustos-network"),
        }
    }
}

/// Device configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub name: String,
    pub device_type: DeviceType,
    pub mac_address: Option<String>,
    pub mtu: Option<u16>,
    pub managed: bool,
    pub autoconnect: bool,
    pub autoconnect_priority: i32,
    pub ipv4: IpConfig,
    pub ipv6: IpConfig,
    pub bridge: Option<BridgeConfig>,
    pub vlan: Option<VlanConfig>,
    pub bond: Option<BondConfig>,
    pub team: Option<TeamConfig>,
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            device_type: DeviceType::Ethernet,
            mac_address: None,
            mtu: None,
            managed: true,
            autoconnect: true,
            autoconnect_priority: 0,
            ipv4: IpConfig::default(),
            ipv6: IpConfig::default(),
            bridge: None,
            vlan: None,
            bond: None,
            team: None,
        }
    }
}

/// IP configuration (IPv4 or IPv6)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub method: IpMethod,
    pub addresses: Vec<IpAddress>,
    pub routes: Vec<RouteConfig>,
    pub dns: Vec<IpAddr>,
    pub dns_search: Vec<String>,
    pub dns_options: Vec<String>,
    pub ignore_auto_dns: bool,
    pub ignore_auto_routes: bool,
    pub dhcp_client_id: Option<String>,
    pub dhcp_hostname: Option<String>,
    pub dhcp_send_hostname: bool,
    pub dhcp_vendor_class: Option<String>,
    pub dhcp_iaid: Option<u32>,
    pub may_fail: bool,
    pub dad_timeout: Option<u32>,
}

impl Default for IpConfig {
    fn default() -> Self {
        Self {
            method: IpMethod::Auto,
            addresses: Vec::new(),
            routes: Vec::new(),
            dns: Vec::new(),
            dns_search: Vec::new(),
            dns_options: Vec::new(),
            ignore_auto_dns: false,
            ignore_auto_routes: false,
            dhcp_client_id: None,
            dhcp_hostname: None,
            dhcp_send_hostname: true,
            dhcp_vendor_class: None,
            dhcp_iaid: None,
            may_fail: false,
            dad_timeout: None,
        }
    }
}

/// IP configuration method
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IpMethod {
    Auto,
    Dhcp,
    Static,
    LinkLocal,
    Shared,
    Disabled,
    Manual,
}

/// IP address with prefix
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAddress {
    pub address: IpAddr,
    pub prefix_len: u8,
    pub peer_address: Option<IpAddr>,
}

impl IpAddress {
    pub fn new(address: IpAddr, prefix_len: u8) -> Self {
        Self {
            address,
            prefix_len,
            peer_address: None,
        }
    }

    pub fn network(&self) -> Result<ipnet::IpNet, ipnet::IpNetError> {
        match self.address {
            IpAddr::V4(addr) => Ok(ipnet::IpNet::V4(Ipv4Net::new(addr, self.prefix_len)?)),
            IpAddr::V6(addr) => Ok(ipnet::IpNet::V6(Ipv6Net::new(addr, self.prefix_len)?)),
        }
    }
}

/// Route configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    pub network: IpAddress,
    pub next_hop: Option<IpAddr>,
    pub metric: Option<u32>,
    pub table: Option<u32>,
    pub scope: Option<RouteScope>,
    pub protocol: Option<RouteProtocol>,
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

/// Bridge configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeConfig {
    pub interfaces: Vec<String>,
    pub stp: bool,
    pub forward_delay: u16,
    pub hello_time: u16,
    pub max_age: u16,
    pub ageing_time: u32,
    pub priority: u16,
    pub group_fwd_mask: Option<u16>,
    pub multicast_snooping: bool,
    pub vlan_filtering: bool,
    pub vlan_default_pvid: u16,
    pub vlan_protocol: Option<String>,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            interfaces: Vec::new(),
            stp: false,
            forward_delay: 1500,
            hello_time: 200,
            max_age: 2000,
            ageing_time: 30000,
            priority: 32768,
            group_fwd_mask: None,
            multicast_snooping: true,
            vlan_filtering: false,
            vlan_default_pvid: 1,
            vlan_protocol: None,
        }
    }
}

/// VLAN configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlanConfig {
    pub id: u16,
    pub parent: String,
    pub flags: VlanFlags,
    pub ingress_priority_map: Vec<(u32, u32)>,
    pub egress_priority_map: Vec<(u32, u32)>,
    pub protocol: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VlanFlags(pub u16);

impl VlanFlags {
    pub const REORDER_HDR: VlanFlags = VlanFlags(0x1);
    pub const GVRP: VlanFlags = VlanFlags(0x2);
    pub const LOOSE_BINDING: VlanFlags = VlanFlags(0x4);
    pub const MVRP: VlanFlags = VlanFlags(0x8);
}

impl Default for VlanConfig {
    fn default() -> Self {
        Self {
            id: 0,
            parent: String::new(),
            flags: VlanFlags(0),
            ingress_priority_map: Vec::new(),
            egress_priority_map: Vec::new(),
            protocol: None,
        }
    }
}

/// Bond configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BondConfig {
    pub mode: BondMode,
    pub primary: Option<String>,
    pub primary_reselect: BondPrimaryReselect,
    pub slaves: Vec<String>,
    pub miimon: u32,
    pub updelay: u32,
    pub downdelay: u32,
    pub use_carrier: bool,
    pub arp_interval: u32,
    pub arp_ip_targets: Vec<Ipv4Addr>,
    pub arp_validate: BondArpValidate,
    pub fail_over_mac: BondFailOverMac,
    pub xmit_hash_policy: BondXmitHashPolicy,
    pub resend_igmp: u32,
    pub num_peer_notif: u32,
    pub all_slaves_active: bool,
    pub min_links: u32,
    pub lp_interval: u32,
    pub packets_per_slave: u32,
    pub lacp_rate: BondLacpRate,
    pub ad_select: BondAdSelect,
    pub tlb_dynamic_lb: bool,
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

impl Default for BondConfig {
    fn default() -> Self {
        Self {
            mode: BondMode::ActiveBackup,
            primary: None,
            primary_reselect: BondPrimaryReselect::Always,
            slaves: Vec::new(),
            miimon: 100,
            updelay: 0,
            downdelay: 0,
            use_carrier: true,
            arp_interval: 0,
            arp_ip_targets: Vec::new(),
            arp_validate: BondArpValidate::None,
            fail_over_mac: BondFailOverMac::None,
            xmit_hash_policy: BondXmitHashPolicy::Layer2,
            resend_igmp: 1,
            num_peer_notif: 1,
            all_slaves_active: false,
            min_links: 0,
            lp_interval: 1,
            packets_per_slave: 1,
            lacp_rate: BondLacpRate::Slow,
            ad_select: BondAdSelect::Stable,
            tlb_dynamic_lb: true,
        }
    }
}

/// Team configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamConfig {
    pub config: TeamConfigData,
    pub ports: Vec<TeamPortConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamConfigData {
    pub runner: TeamRunner,
    pub runner_config: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TeamRunner {
    Broadcast,
    Roundrobin,
    Activebackup,
    Loadbalance,
    Lacp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamPortConfig {
    pub name: String,
    pub config: serde_json::Value,
}

/// Connection configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub name: String,
    pub uuid: String,
    pub connection_type: ConnectionType,
    pub interface_name: Option<String>,
    pub autoconnect: bool,
    pub autoconnect_priority: i32,
    pub autoconnect_retries: i32,
    pub timestamp: Option<u64>,
    pub read_only: bool,
    pub permissions: Vec<String>,
    pub ipv4: IpConfig,
    pub ipv6: IpConfig,
    pub proxy: ProxyConfig,
    pub meter: MeterConfig,
    #[serde(flatten)]
    pub type_config: ConnectionTypeConfig,
}

/// Connection type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionType {
    Ethernet,
    Wifi,
    Vpn,
    Bridge,
    Vlan,
    Bond,
    Team,
    Dummy,
    Macvlan,
    Ipipe,
    Tun,
    Tap,
    Vxlan,
    Gre,
    IpiP,
    Sit,
    Vrf,
    Wireguard,
    Openvpn,
    Pppoe,
    Infiniband,
}

/// Connection type specific configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ConnectionTypeConfig {
    Ethernet(EthernetConfig),
    Wifi(WifiConnectionConfig),
    Vpn(VpnConnectionConfig),
    Bridge(BridgeConnectionConfig),
    Vlan(VlanConnectionConfig),
    Bond(BondConnectionConfig),
    Team(TeamConnectionConfig),
    Dummy(DummyConfig),
    Macvlan(MacvlanConfig),
    Tun(TunConfig),
    Tap(TapConfig),
    Vxlan(VxlanConfig),
    Wireguard(WireguardConnectionConfig),
    Openvpn(OpenvpnConnectionConfig),
    Pppoe(PppoeConfig),
}

/// Ethernet connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EthernetConfig {
    pub mac_address: Option<String>,
    pub cloned_mac_address: Option<String>,
    pub mtu: Option<u16>,
    pub speed: Option<u32>,
    pub duplex: Option<Duplex>,
    pub auto_negotiate: bool,
    pub wake_on_lan: WakeOnLan,
    pub s390_subchannels: Vec<String>,
    pub s390_nettype: Option<String>,
    pub s390_options: Vec<String>,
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
    Ignore,
    Disable,
    Enable,
}

/// WiFi connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiConnectionConfig {
    pub ssid: String,
    pub mode: WifiMode,
    pub band: WifiBand,
    pub channel: Option<u32>,
    pub bssid: Option<String>,
    pub rate: Option<u32>,
    pub tx_power: Option<i32>,
    pub mac_address: Option<String>,
    pub cloned_mac_address: Option<String>,
    pub mac_address_randomization: MacRandomization,
    pub seen_bssids: Vec<String>,
    pub hidden: bool,
    pub security: WifiSecurity,
    pub bgscan: Option<String>,
    pub probe_resp_offload: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WifiMode {
    Infrastructure,
    Adhoc,
    Ap,
    Mesh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WifiBand {
    A,
    B,
    G,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MacRandomization {
    Default,
    Never,
    Always,
    Preserve,
}

/// WiFi security configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum WifiSecurity {
    None,
    Wep(WepSecurity),
    WpaPsk(WpaPskSecurity),
    WpaEap(WpaEapSecurity),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WepSecurity {
    pub key: String,
    pub key_type: WepKeyType,
    pub key_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WepKeyType {
    Passphrase,
    Hex,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WpaPskSecurity {
    pub psk: String,
    pub sae_password: Option<String>,
    pub proto: WpaProto,
    pub pairwise: Vec<WpaCipher>,
    pub group: Vec<WpaCipher>,
    pub pmf: PmfMode,
    pub fils: FilsConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WpaProto {
    Wpa,
    Rsn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WpaCipher {
    Ccmp,
    Tkip,
    Gcmp,
    Gcmp256,
    Ccmp256,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PmfMode {
    Disable,
    Optional,
    Required,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FilsConfig {
    pub enabled: bool,
    pub realm: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub cache_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WpaEapSecurity {
    pub eap: EapConfig,
    pub proto: WpaProto,
    pub pairwise: Vec<WpaCipher>,
    pub group: Vec<WpaCipher>,
    pub pmf: PmfMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EapConfig {
    pub method: EapMethod,
    pub identity: String,
    pub anonymous_identity: Option<String>,
    pub password: Option<String>,
    pub ca_cert: Option<String>,
    pub client_cert: Option<String>,
    pub private_key: Option<String>,
    pub private_key_password: Option<String>,
    pub phase2_auth: Option<String>,
    pub phase2_autheap: Option<String>,
    pub domain_suffix_match: Option<String>,
    pub subject_match: Option<String>,
    pub alt_subject_match: Option<String>,
    pub ca_cert2: Option<String>,
    pub client_cert2: Option<String>,
    pub private_key2: Option<String>,
    pub private_key_password2: Option<String>,
    pub pac_file: Option<String>,
    pub engine: bool,
    pub engine_id: Option<String>,
    pub pin: Option<String>,
    pub erap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EapMethod {
    Tls,
    Peap,
    Ttls,
    Sim,
    Aka,
    AkaPrime,
    Fast,
    Pwd,
    Gtc,
}

/// VPN connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnConnectionConfig {
    pub service_type: String,
    pub user: Option<String>,
    pub domain: Option<String>,
    pub password: Option<String>,
    pub password_flags: PasswordFlags,
    pub secrets: HashMap<String, String>,
    pub data: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasswordFlags {
    None,
    Required,
    NotRequired,
    AgentOwned,
    NotSaved,
}

/// Bridge connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BridgeConnectionConfig {
    pub mac_address: Option<String>,
    pub stp: bool,
    pub priority: u16,
    pub forward_delay: u16,
    pub hello_time: u16,
    pub max_age: u16,
    pub ageing_time: u32,
    pub group_fwd_mask: Option<u16>,
    pub multicast_snooping: bool,
    pub vlan_filtering: bool,
}

/// VLAN connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VlanConnectionConfig {
    pub id: u16,
    pub parent: String,
    pub flags: VlanFlags,
    pub ingress_priority_map: Vec<(u32, u32)>,
    pub egress_priority_map: Vec<(u32, u32)>,
    pub protocol: Option<String>,
}

/// Bond connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BondConnectionConfig {
    pub mode: BondMode,
    pub primary: Option<String>,
    pub primary_reselect: BondPrimaryReselect,
    pub miimon: u32,
    pub updelay: u32,
    pub downdelay: u32,
    pub use_carrier: bool,
    pub arp_interval: u32,
    pub arp_ip_targets: Vec<Ipv4Addr>,
    pub arp_validate: BondArpValidate,
    pub fail_over_mac: BondFailOverMac,
    pub xmit_hash_policy: BondXmitHashPolicy,
    pub resend_igmp: u32,
    pub num_peer_notif: u32,
    pub all_slaves_active: bool,
    pub min_links: u32,
    pub lp_interval: u32,
    pub packets_per_slave: u32,
    pub lacp_rate: BondLacpRate,
    pub ad_select: BondAdSelect,
    pub tlb_dynamic_lb: bool,
}

/// Team connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeamConnectionConfig {
    pub config: TeamConfigData,
}

/// Dummy connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DummyConfig {}

/// Macvlan connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacvlanConfig {
    pub parent: String,
    pub mode: MacvlanMode,
    pub tap: bool,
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

/// TUN connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TunConfig {
    pub owner: Option<u32>,
    pub group: Option<u32>,
    pub multi_queue: bool,
    pub no_pi: bool,
    pub vnet_hdr: bool,
    pub persist: bool,
}

/// TAP connection config
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TapConfig {
    pub owner: Option<u32>,
    pub group: Option<u32>,
    pub multi_queue: bool,
    pub no_pi: bool,
    pub vnet_hdr: bool,
    pub persist: bool,
}

/// VXLAN connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VxlanConfig {
    pub id: u32,
    pub local: Option<IpAddr>,
    pub remote: Option<IpAddr>,
    pub dev: Option<String>,
    pub src_port: Option<u16>,
    pub dst_port: u16,
    pub ttl: Option<u8>,
    pub tos: Option<u8>,
    pub learning: bool,
    pub proxy: bool,
    pub rsc: bool,
    pub l2miss: bool,
    pub l3miss: bool,
    pub ageing: u32,
    pub limit: u32,
    pub gbp: bool,
    pub remote_csum_tx: bool,
    pub remote_csum_rx: bool,
    pub udp_zero_csum_tx: bool,
    pub udp_zero_csum_rx: bool,
    pub remcsum_tx: bool,
    pub remcsum_rx: bool,
}

/// WireGuard connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireguardConnectionConfig {
    pub private_key: String,
    pub listen_port: Option<u16>,
    pub fwmark: Option<u32>,
    pub peers: Vec<WireguardPeerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireguardPeerConfig {
    pub public_key: String,
    pub preshared_key: Option<String>,
    pub endpoint: Option<String>,
    pub allowed_ips: Vec<IpAddress>,
    pub keepalive: Option<u16>,
}

/// OpenVPN connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenvpnConnectionConfig {
    pub config_file: Option<String>,
    pub config_data: Option<String>,
    pub auth_user_pass: Option<String>,
    pub ca: Option<String>,
    pub cert: Option<String>,
    pub key: Option<String>,
    pub tls_auth: Option<String>,
    pub tls_crypt: Option<String>,
    pub remote: Vec<String>,
    pub proto: Option<String>,
    pub port: Option<u16>,
    pub dev: Option<String>,
    pub cipher: Option<String>,
    pub auth: Option<String>,
    pub extra_args: Vec<String>,
}

/// PPPoE connection config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PppoeConfig {
    pub username: String,
    pub password: String,
    pub service: Option<String>,
    pub mtu: Option<u16>,
    pub mru: Option<u16>,
    pub lcp_echo_interval: Option<u32>,
    pub lcp_echo_failure: Option<u32>,
    pub require_pap: bool,
    pub require_chap: bool,
    pub require_mschap: bool,
    pub require_mschapv2: bool,
    pub noauth: bool,
    pub defaultroute: bool,
    pub usepeerdns: bool,
    pub connect_script: Option<String>,
    pub disconnect_script: Option<String>,
}

/// Proxy configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub method: ProxyMethod,
    pub browser_only: bool,
    pub pac_url: Option<String>,
    pub pac_script: Option<String>,
    pub ignore_hosts: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMethod {
    None,
    Auto,
    Manual,
}

/// Metered connection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeterConfig {
    pub metered: MeteredState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeteredState {
    Unknown,
    No,
    Yes,
    GuessYes,
    GuessNo,
}

/// DHCP configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpConfig {
    pub client: DhcpClientConfig,
    pub server: DhcpServerConfig,
    pub relay: DhcpRelayConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpClientConfig {
    pub enabled: bool,
    pub client_id: Option<String>,
    pub hostname: Option<String>,
    pub send_hostname: bool,
    pub vendor_class: Option<String>,
    pub request_options: Vec<u8>,
    pub require_options: Vec<u8>,
    pub timeout: Duration,
    pub retry_interval: Duration,
    pub release_on_stop: bool,
    pub persist: bool,
}

impl Default for DhcpClientConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: None,
            hostname: None,
            send_hostname: true,
            vendor_class: None,
            request_options: vec![1, 3, 6, 12, 15, 28, 42, 51, 54, 58, 59, 60, 67, 119, 252],
            require_options: vec![],
            timeout: Duration::from_secs(60),
            retry_interval: Duration::from_secs(10),
            release_on_stop: true,
            persist: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpServerConfig {
    pub enabled: bool,
    pub interfaces: Vec<String>,
    pub leases: Vec<DhcpLeaseConfig>,
    pub options: HashMap<u8, String>,
}

impl Default for DhcpServerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interfaces: Vec::new(),
            leases: Vec::new(),
            options: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpLeaseConfig {
    pub mac_address: String,
    pub ip_address: Ipv4Addr,
    pub hostname: Option<String>,
    pub lease_time: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpRelayConfig {
    pub enabled: bool,
    pub servers: Vec<Ipv4Addr>,
    pub interfaces: Vec<String>,
}

impl Default for DhcpRelayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            servers: Vec::new(),
            interfaces: Vec::new(),
        }
    }
}

impl Default for DhcpConfig {
    fn default() -> Self {
        Self {
            client: DhcpClientConfig::default(),
            server: DhcpServerConfig::default(),
            relay: DhcpRelayConfig::default(),
        }
    }
}

/// WiFi global configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiConfig {
    pub enabled: bool,
    pub backend: WifiBackend,
    pub wpa_supplicant_path: PathBuf,
    pub wpa_cli_path: PathBuf,
    pub iwd_path: Option<PathBuf>,
    pub scan_interval: Duration,
    pub autoscan: bool,
    pub powersave: WifiPowersave,
    pub mac_randomization: MacRandomization,
    pub regulatory_domain: Option<String>,
    pub networks: HashMap<String, WifiNetworkConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WifiBackend {
    WpaSupplicant,
    Iwd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WifiPowersave {
    Ignore,
    Disable,
    Enable,
}

impl Default for WifiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            backend: WifiBackend::WpaSupplicant,
            wpa_supplicant_path: PathBuf::from("/usr/sbin/wpa_supplicant"),
            wpa_cli_path: PathBuf::from("/usr/sbin/wpa_cli"),
            iwd_path: None,
            scan_interval: Duration::from_secs(30),
            autoscan: true,
            powersave: WifiPowersave::Ignore,
            mac_randomization: MacRandomization::Default,
            regulatory_domain: None,
            networks: HashMap::new(),
        }
    }
}

/// Saved WiFi network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiNetworkConfig {
    pub ssid: String,
    pub security: WifiSecurity,
    pub auto_connect: bool,
    pub priority: i32,
    pub hidden: bool,
}

/// VPN global configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnConfig {
    pub enabled: bool,
    pub wireguard: WireguardGlobalConfig,
    pub openvpn: OpenvpnGlobalConfig,
    pub openconnect: OpenconnectGlobalConfig,
    pub vpnc: VpncGlobalConfig,
    pub pptp: PptpGlobalConfig,
    pub l2tp: L2tpGlobalConfig,
}

impl Default for VpnConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            wireguard: WireguardGlobalConfig::default(),
            openvpn: OpenvpnGlobalConfig::default(),
            openconnect: OpenconnectGlobalConfig::default(),
            vpnc: VpncGlobalConfig::default(),
            pptp: PptpGlobalConfig::default(),
            l2tp: L2tpGlobalConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireguardGlobalConfig {
    pub wg_quick_path: PathBuf,
    pub auto_start: bool,
}

impl Default for WireguardGlobalConfig {
    fn default() -> Self {
        Self {
            wg_quick_path: PathBuf::from("/usr/bin/wg-quick"),
            auto_start: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenvpnGlobalConfig {
    pub openvpn_path: PathBuf,
    pub config_dir: PathBuf,
    pub auto_start: bool,
}

impl Default for OpenvpnGlobalConfig {
    fn default() -> Self {
        Self {
            openvpn_path: PathBuf::from("/usr/sbin/openvpn"),
            config_dir: PathBuf::from("/etc/openvpn"),
            auto_start: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpenconnectGlobalConfig {
    pub openconnect_path: PathBuf,
    pub auto_start: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VpncGlobalConfig {
    pub vpnc_path: PathBuf,
    pub auto_start: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PptpGlobalConfig {
    pub pppd_path: PathBuf,
    pub auto_start: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct L2tpGlobalConfig {
    pub xl2tpd_path: PathBuf,
    pub auto_start: bool,
}

/// DNS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    pub mode: DnsMode,
    pub servers: Vec<IpAddr>,
    pub search: Vec<String>,
    pub options: Vec<String>,
    pub dnssec: DnsSecMode,
    pub dns_over_tls: bool,
    pub dns_over_https: bool,
    pub doh_servers: Vec<String>,
    pub dot_servers: Vec<String>,
    pub fallback_servers: Vec<IpAddr>,
    pub cache: DnsCacheConfig,
    pub mdns: MdnsConfig,
    pub llmnr: LlmnrConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsMode {
    SystemdResolved,
    Dnsmasq,
    Unbound,
    Stub,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsSecMode {
    Off,
    AllowDowngrade,
    Require,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsCacheConfig {
    pub enabled: bool,
    pub size: usize,
    pub ttl: Duration,
    pub negative_ttl: Duration,
}

impl Default for DnsCacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            size: 10000,
            ttl: Duration::from_secs(3600),
            negative_ttl: Duration::from_secs(300),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MdnsConfig {
    pub enabled: bool,
    pub interface: Option<String>,
    pub publish_addresses: bool,
    pub publish_hostname: bool,
    pub publish_workstation: bool,
    pub publish_hinfo: bool,
}

impl Default for MdnsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interface: None,
            publish_addresses: true,
            publish_hostname: true,
            publish_workstation: true,
            publish_hinfo: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmnrConfig {
    pub enabled: bool,
    pub resolve: bool,
}

impl Default for LlmnrConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            resolve: true,
        }
    }
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            mode: DnsMode::SystemdResolved,
            servers: Vec::new(),
            search: Vec::new(),
            options: Vec::new(),
            dnssec: DnsSecMode::AllowDowngrade,
            dns_over_tls: false,
            dns_over_https: false,
            doh_servers: Vec::new(),
            dot_servers: Vec::new(),
            fallback_servers: Vec::new(),
            cache: DnsCacheConfig::default(),
            mdns: MdnsConfig::default(),
            llmnr: LlmnrConfig::default(),
        }
    }
}