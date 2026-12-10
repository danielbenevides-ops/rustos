//! Command-line interface for rustos-mkiso

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::config::Overrides;

/// rustos-mkiso - RUSTOS ISO image builder
#[derive(Parser, Debug)]
#[command(
    name = "rustos-mkiso",
    version,
    about = "RUSTOS ISO image builder",
    long_about = "Builds bootable ISO images for RUSTOS with Rust kernel, runit, and desktop environment"
)]
pub struct Cli {
    /// Profile to build
    #[arg(short, long, value_name = "PROFILE", default_value = "desktop")]
    pub profile: String,

    /// Architecture
    #[arg(short, long, value_name = "ARCH")]
    pub arch: Option<String>,

    /// Output directory
    #[arg(short, long, value_name = "DIR")]
    pub output_dir: Option<PathBuf>,

    /// Number of parallel jobs
    #[arg(short, long, value_name = "N")]
    pub jobs: Option<usize>,

    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Dry run mode (don't actually create ISO)
    #[arg(long)]
    pub dry_run: bool,

    /// Keep temporary files
    #[arg(long)]
    pub keep_temp: bool,

    /// Configuration file
    #[arg(short, long, value_name = "FILE", default_value = "rustos-mkiso.toml")]
    pub config: Option<PathBuf>,

    /// GPG key ID for signing
    #[arg(long, value_name = "KEY_ID")]
    pub gpg_key: Option<String>,

    /// Kernel command line parameters
    #[arg(long, value_name = "PARAMS", num_args = 1..)]
    pub kernel_params: Vec<String>,

    /// Extra packages to install
    #[arg(long, value_name = "PKG", num_args = 1..)]
    pub extra_packages: Vec<String>,

    /// Packages to exclude
    #[arg(long, value_name = "PKG", num_args = 1..)]
    pub exclude_packages: Vec<String>,

    /// ISO label
    #[arg(long, value_name = "LABEL")]
    pub iso_label: Option<String>,

    /// Repository URL (can be used multiple times)
    #[arg(long, value_name = "URL", num_args = 1..)]
    pub repository: Vec<String>,

    /// Repository name (must match --repository count)
    #[arg(long, value_name = "NAME", num_args = 1..)]
    pub repo_name: Vec<String>,

    /// Show version and exit
    #[arg(short = 'V', long)]
    pub version: bool,

    /// Subcommand
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Build ISO image
    Build {
        /// Profile to build
        #[arg(short, long, value_name = "PROFILE")]
        profile: Option<String>,
    },

    /// List available profiles
    ListProfiles,

    /// Show profile details
    ShowProfile {
        /// Profile name
        name: String,
    },

    /// Validate configuration
    Validate,

    /// Generate default configuration file
    GenerateConfig {
        /// Output file
        #[arg(short, long, value_name = "FILE", default_value = "rustos-mkiso.toml")]
        output: PathBuf,
    },

    /// Clean temporary files
    Clean {
        /// Temp directory to clean
        #[arg(short, long, value_name = "DIR")]
        temp_dir: Option<PathBuf>,
    },

    /// Verify ISO image
    Verify {
        /// ISO file to verify
        iso: PathBuf,
    },
}

impl Cli {
    /// Convert CLI args to configuration overrides
    pub fn overrides(&self) -> Overrides {
        let mut repos = Vec::new();
        for (url, name) in self.repository.iter().zip(self.repo_name.iter()) {
            repos.push(crate::config::RepositoryConfig {
                url: url.clone(),
                name: name.clone(),
                enabled: true,
                signed: true,
                gpg_key: None,
            });
        }

        Overrides {
            arch: self.arch.clone(),
            profile: None, // handled separately
            output_dir: self.output_dir.clone(),
            jobs: self.jobs,
            verbose: Some(self.verbose),
            dry_run: Some(self.dry_run),
            keep_temp: Some(self.keep_temp),
            gpg_key: self.gpg_key.clone(),
            repositories: if repos.is_empty() { None } else { Some(repos) },
            kernel_params: if self.kernel_params.is_empty() {
                None
            } else {
                Some(self.kernel_params.clone())
            },
            extra_packages: if self.extra_packages.is_empty() {
                None
            } else {
                Some(self.extra_packages.clone())
            },
            exclude_packages: if self.exclude_packages.is_empty() {
                None
            } else {
                Some(self.exclude_packages.clone())
            },
            iso_label: self.iso_label.clone(),
        }
    }
}
