//! Kernel module utilities

use std::path::PathBuf;

use clap::Parser;
use initramfs_core::{KernelVersion, ModuleDatabase, Error, Result};

#[derive(Parser, Debug)]
#[command(name = "initramfs-modules")]
#[command(about = "Kernel module utilities")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Kernel version
    #[arg(short, long)]
    kernel: Option<String>,

    /// Kernel modules directory
    #[arg(short = 'k', long)]
    kernel_dir: Option<PathBuf>,
}

#[derive(clap::Subcommand, Debug)]
enum Commands {
    /// List all modules
    List,
    /// Show module info
    Info {
        module: String,
    },
    /// Show module dependencies
    Deps {
        module: String,
    },
    /// Show module dependencies (reverse)
    Rdeps {
        module: String,
    },
    /// Find modules providing symbol
    Symbol {
        symbol: String,
    },
    /// Find modules by alias
    Alias {
        alias: String,
    },
}

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    let kernel_version = if let Some(k) = cli.kernel {
        KernelVersion::new(k)
    } else {
        KernelVersion::current()?
    };

    let module_dir = cli.kernel_dir.unwrap_or_else(|| {
        PathBuf::from("/lib/modules").join(&kernel_version.version_full)
    });

    let db = ModuleDatabase::load(&module_dir)?;

    match cli.command {
        Commands::List => {
            let mut modules: Vec<_> = db.modules.values().collect();
            modules.sort_by(|a, b| a.name.cmp(&b.name));
            for m in modules {
                println!("{}", m.name);
            }
        }
        Commands::Info { module } => {
            if let Some(m) = db.get_module(&module) {
                println!("Name: {}", m.name);
                println!("Path: {}", m.path.display());
                println!("Kernel: {}", m.kernel_version);
                if let Some(desc) = &m.description {
                    println!("Description: {}", desc);
                }
                if let Some(author) = &m.author {
                    println!("Author: {}", author);
                }
                if let Some(license) = &m.license {
                    println!("License: {}", license);
                }
                if let Some(version) = &m.version {
                    println!("Version: {}", version);
                }
                if !m.dependencies.is_empty() {
                    println!("Dependencies: {}", m.dependencies.join(", "));
                }
                if !m.soft_dependencies.is_empty() {
                    println!("Soft dependencies: {}", m.soft_dependencies.join(", "));
                }
                if !m.firmware.is_empty() {
                    println!("Firmware: {}", m.firmware.join(", "));
                }
                if !m.alias.is_empty() {
                    println!("Aliases: {}", m.alias.join(", "));
                }
            } else {
                return Err(Error::NotFound(format!("Module not found: {}", module)));
            }
        }
        Commands::Deps { module } => {
            let deps = db.resolve_dependencies(&[module])?;
            for dep in deps {
                println!("{}", dep);
            }
        }
        Commands::Rdeps { module } => {
            // Reverse dependencies
            let mut rdeps = Vec::new();
            for (name, m) in &db.modules {
                if m.dependencies.contains(&module) {
                    rdeps.push(name.clone());
                }
            }
            for dep in rdeps {
                println!("{}", dep);
            }
        }
        Commands::Symbol { symbol } => {
            let modules = db.resolve_symbols(&[symbol])?;
            for m in modules {
                println!("{}", m);
            }
        }
        Commands::Alias { alias } => {
            let modules = db.resolve_aliases(&[alias])?;
            for m in modules {
                println!("{}", m);
            }
        }
    }

    Ok(())
}