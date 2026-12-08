use anyhow::{Context, Result};
use clap::{Parser, Subcommand, Args};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{info, warn, error};

#[derive(Parser)]
#[command(name = "package-hold")]
#[command(about = "Package hold/upgrade automation")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(short, long, default_value = "/var/db/xbps")]
    db_path: PathBuf,

    #[arg(short, long)]
    config_dir: Option<PathBuf>,

    #[arg(short, long)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Hold a package
    Hold { packages: Vec<String> },
    /// Unhold a package
    Unhold { packages: Vec<String> },
    /// List held packages
    List,
    /// Show hold info
    Info { package: String },
    /// Auto-hold based on rules
    AutoHold(AutoHoldArgs),
    /// Upgrade with hold awareness
    Upgrade(UpgradeArgs),
    /// Schedule automatic upgrades
    Schedule(ScheduleArgs),
    /// Show upgrade history
    History { 
        #[arg(short, long, default_value = "50")]
        limit: usize,
    },
    /// Configure hold rules
    Config(ConfigArgs),
}

#[derive(Args)]
struct AutoHoldArgs {
    #[arg(short, long)]
    pattern: Vec<String>,
    #[arg(short, long)]
    except: Vec<String>,
    #[arg(short, long)]
    kernel: bool,
    #[arg(short, long)]
    critical: bool,
    #[arg(short, long)]
    dry_run: bool,
}

#[derive(Args)]
struct UpgradeArgs {
    #[arg(short, long)]
    yes: bool,
    #[arg(short, long)]
    dry_run: bool,
    #[arg(short, long)]
    ignore_holds: bool,
    #[arg(short, long)]
    only: Vec<String>,
    #[arg(short, long)]
    except: Vec<String>,
}

#[derive(Args)]
struct ScheduleArgs {
    #[command(subcommand)]
    action: ScheduleAction,
}

#[derive(Subcommand)]
enum ScheduleAction {
    /// Enable automatic upgrades
    Enable {
        #[arg(short, long, default_value = "0 3 * * 0")]
        cron: String,
        #[arg(short, long)]
        notify: bool,
    },
    /// Disable automatic upgrades
    Disable,
    /// Show schedule status
    Status,
    /// Run upgrade now
    Run,
}

#[derive(Args)]
struct ConfigArgs {
    #[command(subcommand)]
    action: ConfigAction,
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Set hold rule
    SetRule { name: String, pattern: String, action: HoldAction },
    /// Remove hold rule
    RemoveRule { name: String },
    /// List rules
    ListRules,
    /// Set notification email
    SetEmail { email: String },
    /// Set notification webhook
    SetWebhook { url: String },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum HoldAction {
    Hold,
    Unhold,
    Ignore,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HoldRule {
    name: String,
    pattern: String,
    action: HoldAction,
    created: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HoldConfig {
    rules: Vec<HoldRule>,
    email: Option<String>,
    webhook: Option<String>,
    auto_upgrade: Option<AutoUpgradeConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AutoUpgradeConfig {
    enabled: bool,
    cron: String,
    notify: bool,
    last_run: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UpgradeRecord {
    id: u64,
    timestamp: u64,
    packages: Vec<String>,
    held_packages: Vec<String>,
    success: bool,
    output: String,
}

struct PackageHoldManager {
    db_path: PathBuf,
    config_dir: PathBuf,
    conn: Connection,
    config: HoldConfig,
}

impl PackageHoldManager {
    fn new(db_path: PathBuf, config_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&config_dir)?;
        
        let config_path = config_dir.join("hold.toml");
        let config = if config_path.exists() {
            let content = fs::read_to_string(&config_path)?;
            toml::from_str(&content)?
        } else {
            HoldConfig {
                rules: Vec::new(),
                email: None,
                webhook: None,
                auto_upgrade: Some(AutoUpgradeConfig {
                    enabled: false,
                    cron: "0 3 * * 0".to_string(),
                    notify: false,
                    last_run: None,
                }),
            }
        };

        let conn = Connection::open_with_flags(
            &db_path.join("xbps.db"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        ).context("Failed to open package database")?;

        // Create hold tracking table if not exists
        conn.execute(
            "CREATE TABLE IF NOT EXISTS package_holds (
                package TEXT PRIMARY KEY,
                reason TEXT,
                timestamp INTEGER,
                auto_held INTEGER DEFAULT 0
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS upgrade_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER,
                packages TEXT,
                held_packages TEXT,
                success INTEGER,
                output TEXT
            )",
            [],
        )?;

        Ok(Self {
            db_path,
            config_dir,
            conn,
            config,
        })
    }

    fn save_config(&self) -> Result<()> {
        let config_path = self.config_dir.join("hold.toml");
        let content = toml::to_string_pretty(&self.config)?;
        fs::write(&config_path, content)?;
        Ok(())
    }

    fn hold_package(&mut self, package: &str, reason: &str, auto: bool) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO package_holds (package, reason, timestamp, auto_held) VALUES (?, ?, ?, ?)",
            params![package, reason, SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(), auto as i32],
        )?;
        info!("Held package: {} ({})", package, reason);
        Ok(())
    }

    fn unhold_package(&mut self, package: &str) -> Result<()> {
        let rows = self.conn.execute(
            "DELETE FROM package_holds WHERE package = ?",
            params![package],
        )?;
        if rows > 0 {
            info!("Unhold package: {}", package);
        } else {
            warn!("Package not held: {}", package);
        }
        Ok(())
    }

    fn list_holds(&self) -> Result<Vec<(String, String, u64, bool)>> {
        let mut stmt = self.conn.prepare(
            "SELECT package, reason, timestamp, auto_held FROM package_holds ORDER BY package"
        )?;
        let holds = stmt.query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get::<_, i32>(3)? != 0,
            ))
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(holds)
    }

