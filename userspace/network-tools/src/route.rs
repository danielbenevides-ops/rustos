//! route - Show / manipulate IP routing table

use anyhow::{Context, Result};
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "route", about = "Show / manipulate IP routing table")]
pub struct Route {
    /// Show routing table
    #[arg(short = 'n', long = "numeric")]
    numeric: bool,
    
    /// Show IPv6 routes
    #[arg(short = '6', long = "inet6")]
    inet6: bool,
    
    /// Show IPv4 routes
    #[arg(short = '4', long = "inet")]
    inet: bool,
    
    /// Add route
    #[arg(short = 'a', long = "add")]
    add: bool,
    
    /// Delete route
    #[arg(short = 'd', long = "delete")]
    delete: bool,
    
    /// Target network
    #[arg()]
    target: Option<String>,
    
    /// Gateway
    #[arg(long = "gw")]
    gateway: Option<String>,
    
    /// Netmask
    #[arg(long = "netmask")]
    netmask: Option<String>,
    
    /// Interface
    #[arg(long = "dev")]
    dev: Option<String>,
    
    /// Metric
    #[arg(long = "metric")]
    metric: Option<u32>,
    
    /// Host route
    #[arg(long = "host")]
    host: bool,
    
    /// Net route
    #[arg(long = "net")]
    net: bool,
}

impl Route {
    pub fn run(&self) -> Result<()> {
        if self.add {
            self.add_route()?;
        } else if self.delete {
            self.delete_route()?;
        } else {
            self.show_routes()?;
        }
        
        Ok(())
    }
    
    fn show_routes(&self) -> Result<()> {
        println!("Kernel IP routing table");
        if self.numeric {
            println!("Destination     Gateway         Genmask         Flags Metric Ref    Use Iface");
        } else {
            println!("Destination     Gateway         Genmask         Flags Metric Ref    Use Iface");
        }
        
        // Read from /proc/net/route
        let routes = self.read_routes()?;
        
        for route in routes {
            println!("{:<15} {:<15} {:<15} {:<5} {:<6} {:<4} {:<6} {}",
                route.destination,
                route.gateway,
                route.netmask,
                route.flags,
                route.metric,
                route.refcnt,
                route.use_,
                route.iface
            );
        }
        
        Ok(())
    }
    
    fn read_routes(&self) -> Result<Vec<RouteEntry>> {
        let mut routes = Vec::new();
        
        let content = std::fs::read_to_string("/proc/net/route")?;
        for line in content.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 11 {
                let destination = if self.numeric {
                    self.hex_to_ip(parts[1])
                } else {
                    parts[1].to_string()
                };
                
                let gateway = if self.numeric {
                    self.hex_to_ip(parts[2])
                } else {
                    parts[2].to_string()
                };
                
                let flags = self.parse_flags(parts[3].parse::<u32>().unwrap_or(0));
                let netmask = if self.numeric {
                    self.hex_to_ip(parts[7])
                } else {
                    parts[7].to_string()
                };
                
                routes.push(RouteEntry {
                    destination,
                    gateway,
                    netmask,
                    flags,
                    metric: parts[6].parse().unwrap_or(0),
                    refcnt: parts[4].parse().unwrap_or(0),
                    use_: parts[5].parse().unwrap_or(0),
                    iface: parts[0].to_string(),
                });
            }
        }
        
        Ok(routes)
    }
    
    fn hex_to_ip(&self, hex: &str) -> String {
        if hex == "00000000" {
            return "0.0.0.0".to_string();
        }
        let bytes = hex::decode(hex).unwrap_or_default();
        if bytes.len() == 4 {
            format!("{}.{}.{}.{}", bytes[3], bytes[2], bytes[1], bytes[0])
        } else {
            hex.to_string()
        }
    }
    
    fn parse_flags(&self, flags: u32) -> String {
        let mut result = String::new();
        if flags & 0x1 != 0 { result.push('U'); } // Up
        if flags & 0x2 != 0 { result.push('G'); } // Gateway
        if flags & 0x4 != 0 { result.push('H'); } // Host
        if flags & 0x8 != 0 { result.push('R'); } // Reinstate
        if flags & 0x10 != 0 { result.push('D'); } // Dynamic
        if flags & 0x20 != 0 { result.push('M'); } // Modified
        result
    }
    
    fn add_route(&self) -> Result<()> {
        println!("Adding route (not fully implemented)");
        Ok(())
    }
    
    fn delete_route(&self) -> Result<()> {
        println!("Deleting route (not fully implemented)");
        Ok(())
    }
}

#[derive(Debug)]
struct RouteEntry {
    destination: String,
    gateway: String,
    netmask: String,
    flags: String,
    metric: u32,
    refcnt: u32,
    use_: u32,
    iface: String,
}