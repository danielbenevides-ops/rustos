use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NftTable {
    pub family: String,
    pub name: String,
    pub handle: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NftChain {
    pub family: String,
    pub table: String,
    pub name: String,
    pub type_: String,
    pub hook: Option<String>,
    pub priority: Option<i32>,
    pub policy: String,
    pub handle: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NftRule {
    pub family: String,
    pub table: String,
    pub chain: String,
    pub handle: u64,
    pub expression: String,
}

pub struct NftablesManager;

impl NftablesManager {
    pub fn new() -> Self {
        Self
    }

    pub fn add_table(&self, family: &str, name: &str) -> Result<()> {
        let output = Command::new("nft")
            .args(["add", "table", family, name])
            .output()
            .context("Failed to run nft add table")?;

        if !output.status.success() {
            anyhow::bail!("nft add table failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn delete_table(&self, family: &str, name: &str) -> Result<()> {
        let output = Command::new("nft")
            .args(["delete", "table", family, name])
            .output()
            .context("Failed to run nft delete table")?;

        if !output.status.success() {
            anyhow::bail!("nft delete table failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_tables(&self) -> Result<Vec<NftTable>> {
        let output = Command::new("nft")
            .args(["list", "tables"])
            .output()
            .context("Failed to run nft list tables")?;

        if !output.status.success() {
            anyhow::bail!("nft list tables failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut tables = Vec::new();

        for line in stdout.lines() {
            // table ip filter
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 && parts[0] == "table" {
                tables.push(NftTable {
                    family: parts[1].to_string(),
                    name: parts[2].to_string(),
                    handle: None,
                });
            }
        }

        Ok(tables)
    }

    pub fn get_table(&self, family: &str, name: &str) -> Result<String> {
        let output = Command::new("nft")
            .args(["list", "table", family, name])
            .output()
            .context("Failed to run nft list table")?;

        if !output.status.success() {
            anyhow::bail!("nft list table failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn add_chain(&self, family: &str, table: &str, name: &str, type_: &str, hook: Option<&str>, priority: Option<i32>) -> Result<()> {
        let mut args = vec!["add", "chain", family, table, name, "{", "type", type_];
        
        if let Some(h) = hook {
            args.extend(["hook", h]);
        }
        
        if let Some(p) = priority {
            args.extend(["priority", &p.to_string()]);
        }
        
        args.push("; }");

        let output = Command::new("nft")
            .args(&args)
            .output()
            .context("Failed to run nft add chain")?;

        if !output.status.success() {
            anyhow::bail!("nft add chain failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn delete_chain(&self, family: &str, table: &str, name: &str) -> Result<()> {
        let output = Command::new("nft")
            .args(["delete", "chain", family, table, name])
            .output()
            .context("Failed to run nft delete chain")?;

        if !output.status.success() {
            anyhow::bail!("nft delete chain failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_chains(&self, family: &str, table: &str) -> Result<Vec<NftChain>> {
        let output = Command::new("nft")
            .args(["list", "chains", family, table])
            .output()
            .context("Failed to run nft list chains")?;

        if !output.status.success() {
            anyhow::bail!("nft list chains failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut chains = Vec::new();

        for line in stdout.lines() {
            // chain ip filter input { type filter hook input priority 0; policy accept; }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 5 && parts[0] == "chain" {
                let mut chain = NftChain {
                    family: parts[1].to_string(),
                    table: parts[2].to_string(),
                    name: parts[3].trim_end_matches('{').to_string(),
                    type_: String::new(),
                    hook: None,
                    priority: None,
                    policy: String::new(),
                    handle: None,
                };

                // Parse type, hook, priority, policy from the rest
                let rest = parts[4..].join(" ");
                if let Some(pos) = rest.find("type ") {
                    let type_str = &rest[pos+5..];
                    if let Some(end) = type_str.find(' ') {
                        chain.type_ = type_str[..end].to_string();
                    }
                }
                if let Some(pos) = rest.find("hook ") {
                    let hook_str = &rest[pos+5..];
                    if let Some(end) = hook_str.find(' ') {
                        chain.hook = Some(hook_str[..end].to_string());
                    }
                }
                if let Some(pos) = rest.find("priority ") {
                    let pri_str = &rest[pos+9..];
                    if let Some(end) = pri_str.find([' ', ';']) {
                        chain.priority = pri_str[..end].parse().ok();
                    }
                }
                if let Some(pos) = rest.find("policy ") {
                    let pol_str = &rest[pos+7..];
                    if let Some(end) = pol_str.find([';', '}']) {
                        chain.policy = pol_str[..end].to_string();
                    }
                }

                chains.push(chain);
            }
        }

        Ok(chains)
    }

    pub fn get_chain(&self, family: &str, table: &str, name: &str) -> Result<String> {
        let output = Command::new("nft")
            .args(["list", "chain", family, table, name])
            .output()
            .context("Failed to run nft list chain")?;

        if !output.status.success() {
            anyhow::bail!("nft list chain failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn add_rule(&self, family: &str, table: &str, chain: &str, position: &str, handle: Option<u64>, expression: &str) -> Result<()> {
        let mut args = vec!["add", "rule", family, table, chain, position];
        
        if let Some(h) = handle {
            args.extend(["handle", &h.to_string()]);
        }
        
        args.push(expression);

        let output = Command::new("nft")
            .args(&args)
            .output()
            .context("Failed to run nft add rule")?;

        if !output.status.success() {
            anyhow::bail!("nft add rule failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn delete_rule(&self, family: &str, table: &str, chain: &str, handle: u64) -> Result<()> {
        let output = Command::new("nft")
            .args(["delete", "rule", family, table, chain, "handle", &handle.to_string()])
            .output()
            .context("Failed to run nft delete rule")?;

        if !output.status.success() {
            anyhow::bail!("nft delete rule failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_rules(&self, family: &str, table: &str, chain: &str) -> Result<Vec<NftRule>> {
        let output = Command::new("nft")
            .args(["list", "chain", family, table, chain])
            .output()
            .context("Failed to run nft list chain")?;

        if !output.status.success() {
            anyhow::bail!("nft list chain failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut rules = Vec::new();

        for line in stdout.lines() {
            // Look for rule lines with handle
            if line.contains("handle ") {
                let handle_start = line.find("handle ").unwrap() + 7;
                let handle_end = line[handle_start..].find([' ', ';']).unwrap_or(line.len() - handle_start);
                let handle_str = &line[handle_start..handle_start + handle_end];
                
                if let Ok(handle) = handle_str.parse::<u64>() {
                    rules.push(NftRule {
                        family: family.to_string(),
                        table: table.to_string(),
                        chain: chain.to_string(),
                        handle,
                        expression: line.trim().to_string(),
                    });
                }
            }
        }

        Ok(rules)
    }

    pub fn insert_rule(&self, family: &str, table: &str, chain: &str, position: &str, expression: &str) -> Result<()> {
        self.add_rule(family, table, chain, position, None, expression)
    }

    pub fn replace_rule(&self, family: &str, table: &str, chain: &str, handle: u64, expression: &str) -> Result<()> {
        let mut args = vec!["replace", "rule", family, table, chain, "handle", &handle.to_string(), expression];

        let output = Command::new("nft")
            .args(&args)
            .output()
            .context("Failed to run nft replace rule")?;

        if !output.status.success() {
            anyhow::bail!("nft replace rule failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn get_ruleset(&self) -> Result<String> {
        let output = Command::new("nft")
            .args(["list", "ruleset"])
            .output()
            .context("Failed to run nft list ruleset")?;

        if !output.status.success() {
            anyhow::bail!("nft list ruleset failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn flush_ruleset(&self) -> Result<()> {
        let output = Command::new("nft")
            .args(["flush", "ruleset"])
            .output()
            .context("Failed to run nft flush ruleset")?;

        if !output.status.success() {
            anyhow::bail!("nft flush ruleset failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

impl fmt::Display for NftTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "table {} {}", self.family, self.name)
    }
}

impl fmt::Display for NftChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hook = self.hook.as_deref().unwrap_or("-");
        let pri = self.priority.map(|p| p.to_string()).unwrap_or("-".to_string());
        write!(f, "chain {} {} {} type {} hook {} priority {} policy {}", 
            self.family, self.table, self.name, self.type_, hook, pri, self.policy)
    }
}

impl fmt::Display for NftRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "handle {} {}", self.handle, self.expression)
    }
}

use std::fmt;