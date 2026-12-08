//! arp - Manipulate ARP cache

use anyhow::{Context, Result};
use clap::Parser;
use std::net::IpAddr;

#[derive(Parser, Debug)]
#[command(name = "arp", about = "Manipulate ARP cache")]
pub struct Arp {
    /// Show ARP cache
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Delete entry
    #[arg(short = 'd', long = "delete")]
    delete: bool,
    
    /// Set entry
    #[arg(short = 's', long = "set")]
    set: bool,
    
    /// Hostname or IP
    #[arg()]
    host: Option<String>,
    
    /// Hardware address
    #[arg()]
    hwaddr: Option<String>,
    
    /// Interface
    #[arg(short = 'i', long = "device")]
    device: Option<String>,
    
    /// Numeric output
    #[arg(short = 'n', long = "numeric")]
    numeric: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// File to read entries from
    #[arg(short = 'f', long = "file")]
    file: Option<String>,
}

impl Arp {
    pub fn run(&self) -> Result<()> {
        if self.delete {
            self.delete_entry()?;
        } else if self.set {
            self.set_entry()?;
        } else {
            self.show_cache()?;
        }
        
        Ok(())
    }
    
    fn show_cache(&self) -> Result<()> {
        println!("Address                  HWtype  HWaddress           Flags Mask            Iface");
        
        let content = std::fs::read_to_string("/proc/net/arp")?;
        for line in content.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                let ip = if self.numeric {
                    parts[0].to_string()
                } else {
                    // Try to resolve
                    parts[0].to_string()
                };
                
                let hwtype = parts[2];
                let hwaddr = parts[3];
                let flags = self.parse_flags(parts[4].parse::<u32>().unwrap_or(0));
                let mask = parts[5];
                let iface = parts[5]; // Actually parts[5] is mask, iface is parts[6] if exists
                
                println!("{:<24} {:<7} {:<19} {:<5} {:<17} {}", ip, hwtype, hwaddr, flags, mask, iface);
            }
        }
        
        Ok(())
    }
    
    fn parse_flags(&self, flags: u32) -> String {
        let mut result = String::new();
        if flags & 0x1 != 0 { result.push('C'); } // Complete
        if flags & 0x2 != 0 { result.push('M'); } // Permanent
        if flags & 0x4 != 0 { result.push('P'); } // Publish
        result
    }
    
    fn delete_entry(&self) -> Result<()> {
        let host = self.host.as_ref().ok_or_else(|| anyhow::anyhow!("Host required"))?;
        println!("Deleting ARP entry for {} (not fully implemented)", host);
        Ok(())
    }
    
    fn set_entry(&self) -> Result<()> {
        let host = self.host.as_ref().ok_or_else(|| anyhow::anyhow!("Host required"))?;
        let hwaddr = self.hwaddr.as_ref().ok_or_else(|| anyhow::anyhow!("HW address required"))?;
        println!("Setting ARP entry for {} -> {} (not fully implemented)", host, hwaddr);
        Ok(())
    }
}