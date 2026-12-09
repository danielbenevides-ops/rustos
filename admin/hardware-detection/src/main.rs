use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use tracing::{info, warn};

mod pci;
mod usb;
mod sensors;
mod cpu;
mod memory;
mod tui;

use pci::PciManager;
use usb::UsbManager;
use sensors::SensorsManager;
use cpu::CpuManager;
use memory::MemoryManager;

#[derive(Parser)]
#[command(name = "hwd", version, about = "Hardware detection tool")]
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
    /// PCI devices
    Pci {
        #[command(subcommand)]
        command: PciCommand,
    },
    /// USB devices
    Usb {
        #[command(subcommand)]
        command: UsbCommand,
    },
    /// Sensors (temperature, voltage, fan)
    Sensors {
        #[command(subcommand)]
        command: SensorsCommand,
    },
    /// CPU information
    Cpu {
        #[command(subcommand)]
        command: CpuCommand,
    },
    /// Memory information
    Memory {
        #[command(subcommand)]
        command: MemoryCommand,
    },
    /// All hardware info
    All,
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum PciCommand {
    /// List all PCI devices
    List,
    /// Show device details
    Show { device: String },
    /// Show tree
    Tree,
    /// Verbose output
    Verbose,
}

#[derive(Subcommand)]
enum UsbCommand {
    /// List all USB devices
    List,
    /// Show device details
    Show { device: String },
    /// Show tree
    Tree,
    /// Verbose output
    Verbose,
}

#[derive(Subcommand)]
enum SensorsCommand {
    /// Show all sensors
    List,
    /// Show specific chip
    Show { chip: String },
    /// Watch sensors
    Watch,
}

#[derive(Subcommand)]
enum CpuCommand {
    /// Show CPU info
    Info,
    /// Show CPU topology
    Topology,
    /// Show CPU cache
    Cache,
    /// Show CPU frequencies
    Frequency,
}

#[derive(Subcommand)]
enum MemoryCommand {
    /// Show memory info
    Info,
    /// Show memory slots
    Slots,
    /// Show memory usage
    Usage,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let pci_mgr = PciManager::new();
    let usb_mgr = UsbManager::new();
    let sensors_mgr = SensorsManager::new();
    let cpu_mgr = CpuManager::new();
    let memory_mgr = MemoryManager::new();

    match cli.command {
        Command::Pci { command } => {
            match command {
                PciCommand::List => {
                    let devices = pci_mgr.list_devices()?;
                    for dev in devices {
                        println!("{}", dev);
                    }
                }
                PciCommand::Show { device } => {
                    let dev = pci_mgr.get_device(&device)?;
                    println!("{}", dev.detailed());
                }
                PciCommand::Tree => {
                    let tree = pci_mgr.get_tree()?;
                    println!("{}", tree);
                }
                PciCommand::Verbose => {
                    let devices = pci_mgr.list_devices_verbose()?;
                    for dev in devices {
                        println!("{}", dev.detailed());
                    }
                }
            }
        }
        Command::Usb { command } => {
            match command {
                UsbCommand::List => {
                    let devices = usb_mgr.list_devices()?;
                    for dev in devices {
                        println!("{}", dev);
                    }
                }
                UsbCommand::Show { device } => {
                    let dev = usb_mgr.get_device(&device)?;
                    println!("{}", dev.detailed());
                }
                UsbCommand::Tree => {
                    let tree = usb_mgr.get_tree()?;
                    println!("{}", tree);
                }
                UsbCommand::Verbose => {
                    let devices = usb_mgr.list_devices_verbose()?;
                    for dev in devices {
                        println!("{}", dev.detailed());
                    }
                }
            }
        }
        Command::Sensors { command } => {
            match command {
                SensorsCommand::List => {
                    let sensors = sensors_mgr.list_sensors()?;
                    for sensor in sensors {
                        println!("{}", sensor);
                    }
                }
                SensorsCommand::Show { chip } => {
                    let chip_sensors = sensors_mgr.get_chip_sensors(&chip)?;
                    for sensor in chip_sensors {
                        println!("{}", sensor);
                    }
                }
                SensorsCommand::Watch => {
                    sensors_mgr.watch_sensors().await?;
                }
            }
        }
        Command::Cpu { command } => {
            match command {
                CpuCommand::Info => {
                    let info = cpu_mgr.get_info()?;
                    println!("{}", info);
                }
                CpuCommand::Topology => {
                    let topo = cpu_mgr.get_topology()?;
                    println!("{}", topo);
                }
                CpuCommand::Cache => {
                    let cache = cpu_mgr.get_cache()?;
                    println!("{}", cache);
                }
                CpuCommand::Frequency => {
                    let freq = cpu_mgr.get_frequency()?;
                    println!("{}", freq);
                }
            }
        }
        Command::Memory { command } => {
            match command {
                MemoryCommand::Info => {
                    let info = memory_mgr.get_info()?;
                    println!("{}", info);
                }
                MemoryCommand::Slots => {
                    let slots = memory_mgr.get_slots()?;
                    for slot in slots {
                        println!("{}", slot);
                    }
                }
                MemoryCommand::Usage => {
                    let usage = memory_mgr.get_usage()?;
                    println!("{}", usage);
                }
            }
        }
        Command::All => {
            println!("=== PCI Devices ===");
            let devices = pci_mgr.list_devices()?;
            for dev in devices {
                println!("{}", dev);
            }
            
            println!("\n=== USB Devices ===");
            let devices = usb_mgr.list_devices()?;
            for dev in devices {
                println!("{}", dev);
            }
            
            println!("\n=== Sensors ===");
            let sensors = sensors_mgr.list_sensors()?;
            for sensor in sensors {
                println!("{}", sensor);
            }
            
            println!("\n=== CPU ===");
            let info = cpu_mgr.get_info()?;
            println!("{}", info);
            
            println!("\n=== Memory ===");
            let info = memory_mgr.get_info()?;
            println!("{}", info);
        }
        Command::Interactive => {
            tui::run_tui(pci_mgr, usb_mgr, sensors_mgr, cpu_mgr, memory_mgr).await?;
        }
    }

    Ok(())
}