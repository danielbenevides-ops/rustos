//! CVE database synchronization binary

use rustos_security_audit::{cve::CVEDatabase, common::OutputFormat};
use clap::Parser;
use anyhow::Result;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "rustos-cve-sync")]
#[command(about = "CVE Database Synchronization Tool")]
struct Cli {
    /// NVD API key for higher rate limits
    #[arg(long, env = "NVD_API_KEY")]
    api_key: Option<String>,
    
    /// Cache directory
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    
    /// Update interval in hours (for daemon mode)
    #[arg(long, default_value = "24")]
    interval: u64,
    
    /// Run as daemon
    #[arg(long)]
    daemon: bool,
    
    /// Output format for status
    #[arg(short, long, default_value = "json")]
    format: OutputFormat,
    
    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    let mut cve_db = CVEDatabase::new();
    
    if let Some(key) = cli.api_key {
        cve_db = cve_db.with_api_key(key);
    }
    
    if cli.daemon {
        println!("Starting CVE sync daemon (interval: {} hours)", cli.interval);
        let mut sync = rustos_security_audit::cve::CVESync::new(cve_db, cli.interval);
        sync.run_daemon()?;
    } else {
        println!("Updating CVE database...");
        cve_db.update()?;
        println!("CVE database updated successfully");
        
        // Show stats
        let cache_dir = cli.cache_dir.unwrap_or_else(|| {
            dirs::cache_dir()
                .map(|p| p.join("rustos-audit").join("cve"))
                .unwrap_or_else(|| PathBuf::from("/tmp/rustos-audit/cve"))
        });
        
        let db_file = cache_dir.join("cve_database.json");
        if db_file.exists() {
            let content = std::fs::read_to_string(&db_file)?;
            let cves: Vec<rustos_security_audit::cve::CVEEntry> = serde_json::from_str(&content)?;
            println!("Total CVEs in database: {}", cves.len());
            
            // Show recent CVEs
            let mut recent: Vec<_> = cves.iter().filter(|c| {
                let published = c.published;
                let now = chrono::Utc::now();
                (now - published).num_days() <= 30
            }).collect();
            recent.sort_by(|a, b| b.published.cmp(&a.published));
            
            println!("\nRecent CVEs (last 30 days):");
            for cve in recent.iter().take(10) {
                println!("  {} - {} ({})", cve.id, cve.published.format("%Y-%m-%d"), 
                    cve.descriptions.iter().find(|d| d.lang == "en")
                        .map(|d| &d.value[..100.min(d.value.len())])
                        .unwrap_or("No description"));
            }
        }
    }
    
    Ok(())
}