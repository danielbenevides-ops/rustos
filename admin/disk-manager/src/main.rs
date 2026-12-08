use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod partition;
mod filesystem;
mod lvm;
mod btrfs;
mod mount;
mod tui;

use partition::PartitionManager;
use filesystem::FilesystemManager;
use lvm::LvmManager;
use btrfs::BtrfsManager;
use mount::MountManager;

#[derive(Parser)]
#[command(name = "diskmgr", version, about = "Disk management tool")]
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
    /// Disk/partition management
    Disk {
        #[command(subcommand)]
        command: DiskCommand,
    },
    /// Filesystem management
    Fs {
        #[command(subcommand)]
        command: FsCommand,
    },
    /// LVM management
    Lvm {
        #[command(subcommand)]
        command: LvmCommand,
    },
    /// Btrfs management
    Btrfs {
        #[command(subcommand)]
        command: BtrfsCommand,
    },
    /// Mount management
    Mount {
        #[command(subcommand)]
        command: MountCommand,
    },
    /// Show disk usage
    Usage,
    /// Show all block devices
    List,
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum DiskCommand {
    /// List all block devices
    List,
    /// Show device details
    Info { device: String },
    /// Create partition table
    Mklabel { device: String, label_type: String },
    /// Create partition
    Mkpart {
        device: String,
        part_type: String,
        fs_type: Option<String>,
        start: String,
        end: String,
    },
    /// Delete partition
    Rm { device: String, partition: u32 },
    /// Resize partition
    Resize { device: String, partition: u32, end: String },
    /// Set partition flag
    Set { device: String, partition: u32, flag: String, state: String },
}

#[derive(Subcommand)]
enum FsCommand {
    /// Create filesystem
    Mkfs {
        device: String,
        fs_type: String,
        /// Label
        #[arg(short, long)]
        label: Option<String>,
        /// Force
        #[arg(short, long)]
        force: bool,
    },
    /// Check filesystem
    Fsck { device: String, fs_type: Option<String> },
    /// Resize filesystem
    Resize { device: String, size: Option<String> },
    /// Label filesystem
    Label { device: String, label: String },
    /// Show filesystem info
    Info { device: String },
}

#[derive(Subcommand)]
enum LvmCommand {
    /// Physical volume management
    Pv {
        #[command(subcommand)]
        command: PvCommand,
    },
    /// Volume group management
    Vg {
        #[command(subcommand)]
        command: VgCommand,
    },
    /// Logical volume management
    Lv {
        #[command(subcommand)]
        command: LvCommand,
    },
}

#[derive(Subcommand)]
enum PvCommand {
    /// Create physical volume
    Create { device: String },
    /// Remove physical volume
    Remove { device: String },
    /// Display physical volumes
    Display,
    /// Scan for physical volumes
    Scan,
}

#[derive(Subcommand)]
enum VgCommand {
    /// Create volume group
    Create { name: String, devices: Vec<String> },
    /// Remove volume group
    Remove { name: String },
    /// Extend volume group
    Extend { name: String, devices: Vec<String> },
    /// Reduce volume group
    Reduce { name: String, devices: Vec<String> },
    /// Display volume groups
    Display,
    /// Rename volume group
    Rename { name: String, new_name: String },
}

#[derive(Subcommand)]
enum LvCommand {
    /// Create logical volume
    Create {
        name: String,
        vg: String,
        size: String,
        /// Thin pool
        #[arg(long)]
        thin: bool,
    },
    /// Remove logical volume
    Remove { vg: String, name: String },
    /// Extend logical volume
    Extend { vg: String, name: String, size: String },
    /// Resize logical volume
    Resize { vg: String, name: String, size: String },
    /// Display logical volumes
    Display,
    /// Rename logical volume
    Rename { vg: String, name: String, new_name: String },
    /// Snapshot logical volume
    Snapshot { vg: String, name: String, snap_name: String, size: String },
}

#[derive(Subcommand)]
enum BtrfsCommand {
    /// Create filesystem
    Mkfs { device: String, label: Option<String> },
    /// Show filesystem usage
    Usage { path: String },
    /// Show filesystem info
    Info { path: String },
    /// Create subvolume
    SubvolCreate { path: String, name: String },
    /// Delete subvolume
    SubvolDelete { path: String },
    /// List subvolumes
    SubvolList { path: String },
    /// Create snapshot
    Snapshot { path: String, name: String, readonly: bool },
    /// Send/receive
    Send { path: String, output: String },
    Receive { path: String, input: String },
    /// Balance
    Balance { path: String },
    /// Scrub
    Scrub { path: String },
    /// Device management
    Device {
        #[command(subcommand)]
        command: BtrfsDeviceCommand,
    },
}

