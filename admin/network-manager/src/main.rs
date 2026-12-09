use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::net::IpAddr;
use std::path::PathBuf;
use tracing::{info, warn};

mod dhcpcd;
mod wifi;
mod wireguard;
mod vlan;
mod interface;
mod tui;

use dhcpcd::DhcpcdManager;
use wifi::WifiManager;
use wireguard::WireGuardManager;
use vlan::VlanManager;
use interface::InterfaceManager;

#[derive(Parser)]
#[command(name = "netmgr", version, about = "Network manager")]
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
    /// Interface management
    Interface {
        #[command(subcommand)]
        command: InterfaceCommand,
    },
    /// DHCP client management
    Dhcpcd {
        #[command(subcommand)]
        command: DhcpcdCommand,
    },
    /// WiFi management
    Wifi {
        #[command(subcommand)]
        command: WifiCommand,
    },
    /// WireGuard management
    Wireguard {
        #[command(subcommand)]
        command: WireguardCommand,
    },
    /// VLAN management
    Vlan {
        #[command(subcommand)]
        command: VlanCommand,
    },
    /// Show network status
    Status,
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum InterfaceCommand {
    /// List all interfaces
    List,
    /// Show interface details
    Show { interface: String },
    /// Bring interface up
    Up { interface: String },
    /// Bring interface down
    Down { interface: String },
    /// Set IP address
    SetIp { interface: String, ip: IpAddr, prefix: u8 },
    /// Add IP address
    AddIp { interface: String, ip: IpAddr, prefix: u8 },
    /// Delete IP address
    DelIp { interface: String, ip: IpAddr },
    /// Set MTU
    SetMtu { interface: String, mtu: u16 },
    /// Set MAC address
    SetMac { interface: String, mac: String },
}

#[derive(Subcommand)]
enum DhcpcdCommand {
    /// Start dhcpcd
    Start { interface: Option<String> },
    /// Stop dhcpcd
    Stop { interface: Option<String> },
    /// Restart dhcpcd
    Restart { interface: Option<String> },
    /// Show dhcpcd status
    Status,
    /// Show leases
    Leases,
    /// Release lease
    Release { interface: String },
    /// Renew lease
    Renew { interface: String },
}

#[derive(Subcommand)]
enum WifiCommand {
    /// Scan for networks
    Scan { interface: String },
    /// Connect to network
    Connect { interface: String, ssid: String, password: Option<String> },
    /// Disconnect
    Disconnect { interface: String },
    /// List saved networks
    List,
    /// Show current connection
    Status { interface: String },
    /// Add network profile
    Add { interface: String, ssid: String, password: String },
    /// Remove network profile
    Remove { interface: String, ssid: String },
}

#[derive(Subcommand)]
enum WireguardCommand {
    /// List interfaces
    List,
    /// Show interface details
    Show { interface: String },
    /// Create interface
    Create { interface: String, private_key: String, listen_port: Option<u16> },
    /// Delete interface
    Delete { interface: String },
    /// Add peer
    AddPeer {
        interface: String,
        public_key: String,
        endpoint: Option<String>,
        allowed_ips: Vec<String>,
        persistent_keepalive: Option<u16>,
    },
    /// Remove peer
    RemovePeer { interface: String, public_key: String },
    /// Set peer endpoint
    SetEndpoint { interface: String, public_key: String, endpoint: String },
    /// Set peer allowed IPs
    SetAllowedIps { interface: String, public_key: String, allowed_ips: Vec<String> },
    /// Generate key pair
    Genkey,
    /// Show public key
    Pubkey { private_key: String },
}

