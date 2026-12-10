//! rustos-mkiso - RUSTOS ISO image builder
//!
//! Builds bootable ISO images for RUSTOS with:
//! - Rust kernel
//! - runit init system
//! - Base packages (xbps, coreutils, busybox, etc.)
//! - Desktop environment (niri, waybar, foot, etc.)
//! - yamiwall animated wallpaper

pub mod boot;
pub mod cli;
pub mod commands;
pub mod config;
pub mod error;
pub mod iso;
pub mod profile;
pub mod rootfs;
pub mod util;
pub mod xbps;

use crate::cli::Cli;
use crate::commands::execute_command;
use crate::config::Config;
use crate::error::Result;
use clap::Parser;

const PROGRAM_NAME: &str = "rustos-mkiso";

pub fn run() -> Result<()> {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));

    let cli = Cli::parse();

    if cli.version {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    // Load configuration
    let config = if let Some(config_path) = &cli.config {
        Config::from_file(config_path)?
    } else {
        Config::default()
    };

    // Apply CLI overrides
    let config = config.with_overrides(cli.overrides());

    // Execute subcommand or default build
    if let Some(command) = cli.command {
        execute_command(&config, &command)
    } else {
        // Default to build
        let profile_name = cli.profile.clone();
        execute_command(
            &config,
            &crate::cli::Command::Build {
                profile: Some(profile_name),
            },
        )
    }
}
