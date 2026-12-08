//! CLI for rustos-cni plugins

use clap::{Parser, Subcommand, Args};
use std::path::PathBuf;
use tracing::{info, error, Level};
use tracing_subscriber::FmtSubscriber;
use anyhow::{Result, Context};
use rustos_cni_types::{RuntimeConfig, CniRequest, CniCommand};
use rustos_cni_plugins::{execute_plugin, PluginRegistry, PluginType};

#[derive(Parser)]
#[command(name = "rustos-cni")]
#[command(about = "CNI plugin implementation in Rust", long_about = None)]
#[command(version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    /// Plugin type
    #[arg(long, global = true)]
    plugin: Option<String>,
    
    /// CNI version
    #[arg(long, global = true, default_value = "1.0.0")]
    cni_version: String,
    
    /// Log level
    #[arg(long, global = true, default_value = "info")]
    log_level: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Add network interface
    Add(AddArgs),
    
    /// Delete network interface
    Del(DelArgs),
    
    /// Check network interface
    Check(CheckArgs),
    
    /// Version
    Version,
}

#[derive(Args)]
struct AddArgs {
    /// Container ID
    #[arg(long, env = "CNI_CONTAINERID")]
    container_id: String,
    
    /// Network namespace
    #[arg(long, env = "CNI_NETNS")]
    netns: String,
    
    /// Interface name
    #[arg(long, env = "CNI_IFNAME", default_value = "eth0")]
    if_name: String,
    
    /// Args
    #[arg(long, env = "CNI_ARGS")]
    args: String,
    
    /// Path
    #[arg(long, env = "CNI_PATH")]
    path: Option<String>,
    
    /// Plugin config (stdin)
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[derive(Args)]
struct DelArgs {
    /// Container ID
    #[arg(long, env = "CNI_CONTAINERID")]
    container_id: String,
    
    /// Network namespace
    #[arg(long, env = "CNI_NETNS")]
    netns: String,
    
    /// Interface name
    #[arg(long, env = "CNI_IFNAME", default_value = "eth0")]
    if_name: String,
    
    /// Args
    #[arg(long, env = "CNI_ARGS")]
    args: String,
    
    /// Path
    #[arg(long, env = "CNI_PATH")]
    path: Option<String>,
    
    /// Plugin config (stdin)
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[derive(Args)]
struct CheckArgs {
    /// Container ID
    #[arg(long, env = "CNI_CONTAINERID")]
    container_id: String,
    
    /// Network namespace
    #[arg(long, env = "CNI_NETNS")]
    netns: String,
    
    /// Interface name
    #[arg(long, env = "CNI_IFNAME", default_value = "eth0")]
    if_name: String,
    
    /// Args
    #[arg(long, env = "CNI_ARGS")]
    args: String,
    
    /// Path
    #[arg(long, env = "CNI_PATH")]
    path: Option<String>,
    
    /// Plugin config (stdin)
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    let log_level = cli.log_level.parse::<Level>().unwrap_or(Level::INFO);
    let subscriber = FmtSubscriber::builder()
        .with_max_level(log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)
        .context("Failed to set global subscriber")?;
    
    // Execute command
    let result = match cli.command {
        Commands::Add(args) => cmd_add(args, cli.plugin.as_deref()).await,
        Commands::Del(args) => cmd_del(args, cli.plugin.as_deref()).await,
        Commands::Check(args) => cmd_check(args, cli.plugin.as_deref()).await,
        Commands::Version => {
            println!("rustos-cni version 0.1.0");
            println!("CNI version: {}", cli.cni_version);
            Ok(())
        }
    };
    
    if let Err(e) = result {
        error!("Command failed: {}", e);
        std::process::exit(1);
    }
    
