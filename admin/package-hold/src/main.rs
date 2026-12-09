use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod hold;
mod upgrade;
mod config;
mod tui;

use hold::HoldManager;
use upgrade::UpgradeManager;
use config::ConfigManager;

#[derive(Parser)]
#[command(name = "pkghold", version, about = "Package hold/upgrade automation")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Use TUI mode
    #[arg(long)]
    tui: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Hold management
    Hold {
        #[command(subcommand)]
        command: HoldCommand,
    },
    /// Upgrade management
    Upgrade {
        #[command(subcommand)]
        command: UpgradeCommand,
    },
    /// Configuration
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Show held packages
    ListHeld,
    /// Show upgradable packages
    ListUpgradable,
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum HoldCommand {
    /// Hold a package
    Add { packages: Vec<String> },
    /// Remove hold from a package
    Remove { packages: Vec<String> },
    /// List held packages
    List,
    /// Clear all holds
    Clear,
}

#[derive(Subcommand)]
enum UpgradeCommand {
    /// Upgrade all packages
    All {
        /// Dry run
        #[arg(long)]
        dry_run: bool,
        /// Auto-confirm
        #[arg(long)]
        yes: bool,
    },
    /// Upgrade specific packages
    Packages {
        packages: Vec<String>,
        /// Dry run
        #[arg(long)]
        dry_run: bool,
    },
    /// Check for upgrades
    Check,
    /// Show upgrade history
    History,
    /// Rollback last upgrade
    Rollback,
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Show configuration
    Show,
    /// Set configuration value
    Set { key: String, value: String },
    /// Get configuration value
    Get { key: String },
    /// Edit configuration file
    Edit,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let hold_mgr = HoldManager::new();
    let upgrade_mgr = UpgradeManager::new();
    let config_mgr = ConfigManager::new();

    match cli.command {
        Command::Hold { command } => {
            match command {
                HoldCommand::Add { packages } => {
                    for pkg in packages {
                        hold_mgr.hold_package(&pkg)?;
                        info!("Package '{}' held", pkg);
                    }
                }
                HoldCommand::Remove { packages } => {
                    for pkg in packages {
                        hold_mgr.unhold_package(&pkg)?;
                        info!("Package '{}' unheld", pkg);
                    }
                }
                HoldCommand::List => {
                    let held = hold_mgr.list_held()?;
                    for pkg in held {
                        println!("{}", pkg);
                    }
                }
                HoldCommand::Clear => {
                    hold_mgr.clear_holds()?;
                    info!("All holds cleared");
                }
            }
        }
        Command::Upgrade { command } => {
            match command {
                UpgradeCommand::All { dry_run, yes } => {
                    upgrade_mgr.upgrade_all(dry_run, yes).await?;
                }
                UpgradeCommand::Packages { packages, dry_run } => {
                    upgrade_mgr.upgrade_packages(&packages, dry_run).await?;
                }
                UpgradeCommand::Check => {
                    let upgradable = upgrade_mgr.check_upgrades()?;
                    for pkg in upgradable {
                        println!("{}", pkg);
                    }
                }
                UpgradeCommand::History => {
                    let history = upgrade_mgr.get_history()?;
                    for entry in history {
                        println!("{}", entry);
                    }
                }
                UpgradeCommand::Rollback => {
                    upgrade_mgr.rollback()?;
                }
            }
        }
        Command::Config { command } => {
            match command {
                ConfigCommand::Show => {
                    let config = config_mgr.get_config()?;
                    println!("{}", serde_json::to_string_pretty(&config)?);
                }
                ConfigCommand::Set { key, value } => {
                    config_mgr.set_config(&key, &value)?;
                }
                ConfigCommand::Get { key } => {
                    if let Some(value) = config_mgr.get_config_value(&key)? {
                        println!("{}", value);
                    }
                }
                ConfigCommand::Edit => {
                    config_mgr.edit_config()?;
                }
            }
        }
        Command::ListHeld => {
            let held = hold_mgr.list_held()?;
            for pkg in held {
                println!("{}", pkg);
            }
        }
        Command::ListUpgradable => {
            let upgradable = upgrade_mgr.check_upgrades()?;
            for pkg in upgradable {
                println!("{}", pkg);
            }
        }
        Command::Interactive => {
            tui::run_tui(hold_mgr, upgrade_mgr, config_mgr).await?;
        }
    }

    Ok(())
}