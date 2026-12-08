//! Command-line interface for mkiso

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::config::{GlobalConfig, Overrides, RepositoryConfig};

/// mkiso - Void Linux ISO image builder
#[derive(Parser, Debug)]
#[command(name = "mkiso", version, about = "Void Linux ISO image builder", long_about = None)]
pub struct Cli {
    /// Configuration file
    #[arg(short, long, value_name = "FILE")]
    pub config: Option<PathBuf>,
    
    /// Target architecture
    #[arg(short, long, value_name = "ARCH")]
    pub arch: Option<String>,
    
    /// Profile to build
    #[arg(short, long, value_name = "PROFILE", default_value = "base")]
    pub profile: String,
    
    /// Output directory
    #[arg(short, long, value_name = "DIR")]
    pub output_dir: Option<PathBuf>,
    
    /// Temporary directory
    #[arg(long, value_name = "DIR")]
    pub temp_dir: Option<PathBuf>,
    
    /// Number of parallel jobs
    #[arg(short, long, value_name = "N")]
    pub jobs: Option<usize>,
    
    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,
    
    /// Dry run (don't create ISO)
    #[arg(long)]
    pub dry_run: bool,
    
    /// Keep temporary files on failure
    #[arg(long)]
    pub keep_temp: bool,
    
    /// GPG key ID for signing
    #[arg(long, value_name = "KEYID")]
    pub gpg_key: Option<String>,
    
    /// GPG passphrase
    #[arg(long, value_name = "PASSPHRASE")]
    pub gpg_passphrase: Option<String>,
    
    /// Additional kernel parameters
    #[arg(long, value_name = "PARAMS", num_args = 1..)]
    pub kernel_params: Vec<String>,
    
    /// Additional packages to install
    #[arg(long, value_name = "PKG", num_args = 1..)]
    pub extra_packages: Vec<String>,
    
    /// Packages to exclude
    #[arg(long, value_name = "PKG", num_args = 1..)]
    pub exclude_packages: Vec<String>,
    
    /// Repository URLs (can be specified multiple times)
    #[arg(long, value_name = "URL", num_args = 1..)]
    pub repository: Vec<String>,
    
    /// Repository names (corresponding to --repository)
    #[arg(long, value_name = "NAME", num_args = 1..)]
    pub repo_name: Vec<String>,
    
    /// ISO label
    #[arg(long, value_name = "LABEL")]
    pub iso_label: Option<String>,
    
    /// Skip GPG signing
    #[arg(long)]
    pub no_sign: bool,
    
    /// Skip checksum generation
    #[arg(long)]
    pub no_checksums: bool,
    
    /// Force overwrite existing files
    #[arg(long)]
    pub force: bool,
    
    /// Subcommand
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Subcommands
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Build an ISO image
    Build {
        /// Profile to build (overrides --profile)
        #[arg(value_name = "PROFILE")]
        profile: Option<String>,
    },
    
    /// List available profiles
    ListProfiles,
    
    /// Show profile details
    ShowProfile {
        /// Profile name
        #[arg(value_name = "PROFILE")]
        profile: String,
    },
    
    /// Validate configuration
    Validate,
    
    /// Generate default configuration file
    GenerateConfig {
        /// Output file
        #[arg(short, long, value_name = "FILE", default_value = "mkiso.toml")]
        output: PathBuf,
    },
    
    /// Clean temporary files
    Clean {
        /// Temporary directory
        #[arg(long, value_name = "DIR")]
        temp_dir: Option<PathBuf>,
    },
    
    /// Verify ISO image
    Verify {
        /// ISO file to verify
        #[arg(value_name = "ISO")]
        iso_file: PathBuf,
        
        /// GPG signature file
        #[arg(long, value_name = "FILE")]
        signature: Option<PathBuf>,
        
        /// Checksums file
        #[arg(long, value_name = "FILE")]
        checksums: Option<PathBuf>,
    },
}

