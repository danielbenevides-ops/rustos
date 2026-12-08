//! hostname - Show or set system hostname

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::os::unix::process::CommandExt;
use std::process::Command;

#[derive(Parser, Debug)]
#[command(name = "hostname", about = "Show or set system hostname")]
pub struct Hostname {
    /// Show FQDN
    #[arg(short = 'f', long = "fqdn")]
    fqdn: bool,
    
    /// Show all FQDNs
    #[arg(short = 'A', long = "all-fqdns")]
    all_fqdns: bool,
    
    /// Show alias
    #[arg(short = 'a', long = "alias")]
    alias: bool,
    
    /// Show short name
    #[arg(short = 's', long = "short")]
    short: bool,
    
    /// Show domain name
    #[arg(short = 'd', long = "domain")]
    domain: bool,
    
    /// Show IP addresses
    #[arg(short = 'i', long = "ip-address")]
    ip_address: bool,
    
    /// Show all IP addresses
    #[arg(short = 'I', long = "all-ip-addresses")]
    all_ip_addresses: bool,
    
    /// Set hostname
    #[arg()]
    name: Option<String>,
    
    /// Read hostname from file
    #[arg(short = 'F', long = "file")]
    file: Option<String>,
}

impl Hostname {
    pub fn run(&self) -> Result<()> {
        if let Some(name) = &self.name {
            self.set_hostname(name)?;
        } else if let Some(file) = &self.file {
            let content = fs::read_to_string(file)?;
            self.set_hostname(content.trim())?;
        } else {
            self.show_hostname()?;
        }
        
        Ok(())
    }
    
    fn show_hostname(&self) -> Result<()> {
        let hostname = self.get_hostname()?;
        
        if self.fqdn || self.all_fqdns {
            println!("{}", self.get_fqdn(&hostname)?);
        } else if self.alias {
            println!("{}", self.get_aliases()?);
        } else if self.short {
            println!("{}", self.get_short_name(&hostname)?);
        } else if self.domain {
            println!("{}", self.get_domain(&hostname)?);
        } else if self.ip_address || self.all_ip_addresses {
            println!("{}", self.get_ip_addresses()?);
        } else {
            println!("{}", hostname);
        }
        
        Ok(())
    }
    
    fn get_hostname(&self) -> Result<String> {
        // Try /etc/hostname first
        if let Ok(content) = fs::read_to_string("/etc/hostname") {
            let name = content.trim().to_string();
            if !name.is_empty() {
                return Ok(name);
            }
        }
        
        // Fallback to system call
        let mut buf = vec![0u8; 256];
        unsafe {
            libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len());
        }
        Ok(String::from_utf8_lossy(&buf).trim_end_matches('\0').to_string())
    }
    
    fn get_fqdn(&self, hostname: &str) -> Result<String> {
        // Try to get FQDN from /etc/hosts or DNS
        let content = fs::read_to_string("/etc/hosts")?;
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                for part in &parts[1..] {
                    if part == hostname || part.starts_with(&format!("{}.", hostname)) {
                        return Ok(part.to_string());
                    }
                }
            }
        }
        Ok(hostname.to_string())
    }
    
    fn get_aliases(&self) -> Result<String> {
        let content = fs::read_to_string("/etc/hosts")?;
        let hostname = self.get_hostname()?;
        
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[1] == hostname {
                return Ok(parts[2..].join(" "));
            }
        }
        
        Ok(String::new())
    }
    
    fn get_short_name(&self, hostname: &str) -> Result<String> {
        Ok(hostname.split('.').next().unwrap_or(hostname).to_string())
    }
    
    fn get_domain(&self, hostname: &str) -> Result<String> {
        let parts: Vec<&str> = hostname.split('.').collect();
        if parts.len() > 1 {
            Ok(parts[1..].join("."))
        } else {
            Ok(String::new())
        }
    }
    
    fn get_ip_addresses(&self) -> Result<String> {
        use std::net::ToSocketAddrs;
        
        let hostname = self.get_hostname()?;
        let addrs: Vec<_> = format!("{}:0", hostname).to_socket_addrs()?.collect();
        
        let ips: Vec<String> = addrs.iter()
            .map(|a| a.ip().to_string())
            .collect();
        
        Ok(ips.join(" "))
    }
    
    fn set_hostname(&self, name: &str) -> Result<()> {
        // Write to /etc/hostname
        fs::write("/etc/hostname", name)?;
        
        // Set kernel hostname
        let cname = std::ffi::CString::new(name)?;
        let result = unsafe { libc::sethostname(cname.as_ptr(), name.len()) };
        if result != 0 {
            return Err(anyhow::anyhow!("Failed to set hostname"));
        }
        
        Ok(())
    }
}