#[derive(Subcommand)]
enum BtrfsDeviceCommand {
    /// Add device
    Add { path: String, device: String },
    /// Remove device
    Remove { path: String, device: String },
    /// Delete device
    Delete { path: String, device: String },
    /// Scan devices
    Scan,
    /// Show device stats
    Stats { path: String },
}

#[derive(Subcommand)]
enum MountCommand {
    /// Mount filesystem
    Mount {
        device: String,
        mountpoint: String,
        /// Filesystem type
        #[arg(short, long)]
        fstype: Option<String>,
        /// Mount options
        #[arg(short, long)]
        options: Vec<String>,
    },
    /// Unmount filesystem
    Unmount { mountpoint: String, #[arg(short, long)] force: bool },
    /// List mounts
    List,
    /// Show mount info
    Info { mountpoint: String },
    /// Bind mount
    Bind { source: String, target: String },
    /// Move mount
    Move { source: String, target: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let part_mgr = PartitionManager::new();
    let fs_mgr = FilesystemManager::new();
    let lvm_mgr = LvmManager::new();
    let btrfs_mgr = BtrfsManager::new();
    let mount_mgr = MountManager::new();

    match cli.command {
        Command::Disk { command } => {
            match command {
                DiskCommand::List => {
                    let disks = part_mgr.list_disks()?;
                    for disk in disks {
                        println!("{}", disk);
                    }
                }
                DiskCommand::Info { device } => {
                    let disk = part_mgr.get_disk(&device)?;
                    println!("{}", disk.detailed());
                }
                DiskCommand::Mklabel { device, label_type } => {
                    part_mgr.create_label(&device, &label_type)?;
                }
                DiskCommand::Mkpart { device, part_type, fs_type, start, end } => {
                    part_mgr.create_partition(&device, &part_type, fs_type.as_deref(), &start, &end)?;
                }
                DiskCommand::Rm { device, partition } => {
                    part_mgr.delete_partition(&device, partition)?;
                }
                DiskCommand::Resize { device, partition, end } => {
                    part_mgr.resize_partition(&device, partition, &end)?;
                }
                DiskCommand::Set { device, partition, flag, state } => {
                    part_mgr.set_partition_flag(&device, partition, &flag, &state)?;
                }
            }
        }
        Command::Fs { command } => {
            match command {
                FsCommand::Mkfs { device, fs_type, label, force } => {
                    fs_mgr.create_filesystem(&device, &fs_type, label.as_deref(), force)?;
                }
                FsCommand::Fsck { device, fs_type } => {
                    fs_mgr.check_filesystem(&device, fs_type.as_deref())?;
                }
                FsCommand::Resize { device, size } => {
                    fs_mgr.resize_filesystem(&device, size.as_deref())?;
                }
                FsCommand::Label { device, label } => {
                    fs_mgr.label_filesystem(&device, &label)?;
                }
                FsCommand::Info { device } => {
                    let info = fs_mgr.get_filesystem_info(&device)?;
                    println!("{}", info);
                }
            }
        }
        Command::Lvm { command } => {
            match command {
                LvmCommand::Pv { command } => {
                    match command {
                        PvCommand::Create { device } => {
                            lvm_mgr.pv_create(&device)?;
                        }
                        PvCommand::Remove { device } => {
                            lvm_mgr.pv_remove(&device)?;
                        }
                        PvCommand::Display => {
                            let pvs = lvm_mgr.pv_display()?;
                            for pv in pvs {
                                println!("{}", pv);
                            }
                        }
                        PvCommand::Scan => {
                            lvm_mgr.pv_scan()?;
                        }
                    }
                }
                LvmCommand::Vg { command } => {
                    match command {
                        VgCommand::Create { name, devices } => {
                            lvm_mgr.vg_create(&name, &devices)?;
                        }
                        VgCommand::Remove { name } => {
                            lvm_mgr.vg_remove(&name)?;
                        }
                        VgCommand::Extend { name, devices } => {
                            lvm_mgr.vg_extend(&name, &devices)?;
                        }
                        VgCommand::Reduce { name, devices } => {
                            lvm_mgr.vg_reduce(&name, &devices)?;
                        }
                        VgCommand::Display => {
                            let vgs = lvm_mgr.vg_display()?;
                            for vg in vgs {
                                println!("{}", vg);
                            }
                        }
                        VgCommand::Rename { name, new_name } => {
                            lvm_mgr.vg_rename(&name, &new_name)?;
                        }
                    }
                }
                LvmCommand::Lv { command } => {
                    match command {
                        LvCommand::Create { name, vg, size, thin } => {
                            lvm_mgr.lv_create(&name, &vg, &size, thin)?;
                        }
                        LvCommand::Remove { vg, name } => {
                            lvm_mgr.lv_remove(&vg, &name)?;
                        }
                        LvCommand::Extend { vg, name, size } => {
                            lvm_mgr.lv_extend(&vg, &name, &size)?;
                        }
                        LvCommand::Resize { vg, name, size } => {
                            lvm_mgr.lv_resize(&vg, &name, &size)?;
                        }
                        LvCommand::Display => {
                            let lvs = lvm_mgr.lv_display()?;
                            for lv in lvs {
                                println!("{}", lv);
                            }
                        }
                        LvCommand::Rename { vg, name, new_name } => {
                            lvm_mgr.lv_rename(&vg, &name, &new_name)?;
                        }
                        LvCommand::Snapshot { vg, name, snap_name, size } => {
                            lvm_mgr.lv_snapshot(&vg, &name, &snap_name, &size)?;
                        }
                    }
                }
            }
        }
        Command::Btrfs { command } => {
            match command {
                BtrfsCommand::Mkfs { device, label } => {
                    btrfs_mgr.mkfs(&device, label.as_deref())?;
                }
                BtrfsCommand::Usage { path } => {
                    let usage = btrfs_mgr.usage(&path)?;
                    println!("{}", usage);
                }
                BtrfsCommand::Info { path } => {
                    let info = btrfs_mgr.info(&path)?;
                    println!("{}", info);
                }
                BtrfsCommand::SubvolCreate { path, name } => {
                    btrfs_mgr.subvol_create(&path, &name)?;
                }
                BtrfsCommand::SubvolDelete { path } => {
                    btrfs_mgr.subvol_delete(&path)?;
                }
                BtrfsCommand::SubvolList { path } => {
                    let subvols = btrfs_mgr.subvol_list(&path)?;
                    for sv in subvols {
                        println!("{}", sv);
                    }
                }
                BtrfsCommand::Snapshot { path, name, readonly } => {
                    btrfs_mgr.snapshot(&path, &name, readonly)?;
                }
                BtrfsCommand::Send { path, output } => {
                    btrfs_mgr.send(&path, &output)?;
                }
                BtrfsCommand::Receive { path, input } => {
                    btrfs_mgr.receive(&path, &input)?;
                }
                BtrfsCommand::Balance { path } => {
                    btrfs_mgr.balance(&path)?;
                }
                BtrfsCommand::Scrub { path } => {
                    btrfs_mgr.scrub(&path)?;
                }
                BtrfsCommand::Device { command } => {
                    match command {
                        BtrfsDeviceCommand::Add { path, device } => {
                            btrfs_mgr.device_add(&path, &device)?;
                        }
                        BtrfsDeviceCommand::Remove { path, device } => {
                            btrfs_mgr.device_remove(&path, &device)?;
                        }
                        BtrfsDeviceCommand::Delete { path, device } => {
                            btrfs_mgr.device_delete(&path, &device)?;
                        }
                        BtrfsDeviceCommand::Scan => {
                            btrfs_mgr.device_scan()?;
                        }
                        BtrfsDeviceCommand::Stats { path } => {
                            let stats = btrfs_mgr.device_stats(&path)?;
                            println!("{}", stats);
                        }
                    }
                }
            }
        }
        Command::Mount { command } => {
            match command {
                MountCommand::Mount { device, mountpoint, fstype, options } => {
                    mount_mgr.mount(&device, &mountpoint, fstype.as_deref(), &options)?;
                }
                MountCommand::Unmount { mountpoint, force } => {
                    mount_mgr.unmount(&mountpoint, force)?;
                }
                MountCommand::List => {
                    let mounts = mount_mgr.list_mounts()?;
                    for mnt in mounts {
                        println!("{}", mnt);
                    }
                }
                MountCommand::Info { mountpoint } => {
                    let info = mount_mgr.get_mount_info(&mountpoint)?;
                    println!("{}", info);
                }
                MountCommand::Bind { source, target } => {
                    mount_mgr.bind_mount(&source, &target)?;
                }
                MountCommand::Move { source, target } => {
                    mount_mgr.move_mount(&source, &target)?;
                }
            }
        }
        Command::Usage => {
            let disks = part_mgr.list_disks()?;
            for disk in disks {
                println!("{}", disk.usage());
            }
        }
        Command::List => {
            let disks = part_mgr.list_disks()?;
            for disk in disks {
                println!("{}", disk.summary());
            }
        }
        Command::Interactive => {
            tui::run_tui(part_mgr, fs_mgr, lvm_mgr, btrfs_mgr, mount_mgr).await?;
        }
    }

    Ok(())
}