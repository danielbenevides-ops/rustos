//! rustos-network-tools: Network utilities for rustos

use clap::Parser;

mod ip;
mod ss;
mod ping;
mod netstat;
mod route;
mod arp;
mod hostname;

use ip::Ip;
use ss::Ss;
use ping::Ping;
use netstat::Netstat;
use route::Route;
use arp::Arp;
use hostname::Hostname;

#[derive(Parser, Debug)]
#[command(name = "rustos-net", version, about = "Network utilities")]
enum Command {
    /// Show / manipulate routing, devices, policy routing and tunnels
    Ip(Ip),
    /// Socket statistics
    Ss(Ss),
    /// Send ICMP ECHO_REQUEST packets
    Ping(Ping),
    /// Network statistics
    Netstat(Netstat),
    /// Show / manipulate IP routing table
    Route(Route),
    /// Manipulate ARP cache
    Arp(Arp),
    /// Show or set system hostname
    Hostname(Hostname),
}

fn main() {
    let cmd = Command::parse();
    
    let result = match cmd {
        Command::Ip(cmd) => cmd.run(),
        Command::Ss(cmd) => cmd.run(),
        Command::Ping(cmd) => cmd.run(),
        Command::Netstat(cmd) => cmd.run(),
        Command::Route(cmd) => cmd.run(),
        Command::Arp(cmd) => cmd.run(),
        Command::Hostname(cmd) => cmd.run(),
    };
    
    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}