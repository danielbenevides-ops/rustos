//! xbps-rindex - XBPS Repository Index Management Tool
//!
//! Faithful Rust reconstruction of the C implementation from void-linux/xbps.
//! Preserves all behavior, interfaces, and error semantics.

use clap::Parser;
use log::{error, info};
use std::path::PathBuf;
use std::process;

mod cli;
mod commands;
mod crypto;
mod error;
mod repo;
mod util;
mod xbps;

use crate::error::{Result, XbpsRindexError};
use crate::cli::{Cli, Mode, Compression};
use crate::commands::index::{index_add, index_clean};
use crate::commands::remove_obsoletes::remove_obsoletes;
use crate::commands::sign::{sign_repo, sign_pkgs};

const PROGRAM_NAME: &str = "xbps-rindex";

fn main() {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));

    let cli = Cli::parse();

    if cli.version {
        println!("{}", env!("CARGO_PKG_VERSION"));
        process::exit(0);
    }

    // Initialize libxbps handle
    let mut handle = match xbps::Handle::new() {
        Ok(h) => h,
        Err(e) => {
            error!("failed to initialize libxbps: {}", e);
            process::exit(1);
        }
    };

    // Set flags from CLI
    handle.set_flags(cli.flags());

    // Execute the requested mode
    let compression: String = cli.compression.into();
    let result = match cli.mode {
        Mode::Add { packages, force, architecture } => index_add(&mut handle, &packages, force, Some(compression.clone()), architecture),
        Mode::Clean { repodir, hashcheck: _ } => index_clean(&mut handle, &repodir, cli.hashcheck, Some(compression.clone())),
        Mode::RemoveObsoletes { repodir } => remove_obsoletes(&mut handle, &repodir),
        Mode::Sign { repodir, privkey: _, signedby: _ } => sign_repo(&mut handle, &repodir, cli.privkey, cli.signedby, Some(compression.clone())),
        Mode::SignPkg { packages, privkey: _, force: _ } => sign_pkgs(&mut handle, &packages, cli.privkey, cli.force),
    };

    if let Err(e) = result {
        error!("{}", e);
        process::exit(1);
    }
}