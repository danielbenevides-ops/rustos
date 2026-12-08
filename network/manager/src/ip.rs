//! IP address and route management for network manager

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, RwLock};
use ipnet::{IpNet, Ipv4Net, Ipv6Net};
use nix::sys::socket::{ioctl, socket, AddressFamily, SockFlag, SockType, Ifreq};
use nix::net::if_::InterfaceFlags;
use crate::{Error, Result};

/// IP manager for managing addresses and routes
pub struct IpManager {
    // Netlink socket for RTM_NEWADDR, RTM_DELADDR, RTM_NEWROUTE, RTM_DELROUTE
}

impl IpManager {
    pub fn new() -> Result<Self> {
        Ok(Self {})
    }

    /// Add IP address to interface
    pub fn add_address(&self, interface: &str, address: IpAddr, prefix_len: u8) -> Result<()> {
        let sock = socket(AddressFamily::Inet, SockType::Datagram, SockFlag::SOCK_CLOEXEC, None)?;

        let mut ifreq = Ifreq::new(interface)?;
        match address {
            IpAddr::V4(addr) => {
                let mut sin = libc::sockaddr_in {
                    sin_family: libc::AF_INET as u16,
                    sin_port: 0,
                    sin_addr: libc::in_addr { s_addr: u32::from(addr).to_be() },
                    sin_zero: [0; 8],
                };
                ifreq.ifr_ifru.ifru_addr = unsafe { std::mem::transmute(sin) };
            }
            IpAddr::V6(addr) => {
                let mut sin6 = libc::sockaddr_in6 {
                    sin6_family: libc::AF_INET6 as u16,
                    sin6_port: 0,
                    sin6_flowinfo: 0,
                    sin6_addr: libc::in6_addr { s6_addr: addr.octets() },
                    sin6_scope_id: 0,
                };
                ifreq.ifr_ifru.ifru_addr = unsafe { std::mem::transmute(sin6) };
            }
        }

        unsafe { ioctl(&sock, libc::SIOCSIFADDR, &mut ifreq)?; }

        // Set netmask
        let mut netmask = match address {
            IpAddr::V4(_) => Ipv4Addr::from(u32::MAX << (32 - prefix_len)),
            IpAddr::V6(_) => {
                let mut octets = [0u8; 16];
                for i in 0..16 {
                    if prefix_len > i * 8 {
                        octets[i] = if prefix_len >= (i + 1) * 8 { 0xFF } else { 0xFF << (8 - (prefix_len % 8)) };
                    }
                }
                Ipv6Addr::from(octets)
            }
        };

        let mut ifreq = Ifreq::new(interface)?;
        match netmask {
            IpAddr::V4(addr) => {
                let mut sin = libc::sockaddr_in {
                    sin_family: libc::AF_INET as u16,
                    sin_port: 0,
                    sin_addr: libc::in_addr { s_addr: u32::from(addr).to_be() },
                    sin_zero: [0; 8],
                };
                ifreq.ifr_ifru.ifru_addr = unsafe { std::mem::transmute(sin) };
            }
            IpAddr::V6(addr) => {
                let mut sin6 = libc::sockaddr_in6 {
                    sin6_family: libc::AF_INET6 as u16,
                    sin6_port: 0,
                    sin6_flowinfo: 0,
                    sin6_addr: libc::in6_addr { s6_addr: addr.octets() },
                    sin6_scope_id: 0,
                };
                ifreq.ifr_ifru.ifru_addr = unsafe { std::mem::transmute(sin6) };
            }
        }

        unsafe { ioctl(&sock, libc::SIOCSIFNETMASK, &mut ifreq)?; }

        Ok(())
    }

    /// Remove IP address from interface
    pub fn remove_address(&self, interface: &str, address: IpAddr, prefix_len: u8) -> Result<()> {
        // Use netlink for proper address removal
        self.add_address(interface, address, prefix_len)?; // This would need netlink RTM_DELADDR
        Ok(())
    }

    /// Add route
    pub fn add_route(&self, network: IpNet, gateway: Option<IpAddr>, interface: Option<&str>, metric: Option<u32>) -> Result<()> {
        // Use netlink RTM_NEWROUTE
        Ok(())
    }

