//! Command-line interface definitions for xbps-uunshare

use clap::{Parser, ArgGroup};
use std::path::PathBuf;

/// Main CLI structure
#[derive(Parser, Debug)]
#[command(
    name = "xbps-uunshare",
    version,
    about = "XBPS utility to chroot and bind mount with Linux user namespaces",
    long_about = None,
    disable_help_subcommand = true,
    arg_required_else_help = false
)]
pub struct Cli {
    /// Bind mounts <src> into <dir>/<dest> (read-write)
    #[arg(short = 'b', long = "bind-rw", value_name = "SRC:DEST", action = clap::ArgAction::Append)]
    pub bind_rw: Vec<String>,

    /// Show XBPS version
    #[arg(short = 'V', long = "version")]
    pub version: bool,

    /// Show usage
    #[arg(short = 'h', long = "help")]
    pub help: bool,

    /// Chroot directory
    #[arg(required = false)]
    pub chroot_dir: Option<PathBuf>,

    /// Command to execute
    #[arg(required = false)]
    pub command: Option<String>,

    /// Command arguments
    #[arg(required = false, num_args = 0..)]
    pub command_args: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BindMount {
    pub src: String,
    pub dest: String,
}

impl Cli {
    pub fn bind_mounts(&self) -> Vec<BindMount> {
        self.bind_rw.iter().filter_map(|bm| {
            let parts: Vec<&str> = bm.splitn(2, ':').collect();
            if parts.len() == 2 && !parts[0].is_empty() && !parts[1].is_empty() {
                Some(BindMount {
                    src: parts[0].to_string(),
                    dest: parts[1].to_string(),
                })
            } else {
                None
            }
        }).collect()
    }
}