    fn get_hold(&self, package: &str) -> Result<Option<(String, u64, bool)>> {
        let mut stmt = self.conn.prepare(
            "SELECT reason, timestamp, auto_held FROM package_holds WHERE package = ?"
        )?;
        let mut rows = stmt.query(params![package])?;
        if let Some(row) = rows.next()? {
            Ok(Some((row.get(0)?, row.get(1)?, row.get::<_, i32>(2)? != 0)))
        } else {
            Ok(None)
        }
    }

    fn is_held(&self, package: &str) -> Result<bool> {
        let count: i32 = self.conn.query_row(
            "SELECT COUNT(*) FROM package_holds WHERE package = ?",
            params![package],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    fn auto_hold(&mut self, args: AutoHoldArgs) -> Result<Vec<String>> {
        let mut held = Vec::new();
        
        // Get all installed packages
        let output = Command::new("xbps-query")
            .args(["-l"])
            .output()?;
        let pkg_list = String::from_utf8_lossy(&output.stdout);
        
        for line in pkg_list.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let pkg_name = parts[1];
                
                // Check except patterns
                let mut except = false;
                for pat in &args.except {
                    if pkg_name.contains(pat) {
                        except = true;
                        break;
                    }
                }
                if except { continue; }
                
                let mut should_hold = false;
                let mut reason = String::new();
                
                // Kernel packages
                if args.kernel && (pkg_name.starts_with("linux") || pkg_name.contains("kernel")) {
                    should_hold = true;
                    reason = "Kernel package".to_string();
                }
                
                // Critical packages
                if args.critical {
                    let critical = ["systemd", "glibc", "openssl", "ca-certificates", "xbps", "bash", "coreutils"];
                    for c in critical {
                        if pkg_name.contains(c) {
                            should_hold = true;
                            reason = format!("Critical package: {}", c);
                            break;
                        }
                    }
                }
                
                // Pattern matching
                for pat in &args.pattern {
                    if pkg_name.contains(pat) {
                        should_hold = true;
                        reason = format!("Matches pattern: {}", pat);
                        break;
                    }
                }
                
                if should_hold && !self.is_held(pkg_name)? {
                    if args.dry_run {
                        println!("Would hold: {} ({})", pkg_name, reason);
                    } else {
                        self.hold_package(pkg_name, &reason, true)?;
                        held.push(pkg_name.to_string());
                    }
                }
            }
        }
        
        Ok(held)
    }

