use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub name: String,
    pub exists: bool,
    pub enabled: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub status: String,
    pub log_status: Option<String>,
    pub description: Option<String>,
}

impl Service {
    pub fn detailed_status(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Service: {}\n", self.name));
        out.push_str(&format!("  Exists:     {}\n", if self.exists { "yes" } else { "no" }));
        out.push_str(&format!("  Enabled:    {}\n", if self.enabled { "yes" } else { "no" }));
        out.push_str(&format!("  Running:    {}\n", if self.running { "yes" } else { "no" }));
        out.push_str(&format!("  Status:     {}\n", self.status));
        
        if let Some(pid) = self.pid {
            out.push_str(&format!("  PID:        {}\n", pid));
        }
        
        if let Some(log_status) = &self.log_status {
            out.push_str(&format!("  Log Status: {}\n", log_status));
        }
        
        if let Some(desc) = &self.description {
            out.push_str(&format!("  Description: {}\n", desc));
        }
        
        out
    }
}

impl fmt::Display for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status_char = if self.running { "●" } else { "○" };
        let enabled_char = if self.enabled { "✓" } else { "✗" };
        
        write!(f, "{} {} {} {:<30} {}", 
            status_char, 
            enabled_char, 
            self.status,
            self.name,
            self.description.as_deref().unwrap_or("")
        )
    }
}