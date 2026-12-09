use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use tracing::{info, warn};

mod nftables_mgr;
mod ruleset;
mod tui;

use nftables_mgr::NftablesManager;
use ruleset::RulesetManager;

#[derive(Parser)]
#[command(name = "fwmgr", version, about = "Firewall manager for nftables")]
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
    /// Table management
    Table {
        #[command(subcommand)]
        command: TableCommand,
    },
    /// Chain management
    Chain {
        #[command(subcommand)]
        command: ChainCommand,
    },
    /// Rule management
    Rule {
        #[command(subcommand)]
        command: RuleCommand,
    },
    /// Ruleset management
    Ruleset {
        #[command(subcommand)]
        command: RulesetCommand,
    },
    /// Show current ruleset
    Show,
    /// Flush ruleset
    Flush,
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum TableCommand {
    /// Add table
    Add { family: String, name: String },
    /// Delete table
    Delete { family: String, name: String },
    /// List tables
    List,
    /// Show table
    Show { family: String, name: String },
}

#[derive(Subcommand)]
enum ChainCommand {
    /// Add chain
    Add { family: String, table: String, name: String, type_: String, hook: Option<String>, priority: Option<i32> },
    /// Delete chain
    Delete { family: String, table: String, name: String },
    /// List chains
    List { family: String, table: String },
    /// Show chain
    Show { family: String, table: String, name: String },
}

#[derive(Subcommand)]
enum RuleCommand {
    /// Add rule
    Add { family: String, table: String, chain: String, position: String, handle: Option<u64>, expression: String },
    /// Delete rule
    Delete { family: String, table: String, chain: String, handle: u64 },
    /// List rules
    List { family: String, table: String, chain: String },
    /// Insert rule
    Insert { family: String, table: String, chain: String, position: String, expression: String },
    /// Replace rule
    Replace { family: String, table: String, chain: String, handle: u64, expression: String },
}

#[derive(Subcommand)]
enum RulesetCommand {
    /// Save ruleset to file
    Save { file: String },
    /// Load ruleset from file
    Load { file: String },
    /// List saved rulesets
    List,
    /// Show ruleset
    Show { file: String },
    /// Delete ruleset
    Delete { file: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let nft_mgr = NftablesManager::new();
    let ruleset_mgr = RulesetManager::new();

    match cli.command {
        Command::Table { command } => {
            match command {
                TableCommand::Add { family, name } => {
                    nft_mgr.add_table(&family, &name)?;
                }
                TableCommand::Delete { family, name } => {
                    nft_mgr.delete_table(&family, &name)?;
                }
                TableCommand::List => {
                    let tables = nft_mgr.list_tables()?;
                    for table in tables {
                        println!("{}", table);
                    }
                }
                TableCommand::Show { family, name } => {
                    let table = nft_mgr.get_table(&family, &name)?;
                    println!("{}", table);
                }
            }
        }
        Command::Chain { command } => {
            match command {
                ChainCommand::Add { family, table, name, type_, hook, priority } => {
                    nft_mgr.add_chain(&family, &table, &name, &type_, hook.as_deref(), priority)?;
                }
                ChainCommand::Delete { family, table, name } => {
                    nft_mgr.delete_chain(&family, &table, &name)?;
                }
                ChainCommand::List { family, table } => {
                    let chains = nft_mgr.list_chains(&family, &table)?;
                    for chain in chains {
                        println!("{}", chain);
                    }
                }
                ChainCommand::Show { family, table, name } => {
                    let chain = nft_mgr.get_chain(&family, &table, &name)?;
                    println!("{}", chain);
                }
            }
        }
        Command::Rule { command } => {
            match command {
                RuleCommand::Add { family, table, chain, position, handle, expression } => {
                    nft_mgr.add_rule(&family, &table, &chain, &position, handle, &expression)?;
                }
                RuleCommand::Delete { family, table, chain, handle } => {
                    nft_mgr.delete_rule(&family, &table, &chain, handle)?;
                }
                RuleCommand::List { family, table, chain } => {
                    let rules = nft_mgr.list_rules(&family, &table, &chain)?;
                    for rule in rules {
                        println!("{}", rule);
                    }
                }
                RuleCommand::Insert { family, table, chain, position, expression } => {
                    nft_mgr.insert_rule(&family, &table, &chain, &position, &expression)?;
                }
                RuleCommand::Replace { family, table, chain, handle, expression } => {
                    nft_mgr.replace_rule(&family, &table, &chain, handle, &expression)?;
                }
            }
        }
        Command::Ruleset { command } => {
            match command {
                RulesetCommand::Save { file } => {
                    ruleset_mgr.save_ruleset(&file)?;
                }
                RulesetCommand::Load { file } => {
                    ruleset_mgr.load_ruleset(&file)?;
                }
                RulesetCommand::List => {
                    let rulesets = ruleset_mgr.list_rulesets()?;
                    for rs in rulesets {
                        println!("{}", rs);
                    }
                }
                RulesetCommand::Show { file } => {
                    let content = ruleset_mgr.show_ruleset(&file)?;
                    println!("{}", content);
                }
                RulesetCommand::Delete { file } => {
                    ruleset_mgr.delete_ruleset(&file)?;
                }
            }
        }
        Command::Show => {
            let ruleset = nft_mgr.get_ruleset()?;
            println!("{}", ruleset);
        }
        Command::Flush => {
            nft_mgr.flush_ruleset()?;
        }
        Command::Interactive => {
            tui::run_tui(nft_mgr, ruleset_mgr).await?;
        }
    }

    Ok(())
}