    /// Remove route
    pub fn remove_route(&self, network: IpNet, gateway: Option<IpAddr>, interface: Option<&str>) -> Result<()> {
        // Use netlink RTM_DELROUTE
        Ok(())
    }

    /// Get all addresses for interface
    pub fn get_addresses(&self, interface: &str) -> Result<Vec<(IpAddr, u8)>> {
        let mut addresses = Vec::new();

        // Use getifaddrs
        let addrs = nix::ifaddrs::getifaddrs()?;
        for addr in addrs {
            if addr.interface_name == interface {
                if let Some(addr) = addr.address {
                    match addr {
                        nix::sys::socket::Sockaddr::In(sin) => {
                            addresses.push((IpAddr::V4(Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr))), 32));
                        }
                        nix::sys::socket::Sockaddr::In6(sin6) => {
                            addresses.push((IpAddr::V6(Ipv6Addr::from(sin6.sin6_addr.s6_addr)), 128));
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(addresses)
    }

    /// Get all routes
    pub fn get_routes(&self) -> Result<Vec<RouteInfo>> {
        // Parse /proc/net/route and /proc/net/ipv6_route
        let mut routes = Vec::new();

        // IPv4 routes
        if let Ok(content) = std::fs::read_to_string("/proc/net/route") {
            for line in content.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 11 {
                    let dest = u32::from_str_radix(parts[1], 16).unwrap_or(0);
                    let gateway = u32::from_str_radix(parts[2], 16).unwrap_or(0);
                    let flags = u32::from_str_radix(parts[3], 16).unwrap_or(0);
                    let metric = parts[6].parse().unwrap_or(0);
                    let mask = u32::from_str_radix(parts[7], 16).unwrap_or(0);

                    let prefix_len = mask.count_ones() as u8;
                    let network = IpNet::V4(Ipv4Net::new(Ipv4Addr::from(dest.to_be()), prefix_len).unwrap());

                    routes.push(RouteInfo {
                        network,
                        gateway: if gateway != 0 { Some(IpAddr::V4(Ipv4Addr::from(gateway.to_be()))) } else { None },
                        interface: parts[0].to_string(),
                        metric,
                        protocol: RouteProtocol::Kernel,
                        scope: if flags & 1 != 0 { RouteScope::Link } else { RouteScope::Global },
                    });
                }
            }
        }

        // IPv6 routes
        if let Ok(content) = std::fs::read_to_string("/proc/net/ipv6_route") {
            for line in content.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 11 {
                    let dest = parts[0];
                    let dest_addr = Ipv6Addr::from([
                        u8::from_str_radix(&dest[0..2], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[2..4], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[4..6], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[6..8], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[8..10], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[10..12], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[12..14], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[14..16], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[16..18], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[18..20], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[20..22], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[22..24], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[24..26], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[26..28], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[28..30], 16).unwrap_or(0),
                        u8::from_str_radix(&dest[30..32], 16).unwrap_or(0),
                    ]);
                    let prefix_len = u8::from_str_radix(parts[1], 16).unwrap_or(128);
                    let network = IpNet::V6(Ipv6Net::new(dest_addr, prefix_len).unwrap());

                    let gateway = parts[2];
                    let gw_addr = if gateway != "00000000000000000000000000000000" {
                        Some(IpAddr::V6(Ipv6Addr::from([
                            u8::from_str_radix(&gateway[0..2], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[2..4], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[4..6], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[6..8], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[8..10], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[10..12], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[12..14], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[14..16], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[16..18], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[18..20], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[20..22], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[22..24], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[24..26], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[26..28], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[28..30], 16).unwrap_or(0),
                            u8::from_str_radix(&gateway[30..32], 16).unwrap_or(0),
                        ])))
                    } else {
                        None
                    };

                    routes.push(RouteInfo {
                        network,
                        gateway,
                        interface: parts[3].to_string(),
                        metric: parts[4].parse().unwrap_or(0),
                        protocol: RouteProtocol::Kernel,
                        scope: RouteScope::Global,
                    });
                }
            }
        }

        Ok(routes)
    }

    /// Flush all addresses on interface
    pub fn flush_addresses(&self, interface: &str) -> Result<()> {
        let addresses = self.get_addresses(interface)?;
        for (addr, prefix) in addresses {
            self.remove_address(interface, addr, prefix)?;
        }
        Ok(())
    }

    /// Flush all routes for interface
    pub fn flush_routes(&self, interface: &str) -> Result<()> {
        let routes = self.get_routes()?;
        for route in routes {
            if route.interface == interface {
                self.remove_route(route.network, route.gateway, Some(interface))?;
            }
        }
        Ok(())
    }
}

/// Route information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteInfo {
    pub network: IpNet,
    pub gateway: Option<IpAddr>,
    pub interface: String,
    pub metric: u32,
    pub protocol: RouteProtocol,
    pub scope: RouteScope,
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
pub enum RouteScope {
    Global,
    Link,
    Host,
    Site,
}

/// IP configuration for an interface
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub addresses: Vec<IpAddressConfig>,
    pub routes: Vec<RouteConfig>,
    pub dns: Vec<IpAddr>,
    pub dns_search: Vec<String>,
    pub dns_options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAddressConfig {
    pub address: IpAddr,
    pub prefix_len: u8,
    pub peer: Option<IpAddr>,
    pub label: Option<String>,
    pub scope: IpAddressScope,
    pub dynamic: bool,
    pub permanent: bool,
    pub deprecated: bool,
    pub tentative: bool,
    pub dad_failed: bool,
    pub preferred_lft: Option<u32>,
    pub valid_lft: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IpAddressScope {
    Global,
    Link,
    Host,
    Site,
    Compat,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    pub network: IpNet,
    pub gateway: Option<IpAddr>,
    pub interface: Option<String>,
    pub metric: Option<u32>,
    pub table: Option<u32>,
    pub scope: RouteScope,
    pub protocol: RouteProtocol,
    pub src: Option<IpAddr>,
    pub mtu: Option<u32>,
    pub window: Option<u32>,
    pub rtt: Option<u32>,
    pub rttvar: Option<u32>,
    pub hoplimit: Option<u32>,
}

/// Apply IP configuration to interface
pub fn apply_ip_config(interface: &str, config: &IpConfig, ip_manager: &IpManager) -> Result<()> {
    // Flush existing
    ip_manager.flush_addresses(interface)?;
    ip_manager.flush_routes(interface)?;

    // Add addresses
    for addr in &config.addresses {
        ip_manager.add_address(interface, addr.address, addr.prefix_len)?;
    }

    // Add routes
    for route in &config.routes {
        ip_manager.add_route(route.network, route.gateway, route.interface.as_deref(), route.metric)?;
    }

    Ok(())
}

/// Get current IP configuration for interface
pub fn get_ip_config(interface: &str, ip_manager: &IpManager) -> Result<IpConfig> {
    let addresses = ip_manager.get_addresses(interface)?;
    let routes = ip_manager.get_routes()?;

    let mut config = IpConfig {
        addresses: Vec::new(),
        routes: Vec::new(),
        dns: Vec::new(),
        dns_search: Vec::new(),
        dns_options: Vec::new(),
    };

    for (addr, prefix) in addresses {
        config.addresses.push(IpAddressConfig {
            address: addr,
            prefix_len: prefix,
            peer: None,
            label: None,
            scope: IpAddressScope::Global,
            dynamic: true,
            permanent: false,
            deprecated: false,
            tentative: false,
            dad_failed: false,
            preferred_lft: None,
            valid_lft: None,
        });
    }

    for route in routes {
        if route.interface == interface {
            config.routes.push(RouteConfig {
                network: route.network,
                gateway: route.gateway,
                interface: Some(route.interface),
                metric: Some(route.metric),
                table: None,
                scope: route.scope,
                protocol: route.protocol,
                src: None,
                mtu: None,
                window: None,
                rtt: None,
                rttvar: None,
                hoplimit: None,
            });
        }
    }

    Ok(config)
}