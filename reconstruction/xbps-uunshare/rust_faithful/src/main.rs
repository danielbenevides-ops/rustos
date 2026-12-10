//! xbps-uunshare - XBPS utility to chroot and bind mount with Linux user namespaces
//!
//! Faithful Rust reconstruction of the C implementation from void-linux/xbps.
//! Preserves all behavior, interfaces, and error semantics.

use clap::{Parser, CommandFactory};
use log::error;
use std::fs;
use std::path::PathBuf;
use std::process;

mod cli;
mod error;
mod linux_impl;

use crate::error::{Result, XbpsUunshareError};
use crate::cli::Cli;

fn main() {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));

    let cli = Cli::parse();

    if cli.version {
        println!("{}", env!("CARGO_PKG_VERSION"));
        process::exit(0);
    }

    if cli.help {
        // Clap will handle --help automatically, but if we get here, print help manually
        Cli::command().print_help().unwrap();
        println!();
        process::exit(0);
    }

    if let Err(e) = run(cli) {
        error!("{}", e);
        process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    #[cfg(target_os = "linux")]
    let bind_mounts = cli.bind_mounts();
    let chroot_dir = cli.chroot_dir.ok_or_else(||
        XbpsUunshareError::InvalidArgument("missing chroot directory".to_string()))?;
    let cmd = cli.command.ok_or_else(|| 
        XbpsUunshareError::InvalidArgument("missing command".to_string()))?;
    let cmd_args = cli.command_args;

    // Never allow chrootdir == /
    if chroot_dir == PathBuf::from("/") {
        return Err(XbpsUunshareError::InvalidArgument(
            "/ is not allowed to be used as chrootdir".to_string(),
        ));
    }

    // Make chrootdir absolute
    let chroot_dir = if chroot_dir.is_absolute() {
        chroot_dir
    } else {
        std::env::current_dir()?.join(chroot_dir)
    };

    let chroot_dir = fs::canonicalize(&chroot_dir)
        .map_err(|e| XbpsUunshareError::InvalidArgument(format!("realpath rootdir: {}", e)))?;

    #[cfg(target_os = "linux")]
    {
        linux_impl::run_unshare(&chroot_dir, &cmd, &cmd_args, &bind_mounts)
    }

    #[cfg(not(target_os = "linux"))]
    {
        Err(XbpsUunshareError::UnsupportedPlatform(
            "xbps-uunshare requires Linux with user namespace support".to_string()
        ))
    }
}