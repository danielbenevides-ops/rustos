//! ip - Show / manipulate routing, devices, policy routing and tunnels

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::io::AsRawFd;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use nix::sys::socket::{self, AddressFamily, MsgFlags, SockFlag, SockType};
use nix::unistd::close;
use rtnetlink::{new_connection, Handle, IpVersion};
use ipnet::{Ipv4Net, Ipv6Net};
use macaddr::MacAddr;

#[derive(Parser, Debug)]
#[command(name = "ip", about = "Show / manipulate routing, devices, policy routing and tunnels")]
pub struct Ip {
    #[command(subcommand)]
    command: IpCommand,
}

#[derive(Subcommand, Debug)]
enum IpCommand {
    /// Network device configuration
    Link(LinkCommand),
    /// Address management
    Address(AddressCommand),
    /// Routing table management
    Route(RouteCommand),
    /// Neighbor/ARP table management
    Neigh(NeighCommand),
    /// Tunnel management
    Tunnel(TunnelCommand),
    /// Monitor netlink messages
    Monitor,
}

#[derive(Parser, Debug)]
struct LinkCommand {
    #[command(subcommand)]
    action: LinkAction,
}

#[derive(Subcommand, Debug)]
enum LinkAction {
    /// List network devices
    List {
        /// Device name
        #[arg()]
        device: Option<String>,
    },
    /// Set device attributes
    Set {
        /// Device name
        device: String,
        /// Bring interface up
        #[arg(long)]
        up: bool,
        /// Bring interface down
        #[arg(long)]
        down: bool,
        /// Set MTU
        #[arg(long)]
        mtu: Option<u32>,
        /// Set MAC address
        #[arg(long)]
        address: Option<String>,
        /// Set device name
        #[arg(long)]
        name: Option<String>,
        /// Set master device
        #[arg(long)]
        master: Option<String>,
        /// Set promiscuous mode
        #[arg(long)]
        promisc: bool,
        /// Set allmulticast mode
        #[arg(long)]
        allmulticast: bool,
    },
    /// Add virtual device
    Add {
        /// Device name
        name: String,
        /// Device type
        #[arg(long)]
        type_: String,
        /// Additional parameters
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Delete virtual device
    Delete {
        /// Device name
        name: String,
    },
}

#[derive(Parser, Debug)]
struct AddressCommand {
    #[command(subcommand)]
    action: AddressAction,
}

#[derive(Subcommand, Debug)]
enum AddressAction {
    /// List addresses
    List {
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
        /// Address family
        #[arg(short = '4', long)]
        inet: bool,
        #[arg(short = '6', long)]
        inet6: bool,
    },
    /// Add address
    Add {
        /// Address with prefix (e.g., 192.168.1.1/24)
        address: String,
        /// Device name
        #[arg(short, long)]
        dev: String,
        /// Broadcast address
        #[arg(long)]
        broadcast: Option<String>,
        /// Scope
        #[arg(long)]
        scope: Option<String>,
        /// Label
        #[arg(long)]
        label: Option<String>,
    },
    /// Delete address
    Delete {
        /// Address with prefix
        address: String,
        /// Device name
        #[arg(short, long)]
        dev: String,
    },
    /// Flush addresses
    Flush {
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
        /// Address family
        #[arg(short = '4', long)]
        inet: bool,
        #[arg(short = '6', long)]
        inet6: bool,
    },
}

#[derive(Parser, Debug)]
struct RouteCommand {
    #[command(subcommand)]
    action: RouteAction,
}

#[derive(Subcommand, Debug)]
enum RouteAction {
    /// List routes
    List {
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
        /// Address family
        #[arg(short = '4', long)]
        inet: bool,
        #[arg(short = '6', long)]
        inet6: bool,
        /// Show routing table
        #[arg(long)]
        table: Option<String>,
    },
    /// Add route
    Add {
        /// Destination (e.g., 192.168.1.0/24 or default)
        destination: String,
        /// Gateway
        #[arg(long)]
        via: Option<String>,
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
        /// Source address
        #[arg(long)]
        src: Option<String>,
        /// Metric
        #[arg(long)]
        metric: Option<u32>,
        /// Scope
        #[arg(long)]
        scope: Option<String>,
        /// Table
        #[arg(long)]
        table: Option<String>,
    },
    /// Delete route
    Delete {
        /// Destination
        destination: String,
        /// Gateway
        #[arg(long)]
        via: Option<String>,
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
    },
    /// Get route
    Get {
        /// Destination address
        address: String,
        /// Source address
        #[arg(long)]
        from: Option<String>,
        /// Output interface
        #[arg(long)]
        oif: Option<String>,
    },
}

#[derive(Parser, Debug)]
struct NeighCommand {
    #[command(subcommand)]
    action: NeighAction,
}

#[derive(Subcommand, Debug)]
enum NeighAction {
    /// List neighbors
    List {
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
        /// Address family
        #[arg(short = '4', long)]
        inet: bool,
        #[arg(short = '6', long)]
        inet6: bool,
    },
    /// Add neighbor
    Add {
        /// IP address
        address: String,
        /// MAC address
        #[arg(long)]
        lladdr: String,
        /// Device name
        #[arg(short, long)]
        dev: String,
        /// State
        #[arg(long)]
        state: Option<String>,
    },
    /// Delete neighbor
    Delete {
        /// IP address
        address: String,
        /// Device name
        #[arg(short, long)]
        dev: String,
    },
    /// Flush neighbors
    Flush {
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
    },
}

#[derive(Parser, Debug)]
struct TunnelCommand {
    #[command(subcommand)]
    action: TunnelAction,
}

#[derive(Subcommand, Debug)]
enum TunnelAction {
    /// Add tunnel
    Add {
        /// Tunnel name
        name: String,
        /// Tunnel mode
        #[arg(long)]
        mode: String,
        /// Local address
        #[arg(long)]
        local: Option<String>,
        /// Remote address
        #[arg(long)]
        remote: Option<String>,
        /// TTL
        #[arg(long)]
        ttl: Option<u8>,
        /// Device name
        #[arg(short, long)]
        dev: Option<String>,
    },
    /// Delete tunnel
    Delete {
        /// Tunnel name
        name: String,
    },
    /// List tunnels
    List,
}

impl Ip {
    pub fn run(&self) -> Result<()> {
        match &self.command {
            IpCommand::Link(cmd) => self.run_link(cmd),
            IpCommand::Address(cmd) => self.run_address(cmd),
            IpCommand::Route(cmd) => self.run_route(cmd),
            IpCommand::Neigh(cmd) => self.run_neigh(cmd),
            IpCommand::Tunnel(cmd) => self.run_tunnel(cmd),
            IpCommand::Monitor => self.run_monitor(),
        }
    }
    