    Ok(())
}

async fn cmd_add(args: AddArgs, plugin_type: Option<&str>) -> Result<()> {
    let request = build_request(args, CniCommand::Add)?;
    
    // Determine plugin type
    let plugin = if let Some(p) = plugin_type {
        parse_plugin_type(p)?
    } else {
        determine_plugin_type(&request)?
    };
    
    let response = execute_plugin(plugin, &request).await?;
    print_response(&response);
    
    Ok(())
}

async fn cmd_del(args: DelArgs, plugin_type: Option<&str>) -> Result<()> {
    let request = build_request(args, CniCommand::Del)?;
    
    let plugin = if let Some(p) = plugin_type {
        parse_plugin_type(p)?
    } else {
        determine_plugin_type(&request)?
    };
    
    let response = execute_plugin(plugin, &request).await?;
    print_response(&response);
    
    Ok(())
}

async fn cmd_check(args: CheckArgs, plugin_type: Option<&str>) -> Result<()> {
    let request = build_request(args, CniCommand::Check)?;
    
    let plugin = if let Some(p) = plugin_type {
        parse_plugin_type(p)?
    } else {
        determine_plugin_type(&request)?
    };
    
    let response = execute_plugin(plugin, &request).await?;
    print_response(&response);
    
    Ok(())
}

fn build_request(args: impl ArgsCommon, command: CniCommand) -> Result<CniRequest> {
    let config = if let Some(config_path) = args.config_path() {
        std::fs::read_to_string(config_path)?
    } else {
        // Read from stdin
        use std::io::Read;
        let mut stdin = std::io::stdin();
        let mut content = String::new();
        stdin.read_to_string(&mut content)?;
        content
    };
    
    let plugin_config: serde_json::Value = serde_json::from_str(&config)?;
    
    Ok(CniRequest {
        cni_version: args.cni_version(),
        command,
        container_id: args.container_id(),
        netns: args.netns(),
        if_name: args.if_name(),
        args: args.args(),
        path: args.path(),
        plugin_config,
    })
}

trait ArgsCommon {
    fn cni_version(&self) -> String;
    fn container_id(&self) -> String;
    fn netns(&self) -> String;
    fn if_name(&self) -> String;
    fn args(&self) -> String;
    fn path(&self) -> Option<String>;
    fn config_path(&self) -> Option<PathBuf>;
}

impl ArgsCommon for AddArgs {
    fn cni_version(&self) -> String { std::env::var("CNI_VERSION").unwrap_or_else(|_| "1.0.0".to_string()) }
    fn container_id(&self) -> String { self.container_id.clone() }
    fn netns(&self) -> String { self.netns.clone() }
    fn if_name(&self) -> String { self.if_name.clone() }
    fn args(&self) -> String { self.args.clone() }
    fn path(&self) -> Option<String> { self.path.clone() }
    fn config_path(&self) -> Option<PathBuf> { self.config.clone() }
}

impl ArgsCommon for DelArgs {
    fn cni_version(&self) -> String { std::env::var("CNI_VERSION").unwrap_or_else(|_| "1.0.0".to_string()) }
    fn container_id(&self) -> String { self.container_id.clone() }
    fn netns(&self) -> String { self.netns.clone() }
    fn if_name(&self) -> String { self.if_name.clone() }
    fn args(&self) -> String { self.args.clone() }
    fn path(&self) -> Option<String> { self.path.clone() }
    fn config_path(&self) -> Option<PathBuf> { self.config.clone() }
}

impl ArgsCommon for CheckArgs {
    fn cni_version(&self) -> String { std::env::var("CNI_VERSION").unwrap_or_else(|_| "1.0.0".to_string()) }
    fn container_id(&self) -> String { self.container_id.clone() }
    fn netns(&self) -> String { self.netns.clone() }
    fn if_name(&self) -> String { self.if_name.clone() }
    fn args(&self) -> String { self.args.clone() }
    fn path(&self) -> Option<String> { self.path.clone() }
    fn config_path(&self) -> Option<PathBuf> { self.config.clone() }
}

fn determine_plugin_type(request: &CniRequest) -> Result<PluginType> {
    let config: rustos_cni_types::PluginConfig = serde_json::from_value(request.plugin_config.clone())?;
    
    match config.plugin_type.as_str() {
        "bridge" => Ok(PluginType::Bridge),
        "macvlan" => Ok(PluginType::Macvlan),
        "ipvlan" => Ok(PluginType::Ipvlan),
        "vlan" => Ok(PluginType::Vlan),
        "host-device" => Ok(PluginType::HostDevice),
        "loopback" => Ok(PluginType::Loopback),
        "ptp" => Ok(PluginType::Ptp),
        "firewall" => Ok(PluginType::Firewall),
        "portmap" => Ok(PluginType::Portmap),
        "tuning" => Ok(PluginType::Tuning),
        "dnsname" => Ok(PluginType::Dnsname),
        "sbr" => Ok(PluginType::Sbr),
        "bandwidth" => Ok(PluginType::Bandwidth),
        _ => Err(anyhow::anyhow!("Unknown plugin type: {}", config.plugin_type)),
    }
}

fn parse_plugin_type(s: &str) -> Result<PluginType> {
    match s {
        "bridge" => Ok(PluginType::Bridge),
        "macvlan" => Ok(PluginType::Macvlan),
        "ipvlan" => Ok(PluginType::Ipvlan),
        "vlan" => Ok(PluginType::Vlan),
        "host-device" => Ok(PluginType::HostDevice),
        "loopback" => Ok(PluginType::Loopback),
        "ptp" => Ok(PluginType::Ptp),
        "firewall" => Ok(PluginType::Firewall),
        "portmap" => Ok(PluginType::Portmap),
        "tuning" => Ok(PluginType::Tuning),
        "dnsname" => Ok(PluginType::Dnsname),
        "sbr" => Ok(PluginType::Sbr),
        "bandwidth" => Ok(PluginType::Bandwidth),
        _ => Err(anyhow::anyhow!("Unknown plugin type: {}", s)),
    }
}

fn print_response(response: &rustos_cni_types::CniResponse) {
    println!("{}", serde_json::to_string_pretty(response).unwrap());
}