/// Architecture enum for validation
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Arch {
    X86_64,
    X86_64Musl,
    Aarch64,
    Armv7,
    Armv6,
    I686,
    Riscv64,
}

impl From<Arch> for String {
    fn from(arch: Arch) -> Self {
        match arch {
            Arch::X86_64 => "x86_64".to_string(),
            Arch::X86_64Musl => "x86_64-musl".to_string(),
            Arch::Aarch64 => "aarch64".to_string(),
            Arch::Armv7 => "armv7".to_string(),
            Arch::Armv6 => "armv6".to_string(),
            Arch::I686 => "i686".to_string(),
            Arch::Riscv64 => "riscv64".to_string(),
        }
    }
}

/// Compression algorithms for squashfs
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Compression {
    Gzip,
    Lzo,
    Xz,
    Zstd,
    Lz4,
}

impl From<Compression> for String {
    fn from(comp: Compression) -> Self {
        match comp {
            Compression::Gzip => "gzip".to_string(),
            Compression::Lzo => "lzo".to_string(),
            Compression::Xz => "xz".to_string(),
            Compression::Zstd => "zstd".to_string(),
            Compression::Lz4 => "lz4".to_string(),
        }
    }
}

/// Output format for lists
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
    Yaml,
}

/// Bootloader type
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum BootloaderType {
    GrubBios,
    GrubEfi,
    Both,
}

impl Cli {
    /// Get global configuration from CLI args
    pub fn global_config(&self) -> GlobalConfig {
        let mut config = GlobalConfig::default();
        
        if let Some(arch) = &self.arch {
            config.arch = arch.clone();
        }
        config.default_profile = self.profile.clone();
        
        if let Some(output_dir) = &self.output_dir {
            config.output_dir = output_dir.clone();
        }
        if let Some(temp_dir) = &self.temp_dir {
            config.temp_dir = temp_dir.clone();
        }
        if let Some(jobs) = self.jobs {
            config.jobs = jobs;
        }
        config.verbose = self.verbose;
        config.dry_run = self.dry_run;
        config.keep_temp = self.keep_temp;
        config.gpg_key = self.gpg_key.clone();
        config.gpg_passphrase = self.gpg_passphrase.clone();
        
        // Build repositories from --repository and --repo-name
        if !self.repository.is_empty() {
            config.repositories = self.repository.iter().enumerate().map(|(i, url)| {
                RepositoryConfig {
                    url: url.clone(),
                    name: self.repo_name.get(i).cloned().unwrap_or_else(|| format!("repo{}", i)),
                    enabled: true,
                    signed: true,
                    gpg_key: None,
                }
            }).collect();
        }
        
        config
    }
    
    /// Get overrides from CLI args
    pub fn overrides(&self) -> Overrides {
        Overrides {
            arch: self.arch.clone(),
            profile: Some(self.profile.clone()),
            output_dir: self.output_dir.clone(),
            jobs: self.jobs,
            verbose: Some(self.verbose),
            dry_run: Some(self.dry_run),
            keep_temp: Some(self.keep_temp),
            gpg_key: self.gpg_key.clone(),
            repositories: if !self.repository.is_empty() {
                Some(self.repository.iter().enumerate().map(|(i, url)| {
                    RepositoryConfig {
                        url: url.clone(),
                        name: self.repo_name.get(i).cloned().unwrap_or_else(|| format!("repo{}", i)),
                        enabled: true,
                        signed: true,
                        gpg_key: None,
                    }
                }).collect())
            } else {
                None
            },
            kernel_params: if self.kernel_params.is_empty() { None } else { Some(self.kernel_params.clone()) },
            extra_packages: if self.extra_packages.is_empty() { None } else { Some(self.extra_packages.clone()) },
            exclude_packages: if self.exclude_packages.is_empty() { None } else { Some(self.exclude_packages.clone()) },
            iso_label: self.iso_label.clone(),
        }
    }
}