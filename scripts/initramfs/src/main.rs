//! RUSTOS Initramfs Generator Integration
//! CLI tool to build initramfs using initramfs-rust with real kernel modules

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use log::info;

mod config;
mod generator;

use config::{InitramfsConfig, CompressionAlgorithm, HostOnlyMode};
use generator::InitramfsGenerator;

#[derive(Parser)]
#[command(name = "initramfs-build")]
#[command(about = "RUSTOS Initramfs Generator using initramfs-rust", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Project root directory
    #[arg(long, global = true, default_value = ".")]
    project_root: PathBuf,

    /// Verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Quiet output
    #[arg(short, long, global = true)]
    quiet: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate initramfs
    Generate {
        /// Kernel version (empty = auto-detect)
        #[arg(short, long)]
        kernel: Option<String>,

        /// Kernel modules directory (empty = auto-detect)
        #[arg(short, long)]
        kernel_dir: Option<PathBuf>,

        /// Output initramfs file
        #[arg(short, long, default_value = "initramfs-linux.img")]
        output: PathBuf,

        /// Compression algorithm
        #[arg(long, default_value = "zstd")]
        compression: String,

        /// Compression level (zstd: 1-19)
        #[arg(long, default_value = "19")]
        compress_level: i32,

        /// Host-only mode
        #[arg(long, default_value = "auto")]
        host_only: String,

        /// Enable early microcode
        #[arg(long, default_value = "true")]
        early_microcode: bool,

        /// Configuration file
        #[arg(short, long)]
        config: Option<PathBuf>,

        /// Dry run (show what would be installed)
        #[arg(long)]
        dry_run: bool,
    },

    /// Generate initramfs for ISO
    GenerateIso {
        /// ISO output directory
        #[arg(short, long)]
        iso_dir: PathBuf,

        /// Kernel version
        #[arg(short, long)]
        kernel: Option<String>,

        /// Kernel modules directory
        #[arg(short, long)]
        kernel_dir: Option<PathBuf>,

        /// Kernel command line
        #[arg(long, default_value = "root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img")]
        kernel_cmdline: String,
    },

    /// Update mkiso configuration to use generated initramfs
    UpdateMkiso {
        /// Path to mkiso.toml
        #[arg(short, long, default_value = "reconstruction/mkiso-rust/rust_faithful/mkiso.toml")]
        mkiso_toml: PathBuf,
    },

    /// Show default configuration
    ShowConfig,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logger
    let log_level = if cli.verbose {
        "debug"
    } else if cli.quiet {
        "error"
    } else {
        "info"
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(log_level)).init();

    let project_root = std::fs::canonicalize(&cli.project_root)
        .context("Failed to resolve project root")?;

    match cli.command {
        Commands::Generate {
            kernel,
            kernel_dir,
            output,
            compression,
            compress_level,
            host_only,
            early_microcode,
            config,
            dry_run,
        } => {
            let mut initramfs_config = if let Some(config_path) = config {
                InitramfsConfig::from_file(&config_path)?
            } else {
                InitramfsConfig::default()
            };

            // Override with CLI arguments
            if let Some(k) = kernel {
                initramfs_config.kernel_version = Some(k);
            }
            if let Some(kd) = kernel_dir {
                initramfs_config.kernel_dir = Some(kd);
            }
            initramfs_config.output = output;
            initramfs_config.compression = CompressionAlgorithm::from_str(&compression)
                .context("Invalid compression algorithm")?;
            initramfs_config.compress_level = Some(compress_level);
            initramfs_config.host_only = HostOnlyMode::from_str(&host_only)
                .context("Invalid host-only mode")?;
            initramfs_config.early_microcode = early_microcode;
            initramfs_config.dry_run = dry_run;

            let generator = InitramfsGenerator::new(initramfs_config, project_root)?;
            let output_path = generator.build()?;
            info!("Initramfs generated: {}", output_path.display());
        }

        Commands::GenerateIso {
            iso_dir,
            kernel,
            kernel_dir,
            kernel_cmdline,
        } => {
            let mut initramfs_config = InitramfsConfig::default();

            if let Some(k) = kernel {
                initramfs_config.kernel_version = Some(k);
            }
            if let Some(kd) = kernel_dir {
                initramfs_config.kernel_dir = Some(kd);
            }
            initramfs_config.output = iso_dir.join("boot").join("initramfs-linux.img");
            initramfs_config.kernel_cmdline = Some(kernel_cmdline);

            let generator = InitramfsGenerator::new(initramfs_config, project_root)?;
            let output_path = generator.build_for_iso(&iso_dir)?;
            info!("Initramfs generated for ISO: {}", output_path.display());
        }

        Commands::UpdateMkiso { mkiso_toml } => {
            let mkiso_path = project_root.join(mkiso_toml);
            update_mkiso_config(&mkiso_path)?;
            info!("Updated mkiso configuration: {}", mkiso_path.display());
        }

        Commands::ShowConfig => {
            let config = InitramfsConfig::default();
            println!("{}", toml::to_string_pretty(&config)?);
        }
    }

    Ok(())
}

fn update_mkiso_config(mkiso_toml_path: &Path) -> Result<()> {
    use std::fs;

    let content = fs::read_to_string(mkiso_toml_path)?;
    let mut config: toml::Value = content.parse()?;

    // Update kernel_params in profiles to include initrd
    if let Some(profiles) = config.get_mut("profiles") {
        if let Some(profiles_table) = profiles.as_table_mut() {
            for (_, profile) in profiles_table {
                if let Some(profile_table) = profile.as_table_mut() {
                    // Update kernel_params to include initrd
                    if let Some(kernel_params) = profile_table.get_mut("kernel_params") {
                        if let Some(params_array) = kernel_params.as_array_mut() {
                            // Check if initrd is already in params
                            let has_initrd = params_array.iter().any(|v| {
                                v.as_str().map(|s| s.contains("initrd")).unwrap_or(false)
                            });
                            if !has_initrd {
                                params_array.push(toml::Value::String(
                                    "initrd=initramfs-linux.img".to_string()
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    // Write back
    let new_content = toml::to_string_pretty(&config)?;
    fs::write(mkiso_toml_path, new_content)?;

    Ok(())
}