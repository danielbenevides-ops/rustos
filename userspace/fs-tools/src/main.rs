//! rustos-fs-tools: Filesystem utilities for rustos

use clap::Parser;

mod mount;
mod umount;
mod fsck;
mod mkfs;
mod blkid;
mod lsblk;
mod findmnt;
mod df;
mod du;

use mount::Mount;
use umount::Umount;
use fsck::Fsck;
use mkfs::Mkfs;
use blkid::Blkid;
use lsblk::Lsblk;
use findmnt::Findmnt;
use df::Df;
use du::Du;

#[derive(Parser, Debug)]
#[command(name = "rustos-fs", version, about = "Filesystem utilities")]
enum Command {
    /// Mount filesystem
    Mount(Mount),
    /// Unmount filesystem
    Umount(Umount),
    /// Check and repair filesystem
    Fsck(Fsck),
    /// Create filesystem
    Mkfs(Mkfs),
    /// Locate/print block device attributes
    Blkid(Blkid),
    /// List block devices
    Lsblk(Lsblk),
    /// Find filesystem mounts
    Findmnt(Findmnt),
    /// Report file system disk space usage
    Df(Df),
    /// Estimate file space usage
    Du(Du),
}

fn main() {
    let cmd = Command::parse();
    
    let result = match cmd {
        Command::Mount(cmd) => cmd.run(),
        Command::Umount(cmd) => cmd.run(),
        Command::Fsck(cmd) => cmd.run(),
        Command::Mkfs(cmd) => cmd.run(),
        Command::Blkid(cmd) => cmd.run(),
        Command::Lsblk(cmd) => cmd.run(),
        Command::Findmnt(cmd) => cmd.run(),
        Command::Df(cmd) => cmd.run(),
        Command::Du(cmd) => cmd.run(),
    };
    
    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}