#[derive(Subcommand)]
enum VlanCommand {
    /// List VLANs
    List,
    /// Create VLAN
    Create { interface: String, vlan_id: u16 },
    /// Delete VLAN
    Delete { interface: String },
    /// Show VLAN details
    Show { interface: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let iface_mgr = InterfaceManager::new();
    let dhcpcd_mgr = DhcpcdManager::new();
    let wifi_mgr = WifiManager::new();
    let wg_mgr = WireGuardManager::new();
    let vlan_mgr = VlanManager::new();

    match cli.command {
        Command::Interface { command } => {
            match command {
                InterfaceCommand::List => {
                    let interfaces = iface_mgr.list_interfaces()?;
                    for iface in interfaces {
                        println!("{}", iface);
                    }
                }
                InterfaceCommand::Show { interface } => {
                    let iface = iface_mgr.get_interface(&interface)?;
                    println!("{}", iface.detailed());
                }
                InterfaceCommand::Up { interface } => {
                    iface_mgr.up(&interface)?;
                    info!("Interface {} up", interface);
                }
                InterfaceCommand::Down { interface } => {
                    iface_mgr.down(&interface)?;
                    info!("Interface {} down", interface);
                }
                InterfaceCommand::SetIp { interface, ip, prefix } => {
                    iface_mgr.set_ip(&interface, ip, prefix)?;
                }
                InterfaceCommand::AddIp { interface, ip, prefix } => {
                    iface_mgr.add_ip(&interface, ip, prefix)?;
                }
                InterfaceCommand::DelIp { interface, ip } => {
                    iface_mgr.del_ip(&interface, ip)?;
                }
                InterfaceCommand::SetMtu { interface, mtu } => {
                    iface_mgr.set_mtu(&interface, mtu)?;
                }
                InterfaceCommand::SetMac { interface, mac } => {
                    iface_mgr.set_mac(&interface, &mac)?;
                }
            }
        }
        Command::Dhcpcd { command } => {
            match command {
                DhcpcdCommand::Start { interface } => {
                    dhcpcd_mgr.start(interface.as_deref())?;
                }
                DhcpcdCommand::Stop { interface } => {
                    dhcpcd_mgr.stop(interface.as_deref())?;
                }
                DhcpcdCommand::Restart { interface } => {
                    dhcpcd_mgr.restart(interface.as_deref())?;
                }
                DhcpcdCommand::Status => {
                    let status = dhcpcd_mgr.status()?;
                    println!("{}", status);
                }
                DhcpcdCommand::Leases => {
                    let leases = dhcpcd_mgr.leases()?;
                    for lease in leases {
                        println!("{}", lease);
                    }
                }
                DhcpcdCommand::Release { interface } => {
                    dhcpcd_mgr.release(&interface)?;
                }
                DhcpcdCommand::Renew { interface } => {
                    dhcpcd_mgr.renew(&interface)?;
                }
            }
        }
        Command::Wifi { command } => {
            match command {
                WifiCommand::Scan { interface } => {
                    let networks = wifi_mgr.scan(&interface).await?;
                    for net in networks {
                        println!("{}", net);
                    }
                }
                WifiCommand::Connect { interface, ssid, password } => {
                    wifi_mgr.connect(&interface, &ssid, password.as_deref()).await?;
                }
                WifiCommand::Disconnect { interface } => {
                    wifi_mgr.disconnect(&interface).await?;
                }
                WifiCommand::List => {
                    let profiles = wifi_mgr.list_profiles().await?;
                    for profile in profiles {
                        println!("{}", profile);
                    }
                }
                WifiCommand::Status { interface } => {
                    let status = wifi_mgr.status(&interface).await?;
                    println!("{}", status);
                }
                WifiCommand::Add { interface, ssid, password } => {
                    wifi_mgr.add_profile(&interface, &ssid, &password).await?;
                }
                WifiCommand::Remove { interface, ssid } => {
                    wifi_mgr.remove_profile(&interface, &ssid).await?;
                }
            }
        }
        Command::Wireguard { command } => {
            match command {
                WireguardCommand::List => {
                    let interfaces = wg_mgr.list_interfaces()?;
                    for iface in interfaces {
                        println!("{}", iface);
                    }
                }
                WireguardCommand::Show { interface } => {
                    let iface = wg_mgr.get_interface(&interface)?;
                    println!("{}", iface.detailed());
                }
                WireguardCommand::Create { interface, private_key, listen_port } => {
                    wg_mgr.create_interface(&interface, &private_key, listen_port)?;
                }
                WireguardCommand::Delete { interface } => {
                    wg_mgr.delete_interface(&interface)?;
                }
                WireguardCommand::AddPeer { interface, public_key, endpoint, allowed_ips, persistent_keepalive } => {
                    wg_mgr.add_peer(&interface, &public_key, endpoint.as_deref(), &allowed_ips, persistent_keepalive)?;
                }
                WireguardCommand::RemovePeer { interface, public_key } => {
                    wg_mgr.remove_peer(&interface, &public_key)?;
                }
                WireguardCommand::SetEndpoint { interface, public_key, endpoint } => {
                    wg_mgr.set_endpoint(&interface, &public_key, &endpoint)?;
                }
                WireguardCommand::SetAllowedIps { interface, public_key, allowed_ips } => {
                    wg_mgr.set_allowed_ips(&interface, &public_key, &allowed_ips)?;
                }
                WireguardCommand::Genkey => {
                    let (private, public) = wg_mgr.generate_keys()?;
                    println!("Private: {}", private);
                    println!("Public:  {}", public);
                }
                WireguardCommand::Pubkey { private_key } => {
                    let public = wg_mgr.private_to_public(&private_key)?;
                    println!("{}", public);
                }
            }
        }
        Command::Vlan { command } => {
            match command {
                VlanCommand::List => {
                    let vlans = vlan_mgr.list_vlans()?;
                    for vlan in vlans {
                        println!("{}", vlan);
                    }
                }
                VlanCommand::Create { interface, vlan_id } => {
                    vlan_mgr.create_vlan(&interface, vlan_id)?;
                }
                VlanCommand::Delete { interface } => {
                    vlan_mgr.delete_vlan(&interface)?;
                }
                VlanCommand::Show { interface } => {
                    let vlan = vlan_mgr.get_vlan(&interface)?;
                    println!("{}", vlan.detailed());
                }
            }
        }
        Command::Status => {
            let interfaces = iface_mgr.list_interfaces()?;
            for iface in interfaces {
                println!("{}", iface.summary());
            }
        }
        Command::Interactive => {
            tui::run_tui(iface_mgr, dhcpcd_mgr, wifi_mgr, wg_mgr, vlan_mgr).await?;
        }
    }

    Ok(())
}