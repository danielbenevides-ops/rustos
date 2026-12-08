use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupInfo {
    pub name: String,
    pub gid: u32,
    pub members: Vec<String>,
    pub system: bool,
}

pub struct GroupManager;

impl GroupManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_groups(&self) -> Result<Vec<GroupInfo>> {
        let mut groups = Vec::new();
        
        let content = fs::read_to_string("/etc/group")?;
        for line in content.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 3 {
                let name = parts[0].to_string();
                let gid = parts[2].parse().unwrap_or(0);
                let members: Vec<String> = if parts.len() > 3 && !parts[3].is_empty() {
                    parts[3].split(',').map(|s| s.to_string()).collect()
                } else {
                    Vec::new()
                };
                
                // Check if system group (GID < 1000 typically)
                let system = gid < 1000;

                groups.push(GroupInfo {
                    name,
                    gid,
                    members,
                    system,
                });
            }
        }

        groups.sort_by(|a, b| a.gid.cmp(&b.gid));
        Ok(groups)
    }

    pub fn get_group(&self, name: &str) -> Result<GroupInfo> {
        let content = fs::read_to_string("/etc/group")?;
        for line in content.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 3 && parts[0] == name {
                let gid = parts[2].parse().unwrap_or(0);
                let members: Vec<String> = if parts.len() > 3 && !parts[3].is_empty() {
                    parts[3].split(',').map(|s| s.to_string()).collect()
                } else {
                    Vec::new()
                };
                
                return Ok(GroupInfo {
                    name: name.to_string(),
                    gid,
                    members,
                    system: gid < 1000,
                });
            }
        }
        
        anyhow::bail!("Group '{}' not found", name);
    }

    pub fn add_group(&self, name: &str, gid: Option<u32>, system: bool) -> Result<()> {
        let mut args = vec!["groupadd"];
        
        if system {
            args.push("-r");
        }
        
        if let Some(gid) = gid {
            args.extend(["-g", &gid.to_string()]);
        }
        
        args.push(name);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run groupadd")?;

        if !output.status.success() {
            anyhow::bail!("groupadd failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn delete_group(&self, name: &str) -> Result<()> {
        let output = Command::new("groupdel")
            .arg(name)
            .output()
            .context("Failed to run groupdel")?;

        if !output.status.success() {
            anyhow::bail!("groupdel failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn modify_group(&self, name: &str, new_name: Option<&str>, gid: Option<u32>) -> Result<()> {
        let mut args = vec!["groupmod"];
        
        if let Some(new_name) = new_name {
            args.extend(["-n", new_name]);
        }
        
        if let Some(gid) = gid {
            args.extend(["-g", &gid.to_string()]);
        }
        
        args.push(name);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run groupmod")?;

        if !output.status.success() {
            anyhow::bail!("groupmod failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn add_user_to_group(&self, group: &str, user: &str) -> Result<()> {
        let output = Command::new("gpasswd")
            .args(["-a", user, group])
            .output()
            .context("Failed to run gpasswd")?;

        if !output.status.success() {
            anyhow::bail!("gpasswd -a failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn remove_user_from_group(&self, group: &str, user: &str) -> Result<()> {
        let output = Command::new("gpasswd")
            .args(["-d", user, group])
            .output()
            .context("Failed to run gpasswd")?;

        if !output.status.success() {
            anyhow::bail!("gpasswd -d failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }
}

impl fmt::Display for GroupInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<20} {:<6} {}", self.name, self.gid, self.members.join(", "))
    }
}

impl GroupInfo {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Group: {}\n", self.name));
        out.push_str(&format!("  GID:     {}\n", self.gid));
        out.push_str(&format!("  System:  {}\n", if self.system { "Yes" } else { "No" }));
        out.push_str(&format!("  Members: {}\n", if self.members.is_empty() { "(none)" } else { &self.members.join(", ") }));
        out
    }
}

use std::fmt;