    fn upgrade(&mut self, args: UpgradeArgs) -> Result<()> {
        // Get available upgrades
        let output = Command::new("xbps-install")
            .args(["-nu"])
            .output()?;
        let upgrades = String::from_utf8_lossy(&output.stdout);
        
        let mut to_upgrade = Vec::new();
        let mut held_packages = Vec::new();
        
        for line in upgrades.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let pkg = parts[1];
                
                // Check only/except filters
                if !args.only.is_empty() && !args.only.iter().any(|o| pkg.contains(o)) {
                    continue;
                }
                if args.except.iter().any(|e| pkg.contains(e)) {
                    continue;
                }
                
                if self.is_held(pkg)? {
                    held_packages.push(pkg.to_string());
                    if !args.ignore_holds {
                        println!("Skipping held package: {}", pkg);
                        continue;
                    }
                }
                
                to_upgrade.push(pkg.to_string());
            }
        }
        
        if to_upgrade.is_empty() {
            println!("No packages to upgrade");
            return Ok(());
        }
        
        println!("Packages to upgrade: {}", to_upgrade.join(", "));
        if !held_packages.is_empty() {
            println!("Held packages (skipped): {}", held_packages.join(", "));
        }
        
        if args.dry_run {
            println!("Dry run - not actually upgrading");
            return Ok(());
        }
        
        if !args.yes {
            print!("Proceed? [y/N] ");
            use std::io::{self, Write};
            io::stdout().flush()?;
            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            if !input.trim().eq_ignore_ascii_case("y") {
                println!("Aborted");
                return Ok(());
            }
        }
        
        // Perform upgrade
        let mut cmd = Command::new("xbps-install");
        cmd.args(["-u"]);
        if args.ignore_holds {
            cmd.arg("--ignore-holds");
        }
        cmd.args(&to_upgrade);
        
        let output = cmd.output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{}\n{}", stdout, stderr);
        let success = output.status.success();
        
        // Record history
        let record = UpgradeRecord {
            id: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            timestamp: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            packages: to_upgrade.clone(),
            held_packages: held_packages.clone(),
            success,
            output: combined.clone(),
        };
        
        self.record_upgrade(&record)?;
        
        println!("{}", combined);
        
        if !success {
            anyhow::bail!("Upgrade failed");
        }
        
        Ok(())
    }

    fn record_upgrade(&self, record: &UpgradeRecord) -> Result<()> {
        let packages_json = serde_json::to_string(&record.packages)?;
        let held_json = serde_json::to_string(&record.held_packages)?;
        
        self.conn.execute(
            "INSERT INTO upgrade_history (timestamp, packages, held_packages, success, output) VALUES (?, ?, ?, ?, ?)",
            params![record.timestamp, packages_json, held_json, record.success as i32, record.output],
        )?;
        Ok(())
    }

    fn get_history(&self, limit: usize) -> Result<Vec<UpgradeRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, packages, held_packages, success, output FROM upgrade_history ORDER BY timestamp DESC LIMIT ?"
        )?;
        let records = stmt.query_map(params![limit as i32], |row| {
            let packages_json: String = row.get(2)?;
            let held_json: String = row.get(3)?;
            Ok(UpgradeRecord {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                packages: serde_json::from_str(&packages_json).unwrap_or_default(),
                held_packages: serde_json::from_str(&held_json).unwrap_or_default(),
                success: row.get::<_, i32>(4)? != 0,
                output: row.get(5)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(records)
    }

    fn add_rule(&mut self, name: String, pattern: String, action: HoldAction) -> Result<()> {
        // Check if rule exists
        if self.config.rules.iter().any(|r| r.name == name) {
            anyhow::bail!("Rule already exists: {}", name);
        }
        
        let rule = HoldRule {
            name,
            pattern,
            action,
            created: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        };
        self.config.rules.push(rule);
        self.save_config()?;
        Ok(())
    }

    fn remove_rule(&mut self, name: &str) -> Result<()> {
        self.config.rules.retain(|r| r.name != name);
        self.save_config()?;
        Ok(())
    }

    fn list_rules(&self) -> Result<()> {
        for rule in &self.config.rules {
            println!("{}: {} -> {:?}", rule.name, rule.pattern, rule.action);
        }
        Ok(())
    }

    fn set_email(&mut self, email: String) -> Result<()> {
        self.config.email = Some(email);
        self.save_config()?;
        Ok(())
    }

    fn set_webhook(&mut self, url: String) -> Result<()> {
        self.config.webhook = Some(url);
        self.save_config()?;
        Ok(())
    }

    fn schedule_enable(&mut self, cron: String, notify: bool) -> Result<()> {
        if let Some(auto) = &mut self.config.auto_upgrade {
            auto.enabled = true;
            auto.cron = cron;
            auto.notify = notify;
            self.save_config()?;
        }
        
        // Install cron job
        let cron_entry = format!("{} root /usr/bin/package-hold upgrade --yes\n", self.config.auto_upgrade.as_ref().unwrap().cron);
        fs::write("/etc/cron.d/package-hold", cron_entry)?;
        
        println!("Automatic upgrades enabled");
        Ok(())
    }

    fn schedule_disable(&mut self) -> Result<()> {
        if let Some(auto) = &mut self.config.auto_upgrade {
            auto.enabled = false;
            self.save_config()?;
        }
        
        // Remove cron job
        let _ = fs::remove_file("/etc/cron.d/package-hold");
        
        println!("Automatic upgrades disabled");
        Ok(())
    }

    fn schedule_status(&self) -> Result<()> {
        if let Some(auto) = &self.config.auto_upgrade {
            println!("Enabled: {}", auto.enabled);
            println!("Cron: {}", auto.cron);
            println!("Notify: {}", auto.notify);
            if let Some(last) = auto.last_run {
                println!("Last run: {}", chrono::DateTime::from_timestamp(last as i64, 0).unwrap());
            }
        }
        Ok(())
    }

    fn schedule_run(&mut self) -> Result<()> {
        self.upgrade(UpgradeArgs {
            yes: true,
            dry_run: false,
            ignore_holds: false,
            only: Vec::new(),
            except: Vec::new(),
        })?;
        
        if let Some(auto) = &mut self.config.auto_upgrade {
            auto.last_run = Some(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
            self.save_config()?;
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_max_level(if cli.verbose { tracing::Level::DEBUG } else { tracing::Level::INFO })
        .init();

    let config_dir = cli.config_dir.unwrap_or_else(|| PathBuf::from("/etc/rustos/package-hold"));
    let mut manager = PackageHoldManager::new(cli.db_path, config_dir)?;

    match cli.command {
        Commands::Hold { packages } => {
            for pkg in packages {
                manager.hold_package(&pkg, "Manual hold", false)?;
            }
        }
        Commands::Unhold { packages } => {
            for pkg in packages {
                manager.unhold_package(&pkg)?;
            }
        }
        Commands::List => {
            let holds = manager.list_holds()?;
            if holds.is_empty() {
                println!("No held packages");
            } else {
                println!("{:<40} {:<20} {:<10} {}", "PACKAGE", "REASON", "TIMESTAMP", "AUTO");
                for (pkg, reason, ts, auto) in holds {
                    let dt = chrono::DateTime::from_timestamp(ts as i64, 0)
                        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                        .unwrap_or_else(|| "Unknown".to_string());
                    println!("{:<40} {:<20} {:<10} {}", pkg, reason, dt, if auto { "yes" } else { "no" });
                }
            }
        }
        Commands::Info { package } => {
            if let Some((reason, ts, auto)) = manager.get_hold(&package)? {
                let dt = chrono::DateTime::from_timestamp(ts as i64, 0)
                    .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "Unknown".to_string());
                println!("Package: {}", package);
                println!("Reason: {}", reason);
                println!("Timestamp: {}", dt);
                println!("Auto-held: {}", if auto { "yes" } else { "no" });
            } else {
                println!("Package not held: {}", package);
            }
        }
        Commands::AutoHold(args) => {
            let held = manager.auto_hold(args)?;
            if !held.is_empty() {
                println!("Held {} packages: {}", held.len(), held.join(", "));
            } else {
                println!("No packages matched for holding");
            }
        }
        Commands::Upgrade(args) => {
            manager.upgrade(args)?;
        }
        Commands::Schedule(action) => match action {
            ScheduleAction::Enable { cron, notify } => manager.schedule_enable(cron, notify)?,
            ScheduleAction::Disable => manager.schedule_disable()?,
            ScheduleAction::Status => manager.schedule_status()?,
            ScheduleAction::Run => manager.schedule_run()?,
        },
        Commands::History { limit } => {
            let history = manager.get_history(limit)?;
            for record in history {
                let dt = chrono::DateTime::from_timestamp(record.timestamp as i64, 0)
                    .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "Unknown".to_string());
                let status = if record.success { "SUCCESS" } else { "FAILED" };
                println!("{} [{}] {} packages", dt, status, record.packages.len());
                if !record.held_packages.is_empty() {
                    println!("  Held: {}", record.held_packages.join(", "));
                }
            }
        }
        Commands::Config(action) => match action {
            ConfigAction::SetRule { name, pattern, action } => manager.add_rule(name, pattern, action)?,
            ConfigAction::RemoveRule { name } => manager.remove_rule(&name)?,
            ConfigAction::ListRules => manager.list_rules()?,
            ConfigAction::SetEmail { email } => manager.set_email(email)?,
            ConfigAction::SetWebhook { url } => manager.set_webhook(url)?,
        },
    }

    Ok(())
}