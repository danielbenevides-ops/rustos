//! Command-line interface definitions

use clap::{Parser, Subcommand, ValueEnum, Arg, ArgAction};
use std::path::PathBuf;

/// Compression formats supported by xbps-rindex
#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum Compression {
    None,
    Gzip,
    Bzip2,
    Lz4,
    Xz,
    Zstd,
}

impl Default for Compression {
    fn default() -> Self {
        Compression::Zstd
    }
}

impl From<Compression> for String {
    fn from(c: Compression) -> Self {
        match c {
            Compression::None => "none".to_string(),
            Compression::Gzip => "gzip".to_string(),
            Compression::Bzip2 => "bzip2".to_string(),
            Compression::Lz4 => "lz4".to_string(),
            Compression::Xz => "xz".to_string(),
            Compression::Zstd => "zstd".to_string(),
        }
    }
}

/// Main CLI structure
#[derive(Parser, Debug)]
#[command(
    name = "xbps-rindex",
    version,
    about = "XBPS repository index management tool",
    long_about = None,
    disable_help_subcommand = true,
    arg_required_else_help = true
)]
pub struct Cli {
    /// Debug mode shown to stderr
    #[arg(short = 'd', long = "debug", global = true)]
    pub debug: bool,

    /// Force mode to overwrite entry in add mode
    #[arg(short = 'f', long = "force", global = true)]
    pub force: bool,

    /// Verbose messages
    #[arg(short = 'v', long = "verbose", global = true)]
    pub verbose: bool,

    /// Consider file hashes for cleaning up packages
    #[arg(long = "hashcheck", global = true)]
    pub hashcheck: bool,

    /// Compression format: none, gzip, bzip2, lz4, xz, zstd (default)
    #[arg(long = "compression", value_enum, global = true, default_value = "zstd")]
    pub compression: Compression,

    /// Path to the private key for signing
    #[arg(long = "privkey", global = true)]
    pub privkey: Option<PathBuf>,

    /// Signature details, i.e "name <email>"
    #[arg(long = "signedby", global = true)]
    pub signedby: Option<String>,

    /// Show XBPS version
    #[arg(short = 'V', long = "version", global = true)]
    pub version: bool,

    /// Mode of operation
    #[command(subcommand)]
    pub mode: Mode,
}

impl Cli {
    /// Convert CLI flags to libxbps flags
    pub fn flags(&self) -> u32 {
        let mut flags = 0;
        if self.debug {
            flags |= crate::xbps::XBPS_FLAG_DEBUG as u32;
        }
        if self.verbose {
            flags |= crate::xbps::XBPS_FLAG_VERBOSE as u32;
        }
        flags
    }
}

/// Operation modes
#[derive(Debug, Subcommand)]
pub enum Mode {
    /// Add package(s) to repository index
    #[command(name = "add", alias = "a")]
    Add {
        /// Repository directory and package files
        #[arg(required = true, num_args = 1..)]
        packages: Vec<PathBuf>,
        /// Force mode to overwrite entry in add mode
        #[arg(short = 'f', long = "force")]
        force: bool,
        /// Package architecture (e.g. x86_64, i686, aarch64, noarch)
        #[arg(short = 'A', long = "architecture")]
        architecture: Option<String>,
    },

    /// Clean repository index
    #[command(name = "clean", alias = "c")]
    Clean {
        /// Repository directory
        #[arg(required = true)]
        repodir: PathBuf,
        /// Consider file hashes for cleaning up packages
        #[arg(long = "hashcheck")]
        hashcheck: bool,
    },

    /// Remove obsolete packages from repository
    #[command(name = "remove-obsoletes", alias = "r")]
    RemoveObsoletes {
        /// Repository directory
        #[arg(required = true)]
        repodir: PathBuf,
    },

    /// Initialize repository metadata signature
    #[command(name = "sign", alias = "s")]
    Sign {
        /// Repository directory
        #[arg(required = true)]
        repodir: PathBuf,
        /// Path to the private key for signing
        #[arg(long = "privkey")]
        privkey: Option<PathBuf>,
        /// Signature details, i.e "name <email>"
        #[arg(long = "signedby")]
        signedby: Option<String>,
    },

    /// Sign binary package archive(s)
    #[command(name = "sign-pkg", alias = "S")]
    SignPkg {
        /// Package file(s) to sign
        #[arg(required = true, num_args = 1..)]
        packages: Vec<PathBuf>,
        /// Path to the private key for signing
        #[arg(long = "privkey")]
        privkey: Option<PathBuf>,
        /// Force mode to overwrite existing signature
        #[arg(short = 'f', long = "force")]
        force: bool,
    },
}