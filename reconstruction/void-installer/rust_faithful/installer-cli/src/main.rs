//! CLI frontend for void-installer

use std::path::PathBuf;
use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use tracing::{info, warn, error};
use installer_core::{
    config::*,
    install::*,
    i18n::*,
    logging::*,
};

#[derive(Parser)]
#[command(name = "void-installer")]
#[command(about = "Void Linux native installer", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Target root directory
    #[arg(short, long, default_value = "/mnt")]
    root: PathBuf,

    /// Dry run mode
    #[arg(long)]
    dry_run: bool,

    /// Enable verbose logging
    #[arg(short, long)]
    verbose: bool,

    /// Log file path
    #[arg(long)]
    log_file: Option<PathBuf>,

    /// Enable syslog logging
    #[arg(long)]
    syslog: bool,

    /// Configuration file
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Unattended installation
    #[arg(long)]
    unattended: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Run interactive installation
    Install,
    
    /// Run unattended installation from config
    Unattended {
        /// Configuration file path
        config: PathBuf,
    },
    
    /// Generate example configuration
    GenerateConfig {
        /// Output file path
        #[arg(short, long)]
        output: Option<PathBuf>,
        
        /// Output format
        #[arg(short, long, value_enum, default_value = "toml")]
        format: ConfigFormat,
    },
    
    /// List available disks
    ListDisks,
    
    /// List network interfaces
    ListNetwork,
    
    /// Test network connectivity
    TestNetwork,
    
    /// Validate configuration file
    ValidateConfig {
        /// Configuration file path
        config: PathBuf,
    },
    
    /// Show version information
    Version,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum ConfigFormat {
    Toml,
    Json,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    let _guards = if let Some(log_file) = &cli.log_file {
        logging::init_file_logging(log_file, cli.syslog)?
    } else if cli.verbose {
        logging::init_console_logging(true)?
    } else {
        logging::init_console_logging(false)?
    };

    match cli.command {
        Commands::Install => {
            run_interactive_install(cli).await?;
        }
        Commands::Unattended { config } => {
            run_unattended_install(config, cli).await?;
        }
        Commands::GenerateConfig { output, format } => {
            generate_config(output, format)?;
        }
        Commands::ListDisks => {
            list_disks(cli).await?;
        }
        Commands::ListNetwork => {
            list_network(cli).await?;
        }
        Commands::TestNetwork => {
            test_network(cli).await?;
        }
        Commands::ValidateConfig { config } => {
            validate_config(config)?;
        }
        Commands::Version => {
            show_version();
        }
    }

    Ok(())
}

async fn run_interactive_install(cli: Cli) -> Result<()> {
    info!("Starting interactive installation");
    
    let config = if let Some(config_path) = cli.config {
        load_config(&config_path)?
    } else {
        generate_example_config()
    };

    // Would launch TUI here
    // For CLI, we'd use dialoguer for prompts
    
    let mut installer = InstallerBuilder::new()
        .config(config)
        .root_dir(cli.root)
        .dry_run(cli.dry_run)
        .log_file(cli.log_file.unwrap_or_default())
        .syslog(cli.syslog)
        .build()?;

    let result = installer.install().await?;
    
    if result.success {
        info!("Installation completed successfully!");
        println!("Installation completed successfully!");
        println!("Duration: {} seconds", result.duration_seconds);
    } else {
        error!("Installation failed!");
        println!("Installation failed!");
        for err in result.errors {
            println!("Error: {}", err);
        }
    }

    Ok(())
}

async fn run_unattended_install(config_path: PathBuf, cli: Cli) -> Result<()> {
    info!("Starting unattended installation from {}", config_path.display());
    
    let config = load_config(&config_path)?;
    
    let mut installer = InstallerBuilder::new()
        .config(config)
        .root_dir(cli.root)
        .dry_run(cli.dry_run)
        .log_file(cli.log_file.unwrap_or_default())
        .syslog(cli.syslog)
        .build()?;

    let result = installer.install().await?;
    
    if result.success {
        info!("Unattended installation completed successfully!");
    } else {
        error!("Unattended installation failed!");
        for err in result.errors {
            eprintln!("Error: {}", err);
        }
        std::process::exit(1);
    }

    Ok(())
}

fn load_config(path: &PathBuf) -> Result<InstallConfig> {
    let content = std::fs::read_to_string(path)?;
    
    if path.extension().map(|e| e == "json").unwrap_or(false) {
        Ok(serde_json::from_str(&content)?)
    } else {
        Ok(toml::from_str(&content)?)
    }
}

fn generate_config(output: Option<PathBuf>, format: ConfigFormat) -> Result<()> {
    let config = generate_example_config();
    
    let content = match format {
        ConfigFormat::Toml => toml::to_string_pretty(&config)?,
        ConfigFormat::Json => serde_json::to_string_pretty(&config)?,
    };
    
    if let Some(path) = output {
        std::fs::write(path, content)?;
        println!("Configuration written to {}", path.display());
    } else {
        println!("{}", content);
    }
    
    Ok(())
}

async fn list_disks(cli: Cli) -> Result<()> {
    use installer_core::disk::DiskManager;
    
    let dm = DiskManager::new(cli.dry_run);
    let disks = dm.list_disks()?;
    
    println!("Available disks:");
    println!("{:<15} {:<10} {:<20} {:<10} {}", "Device", "Size", "Model", "Type", "Removable");
    println!("{}", "-".repeat(70));
    
    for disk in disks {
        let size_str = format_bytes(disk.size);
        let disk_type = if disk.rotational { "HDD" } else { "SSD" };
        println!("{:<15} {:<10} {:<20} {:<10} {}", 
            disk.device, size_str, disk.model, disk_type, 
            if disk.removable { "Yes" } else { "No" });
    }
    
    Ok(())
}

async fn list_network(cli: Cli) -> Result<()> {
    use installer_core::network::NetworkManager;
    
    let nm = NetworkManager::new(cli.dry_run);
    let interfaces = nm.list_interfaces()?;
    
    println!("Network interfaces:");
    println!("{:<15} {:<10} {:<10} {:<15} {}", "Name", "MAC", "State", "Type", "Addresses");
    println!("{}", "-".repeat(80));
    
    for iface in interfaces {
        let addrs = iface.addresses.iter()
            .map(|a| format!("{}/{}", a.address, a.prefixlen))
            .collect::<Vec<_>>()
            .join(", ");
        
        let iface_type = if iface.wireless { "WiFi" } else { "Ethernet" };
        println!("{:<15} {:<17} {:<10} {:<15} {}", 
            iface.name, iface.mac, iface.state, iface_type, addrs);
    }
    
    Ok(())
}

async fn test_network(cli: Cli) -> Result<()> {
    use installer_core::network::NetworkManager;
    
    let nm = NetworkManager::new(cli.dry_run);
    let connected = nm.test_connectivity().await?;
    
    if connected {
        println!("Network connectivity: OK");
    } else {
        println!("Network connectivity: FAILED");
        std::process::exit(1);
    }
    
    Ok(())
}

fn validate_config(path: PathBuf) -> Result<()> {
    let config = load_config(&path)?;
    println!("Configuration is valid!");
    println!("Hostname: {}", config.system.hostname);
    println!("Disk: {}", config.disk.device);
    println!("Profile: {:?}", config.packages.profile);
    println!("Users: {}", config.users.users.len());
    Ok(())
}

fn show_version() {
    println!("void-installer {}", env!("CARGO_PKG_VERSION"));
    println!("Void Linux native installer");
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    
    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
    }
}