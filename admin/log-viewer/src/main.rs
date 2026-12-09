use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod runit_log;
mod dmesg;
mod audit;
mod journal;
mod filter;
mod tui;

use runit_log::RunitLogManager;
use dmesg::DmesgManager;
use audit::AuditManager;
use journal::JournalManager;

#[derive(Parser)]
#[command(name = "logview", version, about = "Log viewer for runit, dmesg, audit, journal")]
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
    /// Runit service logs
    Runit {
        #[command(subcommand)]
        command: RunitCommand,
    },
    /// Kernel ring buffer (dmesg)
    Dmesg {
        #[command(subcommand)]
        command: DmesgCommand,
    },
    /// Audit logs
    Audit {
        #[command(subcommand)]
        command: AuditCommand,
    },
    /// Systemd journal
    Journal {
        #[command(subcommand)]
        command: JournalCommand,
    },
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum RunitCommand {
    /// Show service logs
    Show { service: String },
    /// Follow service logs
    Follow { service: String },
    /// List services with logs
    List,
    /// Search logs
    Search { service: String, pattern: String },
}

#[derive(Subcommand)]
enum DmesgCommand {
    /// Show dmesg
    Show {
        /// Follow new messages
        #[arg(short, long)]
        follow: bool,
        /// Filter level
        #[arg(short, long)]
        level: Option<String>,
        /// Lines to show
        #[arg(short, long, default_value = "100")]
        lines: usize,
    },
    /// Clear dmesg
    Clear,
    /// Show facilities
    Facilities,
    /// Search dmesg
    Search { pattern: String },
}

#[derive(Subcommand)]
enum AuditCommand {
    /// Show audit log
    Show {
        /// Lines to show
        #[arg(short, long, default_value = "100")]
        lines: usize,
    },
    /// Follow audit log
    Follow,
    /// Search audit log
    Search { pattern: String },
    /// Show audit rules
    Rules,
    /// Show audit status
    Status,
}

#[derive(Subcommand)]
enum JournalCommand {
    /// Show journal
    Show {
        /// Unit filter
        #[arg(short, long)]
        unit: Option<String>,
        /// Since time
        #[arg(short, long)]
        since: Option<String>,
        /// Until time
        #[arg(short, long)]
        until: Option<String>,
        /// Priority filter
        #[arg(short, long)]
        priority: Option<String>,
        /// Lines to show
        #[arg(short, long, default_value = "100")]
        lines: usize,
    },
    /// Follow journal
    Follow {
        /// Unit filter
        #[arg(short, long)]
        unit: Option<String>,
    },
    /// Show units
    Units,
    /// Show disk usage
    DiskUsage,
    /// Vacuum journal
    Vacuum {
        /// Size limit
        #[arg(short, long)]
        size: Option<String>,
        /// Time limit
        #[arg(short, long)]
        time: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let runit_mgr = RunitLogManager::new();
    let dmesg_mgr = DmesgManager::new();
    let audit_mgr = AuditManager::new();
    let journal_mgr = JournalManager::new();

    match cli.command {
        Command::Runit { command } => {
            match command {
                RunitCommand::Show { service } => {
                    let logs = runit_mgr.show_logs(&service, 100)?;
                    println!("{}", logs);
                }
                RunitCommand::Follow { service } => {
                    runit_mgr.follow_logs(&service).await?;
                }
                RunitCommand::List => {
                    let services = runit_mgr.list_services()?;
                    for svc in services {
                        println!("{}", svc);
                    }
                }
                RunitCommand::Search { service, pattern } => {
                    let results = runit_mgr.search_logs(&service, &pattern)?;
                    for line in results {
                        println!("{}", line);
                    }
                }
            }
        }
        Command::Dmesg { command } => {
            match command {
                DmesgCommand::Show { follow, level, lines } => {
                    let logs = dmesg_mgr.show_logs(follow, level.as_deref(), lines)?;
                    println!("{}", logs);
                }
                DmesgCommand::Clear => {
                    dmesg_mgr.clear()?;
                }
                DmesgCommand::Facilities => {
                    let facilities = dmesg_mgr.get_facilities()?;
                    for f in facilities {
                        println!("{}", f);
                    }
                }
                DmesgCommand::Search { pattern } => {
                    let results = dmesg_mgr.search(&pattern)?;
                    for line in results {
                        println!("{}", line);
                    }
                }
            }
        }
        Command::Audit { command } => {
            match command {
                AuditCommand::Show { lines } => {
                    let logs = audit_mgr.show_logs(lines)?;
                    println!("{}", logs);
                }
                AuditCommand::Follow => {
                    audit_mgr.follow_logs().await?;
                }
                AuditCommand::Search { pattern } => {
                    let results = audit_mgr.search(&pattern)?;
                    for line in results {
                        println!("{}", line);
                    }
                }
                AuditCommand::Rules => {
                    let rules = audit_mgr.get_rules()?;
                    println!("{}", rules);
                }
                AuditCommand::Status => {
                    let status = audit_mgr.get_status()?;
                    println!("{}", status);
                }
            }
        }
        Command::Journal { command } => {
            match command {
                JournalCommand::Show { unit, since, until, priority, lines } => {
                    let logs = journal_mgr.show_logs(unit.as_deref(), since.as_deref(), until.as_deref(), priority.as_deref(), lines)?;
                    println!("{}", logs);
                }
                JournalCommand::Follow { unit } => {
                    journal_mgr.follow_logs(unit.as_deref()).await?;
                }
                JournalCommand::Units => {
                    let units = journal_mgr.list_units()?;
                    for unit in units {
                        println!("{}", unit);
                    }
                }
                JournalCommand::DiskUsage => {
                    let usage = journal_mgr.get_disk_usage()?;
                    println!("{}", usage);
                }
                JournalCommand::Vacuum { size, time } => {
                    journal_mgr.vacuum(size.as_deref(), time.as_deref())?;
                }
            }
        }
        Command::Interactive => {
            tui::run_tui(runit_mgr, dmesg_mgr, audit_mgr, journal_mgr).await?;
        }
    }

    Ok(())
}