    fn run_link(&self, cmd: &LinkCommand) -> Result<()> {
        match &cmd.action {
            LinkAction::List { device } => self.list_links(device.as_deref()),
            LinkAction::Set { device, up, down, mtu, address, name, master, promisc, allmulticast } => {
                self.set_link(device, *up, *down, *mtu, address.as_deref(), name.as_deref(), master.as_deref(), *promisc, *allmulticast)
            }
            LinkAction::Add { name, type_, args } => self.add_link(name, type_, args),
            LinkAction::Delete { name } => self.delete_link(name),
        }
    }
    
    fn list_links(&self, device: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let mut links = handle.link().get().execute();
        
        let rt = tokio::runtime::Runtime::new()?;
        let links = rt.block_on(async {
            let mut result = Vec::new();
            while let Some(link) = links.next().await {
                result.push(link?);
            }
            Ok::<Vec<_>, anyhow::Error>(result)
        })?;
        
        for link in links {
            let name = link.header.if_name.clone();
            
            if let Some(dev) = device {
                if name != dev {
                    continue;
                }
            }
            
            let mut output = format!("{}: {}:", link.header.index, name);
            
            // Flags
            let mut flags = Vec::new();
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::UP) {
                flags.push("UP");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::BROADCAST) {
                flags.push("BROADCAST");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::MULTICAST) {
                flags.push("MULTICAST");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::LOOPBACK) {
                flags.push("LOOPBACK");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::RUNNING) {
                flags.push("RUNNING");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::NOARP) {
                flags.push("NOARP");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::PROMISC) {
                flags.push("PROMISC");
            }
            if link.header.flags.contains(rtnetlink::packet::link::LinkFlags::ALLMULTI) {
                flags.push("ALLMULTI");
            }
            output.push_str(&format!(" <{}>", flags.join(",")));
            
            // MTU
            if let Some(mtu) = link.mtu {
                output.push_str(&format!(" mtu {}", mtu));
            }
            
            // Link type
            output.push_str(&format!(" qdisc {}", link.qdisc.unwrap_or_default()));
            
            // State
            if let Some(state) = link.operstate {
                output.push_str(&format!(" state {}", state));
            }
            
            // MAC address
            if let Some(addr) = link.address {
                output.push_str(&format!(" link/{} {}", link.header.if_type, addr));
            }
            
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn set_link(
        &self,
        device: &str,
        up: bool,
        down: bool,
        mtu: Option<u32>,
        address: Option<&str>,
        name: Option<&str>,
        master: Option<&str>,
        promisc: bool,
        allmulticast: bool,
    ) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut req = handle.link().set(device);
            
            if up {
                req = req.up();
            }
            if down {
                req = req.down();
            }
            if let Some(mtu) = mtu {
                req = req.mtu(mtu);
            }
            if let Some(address) = address {
                let mac = address.parse::<MacAddr>()
                    .context("Invalid MAC address")?;
                req = req.address(mac.bytes());
            }
            if let Some(name) = name {
                req = req.name(name);
            }
            if let Some(master) = master {
                // Find master index
                let mut links = handle.link().get().execute();
                while let Some(link) = links.next().await {
                    let link = link?;
                    if link.header.if_name == master {
                        req = req.master(link.header.index);
                        break;
                    }
                }
            }
            if promisc {
                req = req.promisc();
            }
            if allmulticast {
                req = req.allmulticast();
            }
            
            req.execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn add_link(&self, name: &str, type_: &str, args: &[String]) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let link_type = match type_ {
                "dummy" => rtnetlink::packet::link::LinkType::Dummy,
                "veth" => rtnetlink::packet::link::LinkType::Veth,
                "bridge" => rtnetlink::packet::link::LinkType::Bridge,
                "vlan" => rtnetlink::packet::link::LinkType::Vlan,
                "macvlan" => rtnetlink::packet::link::LinkType::Macvlan,
                "ipvlan" => rtnetlink::packet::link::LinkType::Ipvlan,
                "vxlan" => rtnetlink::packet::link::LinkType::Vxlan,
                "gre" => rtnetlink::packet::link::LinkType::Gre,
                "gretap" => rtnetlink::packet::link::LinkType::Gretap,
                "sit" => rtnetlink::packet::link::LinkType::Sit,
                "ip6tnl" => rtnetlink::packet::link::LinkType::Ip6tnl,
                "wireguard" => rtnetlink::packet::link::LinkType::Wireguard,
                _ => return Err(anyhow::anyhow!("Unknown link type: {}", type_)),
            };
            
            handle.link().add(link_type, name).execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn delete_link(&self, name: &str) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            handle.link().delete(name).execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn run_address(&self, cmd: &AddressCommand) -> Result<()> {
        match &cmd.action {
            AddressAction::List { dev, inet, inet6 } => self.list_addresses(dev.as_deref(), *inet, *inet6),
            AddressAction::Add { address, dev, broadcast, scope, label } => {
                self.add_address(address, dev, broadcast.as_deref(), scope.as_deref(), label.as_deref())
            }
            AddressAction::Delete { address, dev } => self.delete_address(address, dev),
            AddressAction::Flush { dev, inet, inet6 } => self.flush_addresses(dev.as_deref(), *inet, *inet6),
        }
    }
    
    fn list_addresses(&self, dev: Option<&str>, inet: bool, inet6: bool) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let mut addrs = handle.address().get().execute();
        
        let rt = tokio::runtime::Runtime::new()?;
        let addrs = rt.block_on(async {
            let mut result = Vec::new();
            while let Some(addr) = addrs.next().await {
                result.push(addr?);
            }
            Ok::<Vec<_>, anyhow::Error>(result)
        })?;
        
        for addr in addrs {
            let name = addr.header.if_name.clone();
            
            if let Some(d) = dev {
                if name != d {
                    continue;
                }
            }
            
            // Check address family
            let family = match addr.header.prefix_len {
                0..=32 => {
                    if inet6 { continue; }
                    AddressFamily::Inet
                }
                33..=128 => {
                    if inet { continue; }
                    AddressFamily::Inet6
                }
                _ => continue,
            };
            
            let prefix_len = addr.header.prefix_len;
            let ip_addr = match addr.address {
                Some(rtnetlink::packet::nlas::address::AddressPayload::Inet(addr)) => {
                    IpAddr::V4(addr)
                }
                Some(rtnetlink::packet::nlas::address::AddressPayload::Inet6(addr)) => {
                    IpAddr::V6(addr)
                }
                _ => continue,
            };
            
            let mut output = format!("{}: {} {}/{}", addr.header.index, name, ip_addr, prefix_len);
            
            if let Some(broadcast) = addr.broadcast {
                output.push_str(&format!(" brd {}", broadcast));
            }
            
            if let Some(scope) = addr.scope {
                output.push_str(&format!(" scope {}", scope));
            }
            
            if let Some(label) = addr.label {
                output.push_str(&format!(" label {}", label));
            }
            
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn add_address(&self, address: &str, dev: &str, broadcast: Option<&str>, scope: Option<&str>, label: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        // Parse address
        let ip_net = address.parse::<ipnet::IpNet>()?;
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut req = handle.address().add(dev, ip_net);
            
            if let Some(broadcast) = broadcast {
                let ip = broadcast.parse::<IpAddr>()?;
                req = req.broadcast(ip);
            }
            
            if let Some(scope) = scope {
                let scope_val = match scope {
                    "global" => rtnetlink::packet::nlas::address::Scope::Global,
                    "site" => rtnetlink::packet::nlas::address::Scope::Site,
                    "link" => rtnetlink::packet::nlas::address::Scope::Link,
                    "host" => rtnetlink::packet::nlas::address::Scope::Host,
                    _ => return Err(anyhow::anyhow!("Invalid scope")),
                };
                req = req.scope(scope_val);
            }
            
            if let Some(label) = label {
                req = req.label(label);
            }
            
            req.execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn delete_address(&self, address: &str, dev: &str) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let ip_net = address.parse::<ipnet::IpNet>()?;
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            handle.address().delete(dev, ip_net).execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn flush_addresses(&self, dev: Option<&str>, inet: bool, inet6: bool) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut addrs = handle.address().get().execute();
            
            while let Some(addr) = addrs.next().await {
                let addr = addr?;
                
                if let Some(d) = dev {
                    if addr.header.if_name != d {
                        continue;
                    }
                }
                
                // Check address family
                let family_match = match addr.header.prefix_len {
                    0..=32 => inet || (!inet && !inet6),
                    33..=128 => inet6 || (!inet && !inet6),
                    _ => false,
                };
                
                if family_match {
                    handle.address().delete(&addr.header.if_name, addr.address.unwrap().into()).execute().await?;
                }
            }
            
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn run_route(&self, cmd: &RouteCommand) -> Result<()> {
        match &cmd.action {
            RouteAction::List { dev, inet, inet6, table } => self.list_routes(dev.as_deref(), *inet, *inet6, table.as_deref()),
            RouteAction::Add { destination, via, dev, src, metric, scope, table } => {
                self.add_route(destination, via.as_deref(), dev.as_deref(), src.as_deref(), *metric, scope.as_deref(), table.as_deref())
            }
            RouteAction::Delete { destination, via, dev } => self.delete_route(destination, via.as_deref(), dev.as_deref()),
            RouteAction::Get { address, from, oif } => self.get_route(address, from.as_deref(), oif.as_deref()),
        }
    }
    
    fn list_routes(&self, dev: Option<&str>, inet: bool, inet6: bool, table: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let mut routes = handle.route().get().execute();
        
        let rt = tokio::runtime::Runtime::new()?;
        let routes = rt.block_on(async {
            let mut result = Vec::new();
            while let Some(route) = routes.next().await {
                result.push(route?);
            }
            Ok::<Vec<_>, anyhow::Error>(result)
        })?;
        
        let table_id = table.and_then(|t| t.parse::<u32>().ok()).unwrap_or(rtnetlink::constants::RT_TABLE_MAIN);
        
        for route in routes {
            if route.header.table != table_id {
                continue;
            }
            
            // Check address family
            let family_match = match route.header.family {
                AddressFamily::Inet => inet || (!inet && !inet6),
                AddressFamily::Inet6 => inet6 || (!inet && !inet6),
                _ => false,
            };
            
            if !family_match {
                continue;
            }
            
            if let Some(d) = dev {
                if let Some(oif) = route.oif {
                    if oif.to_string() != d {
                        continue;
                    }
                } else {
                    continue;
                }
            }
            
            let mut output = String::new();
            
            // Destination
            if let Some(dst) = route.destination {
                output.push_str(&format!("{}", dst));
            } else {
                output.push_str("default");
            }
            
            // Gateway
            if let Some(gw) = route.gateway {
                output.push_str(&format!(" via {}", gw));
            }
            
            // Device
            if let Some(oif) = route.oif {
                output.push_str(&format!(" dev {}", oif));
            }
            
            // Source
            if let Some(src) = route.src {
                output.push_str(&format!(" src {}", src));
            }
            
            // Metric
            if let Some(metric) = route.metric {
                output.push_str(&format!(" metric {}", metric));
            }
            
            // Scope
            if let Some(scope) = route.scope {
                output.push_str(&format!(" scope {}", scope));
            }
            
            // Protocol
            if let Some(proto) = route.protocol {
                output.push_str(&format!(" proto {}", proto));
            }
            
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn add_route(
        &self,
        destination: &str,
        via: Option<&str>,
        dev: Option<&str>,
        src: Option<&str>,
        metric: Option<u32>,
        scope: Option<&str>,
        table: Option<&str>,
    ) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut req = handle.route().add();
            
            // Parse destination
            if destination == "default" {
                req = req.destination_prefix_len(0);
            } else {
                let ip_net = destination.parse::<ipnet::IpNet>()?;
                req = req.destination_prefix_len(ip_net.prefix_len());
            }
            
            if let Some(via) = via {
                let ip = via.parse::<IpAddr>()?;
                req = req.gateway(ip);
            }
            
            if let Some(dev) = dev {
                req = req.oif(dev);
            }
            
            if let Some(src) = src {
                let ip = src.parse::<IpAddr>()?;
                req = req.src(ip);
            }
            
            if let Some(metric) = metric {
                req = req.metric(metric);
            }
            
            if let Some(scope) = scope {
                let scope_val = match scope {
                    "global" => rtnetlink::packet::nlas::route::Scope::Global,
                    "site" => rtnetlink::packet::nlas::route::Scope::Site,
                    "link" => rtnetlink::packet::nlas::route::Scope::Link,
                    "host" => rtnetlink::packet::nlas::route::Scope::Host,
                    _ => return Err(anyhow::anyhow!("Invalid scope")),
                };
                req = req.scope(scope_val);
            }
            
            if let Some(table) = table {
                let table_id = table.parse::<u32>()?;
                req = req.table(table_id);
            }
            
            req.execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn delete_route(&self, destination: &str, via: Option<&str>, dev: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut req = handle.route().delete();
            
            if destination == "default" {
                req = req.destination_prefix_len(0);
            } else {
                let ip_net = destination.parse::<ipnet::IpNet>()?;
                req = req.destination_prefix_len(ip_net.prefix_len());
            }
            
            if let Some(via) = via {
                let ip = via.parse::<IpAddr>()?;
                req = req.gateway(ip);
            }
            
            if let Some(dev) = dev {
                req = req.oif(dev);
            }
            
            req.execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn get_route(&self, address: &str, from: Option<&str>, oif: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let ip = address.parse::<IpAddr>()?;
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut req = handle.route().get(ip);
            
            if let Some(from) = from {
                let ip = from.parse::<IpAddr>()?;
                req = req.src(ip);
            }
            
            if let Some(oif) = oif {
                req = req.oif(oif);
            }
            
            let route = req.execute().await?;
            
            let mut output = String::new();
            
            if let Some(dst) = route.destination {
                output.push_str(&format!("{}", dst));
            }
            
            if let Some(gw) = route.gateway {
                output.push_str(&format!(" via {}", gw));
            }
            
            if let Some(oif) = route.oif {
                output.push_str(&format!(" dev {}", oif));
            }
            
            if let Some(src) = route.src {
                output.push_str(&format!(" src {}", src));
            }
            
            if let Some(metric) = route.metric {
                output.push_str(&format!(" metric {}", metric));
            }
            
            println!("{}", output);
            
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn run_neigh(&self, cmd: &NeighCommand) -> Result<()> {
        match &cmd.action {
            NeighAction::List { dev, inet, inet6 } => self.list_neigh(dev.as_deref(), *inet, *inet6),
            NeighAction::Add { address, lladdr, dev, state } => self.add_neigh(address, lladdr, dev, state.as_deref()),
            NeighAction::Delete { address, dev } => self.delete_neigh(address, dev),
            NeighAction::Flush { dev } => self.flush_neigh(dev.as_deref()),
        }
    }
    
    fn list_neigh(&self, dev: Option<&str>, inet: bool, inet6: bool) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let mut neighs = handle.neigh().get().execute();
        
        let rt = tokio::runtime::Runtime::new()?;
        let neighs = rt.block_on(async {
            let mut result = Vec::new();
            while let Some(neigh) = neighs.next().await {
                result.push(neigh?);
            }
            Ok::<Vec<_>, anyhow::Error>(result)
        })?;
        
        for neigh in neighs {
            if let Some(d) = dev {
                if neigh.header.if_name != d {
                    continue;
                }
            }
            
            let family_match = match neigh.header.family {
                AddressFamily::Inet => inet || (!inet && !inet6),
                AddressFamily::Inet6 => inet6 || (!inet && !inet6),
                _ => false,
            };
            
            if !family_match {
                continue;
            }
            
            let mut output = format!("{}", neigh.destination.unwrap_or_default());
            
            if let Some(lladdr) = neigh.lladdr {
                output.push_str(&format!(" lladdr {}", lladdr));
            }
            
            if let Some(state) = neigh.state {
                output.push_str(&format!(" {}", state));
            }
            
            output.push_str(&format!(" dev {}", neigh.header.if_name));
            
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn add_neigh(&self, address: &str, lladdr: &str, dev: &str, state: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let ip = address.parse::<IpAddr>()?;
        let mac = lladdr.parse::<MacAddr>()?;
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut req = handle.neigh().add(dev, ip, mac.bytes());
            
            if let Some(state) = state {
                let state_val = match state {
                    "permanent" => rtnetlink::packet::nlas::neigh::State::Permanent,
                    "noarp" => rtnetlink::packet::nlas::neigh::State::Noarp,
                    "reachable" => rtnetlink::packet::nlas::neigh::State::Reachable,
                    "stale" => rtnetlink::packet::nlas::neigh::State::Stale,
                    _ => return Err(anyhow::anyhow!("Invalid state")),
                };
                req = req.state(state_val);
            }
            
            req.execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn delete_neigh(&self, address: &str, dev: &str) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let ip = address.parse::<IpAddr>()?;
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            handle.neigh().delete(dev, ip).execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn flush_neigh(&self, dev: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut neighs = handle.neigh().get().execute();
            
            while let Some(neigh) = neighs.next().await {
                let neigh = neigh?;
                
                if let Some(d) = dev {
                    if neigh.header.if_name != d {
                        continue;
                    }
                }
                
                handle.neigh().delete(&neigh.header.if_name, neigh.destination.unwrap()).execute().await?;
            }
            
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn run_tunnel(&self, cmd: &TunnelCommand) -> Result<()> {
        match &cmd.action {
            TunnelAction::Add { name, mode, local, remote, ttl, dev } => {
                self.add_tunnel(name, mode, local.as_deref(), remote.as_deref(), *ttl, dev.as_deref())
            }
            TunnelAction::Delete { name } => self.delete_tunnel(name),
            TunnelAction::List => self.list_tunnels(),
        }
    }
    
    fn add_tunnel(&self, name: &str, mode: &str, local: Option<&str>, remote: Option<&str>, ttl: Option<u8>, dev: Option<&str>) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let link_type = match mode {
                "ipip" => rtnetlink::packet::link::LinkType::Ipit,
                "sit" => rtnetlink::packet::link::LinkType::Sit,
                "gre" => rtnetlink::packet::link::LinkType::Gre,
                "vxlan" => rtnetlink::packet::link::LinkType::Vxlan,
                _ => return Err(anyhow::anyhow!("Unknown tunnel mode: {}", mode)),
            };
            
            let mut req = handle.link().add(link_type, name);
            
            if let Some(local) = local {
                let ip = local.parse::<IpAddr>()?;
                // Set local address
            }
            
            if let Some(remote) = remote {
                let ip = remote.parse::<IpAddr>()?;
                // Set remote address
            }
            
            if let Some(ttl) = ttl {
                // Set TTL
            }
            
            if let Some(dev) = dev {
                req = req.link(dev);
            }
            
            req.execute().await?;
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
    
    fn delete_tunnel(&self, name: &str) -> Result<()> {
        self.delete_link(name)
    }
    
    fn list_tunnels(&self) -> Result<()> {
        self.list_links(None)
    }
    
    fn run_monitor(&self) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            let mut events = handle.event().get().execute();
            
            while let Some(event) = events.next().await {
                let event = event?;
                println!("{:?}", event);
            }
            
            Ok::<(), anyhow::Error>(())
        })?;
        
        Ok(())
    }
}