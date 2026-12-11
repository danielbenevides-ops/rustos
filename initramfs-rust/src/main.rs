//! Initramfs Generator - Main Entry Point
//!
//! A complete initramfs generator with module system, kernel dependency resolution,
//! firmware handling, compression, microcode loading, and hook system.

mod module;
mod kernel;
mod firmware;
mod compression;
mod microcode;
mod hooks;
mod profile;
mod windows;
mod builder;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use builder::InitramfsBuilder;
use profile::ProfileManager;

#[derive(Parser)]
#[command(name = "initramfs-gen")]
#[command(about = "Initramfs Generator - Create initramfs images with full module support")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Configuration profile to use
    #[arg(short, long, global = true, value_name = "PROFILE")]
    profile: Option<String>,

    /// Output directory
    #[arg(short, long, global = true, value_name = "DIR", default_value = ".")]
    output: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Build initramfs from profile
    Build {
        /// Profile name or path
        #[arg(value_name = "PROFILE")]
        profile: String,

        /// Kernel version (auto-detect if not specified)
        #[arg(short, long, value_name = "VERSION")]
        kernel: Option<String>,

        /// Compression algorithm
        #[arg(short, long, value_name = "ALGO", value_parser = clap::value_parser!(CompressionAlgo))]
        compression: Option<CompressionAlgo>,

        /// Output filename
        #[arg(short, long, value_name = "FILE")]
        output: Option<String>,
    },

    /// List available modules
    ListModules {
        /// Filter by category
        #[arg(short, long, value_name = "CATEGORY")]
        category: Option<String>,
    },

    /// Show module dependencies
    Deps {
        /// Module name
        #[arg(value_name = "MODULE")]
        module: String,
    },

    /// Validate profile
    Validate {
        /// Profile path
        #[arg(value_name = "PROFILE")]
        profile: String,
    },

    /// Generate default profile
    GenProfile {
        /// Output path
        #[arg(short, long, value_name = "FILE", default_value = "profile.toml")]
        output: String,
    },

    /// Test initramfs in QEMU (Windows-compatible)
    Test {
        /// Initramfs path
        #[arg(value_name = "INITRAMFS")]
        initramfs: String,

        /// Kernel path
        #[arg(short, long, value_name = "KERNEL")]
        kernel: String,

        /// Memory in MB
        #[arg(short, long, default_value = "512")]
        memory: u32,
    },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum CompressionAlgo {
    Zstd,
    Gzip,
    Xz,
    Lz4,
}

impl From<CompressionAlgo> for compression::Algorithm {
    fn from(algo: CompressionAlgo) -> Self {
        match algo {
            CompressionAlgo::Zstd => compression::Algorithm::Zstd,
            CompressionAlgo::Gzip => compression::Algorithm::Gzip,
            CompressionAlgo::Xz => compression::Algorithm::Xz,
            CompressionAlgo::Lz4 => compression::Algorithm::Lz4,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let level = if cli.verbose { Level::DEBUG } else { Level::INFO };
    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        match cli.command {
            Commands::Build { profile, kernel, compression, output } => {
                build_initramfs(profile, kernel, compression, output, &cli.output).await
            }
            Commands::ListModules { category } => list_modules(category).await,
            Commands::Deps { module } => show_deps(module).await,
            Commands::Validate { profile } => validate_profile(profile).await,
            Commands::GenProfile { output } => generate_profile(output).await,
            Commands::Test { initramfs, kernel, memory } => test_initramfs(initramfs, kernel, memory).await,
        }
    })
}

async fn build_initramfs(
    profile_name: String,
    kernel_version: Option<String>,
    compression: Option<CompressionAlgo>,
    output_name: Option<String>,
    output_dir: &str,
) -> Result<()> {
    info!("Building initramfs from profile: {}", profile_name);

    let mut profile_mgr = ProfileManager::new()?;
    let profile = profile_mgr.load_profile(&profile_name).await?;

    let kernel_ver = kernel_version.unwrap_or_else(|| kernel::detect_kernel_version().unwrap_or_default());

    let mut builder = InitramfsBuilder::new(&profile, &kernel_ver)?;
    if !profile.build.source_roots.is_empty() {
        builder.set_source_roots(profile.build.source_roots.iter().map(std::path::PathBuf::from).collect());
    }

    if let Some(algo) = compression {
        builder.set_compression(algo.into());
    }

    let output_path = output_name.unwrap_or_else(|| format!("initramfs-{}.img", kernel_ver));
    let output_path = std::path::Path::new(output_dir).join(output_path);

    builder.build(&output_path).await?;

    info!("Initramfs created: {}", output_path.display());
    Ok(())
}

async fn list_modules(category: Option<String>) -> Result<()> {
    let registry = module::ModuleRegistry::load_default()?;
    let modules = registry.get_all();
    let modules = if let Some(cat) = category {
        let cat = match cat.to_lowercase().as_str() {
            "base" => module::ModuleCategory::Base,
            "busybox" => module::ModuleCategory::Busybox,
            "kmod" => module::ModuleCategory::Kmod,
            "udevd" => module::ModuleCategory::Udevd,
            "runit" => module::ModuleCategory::Runit,
            "network" => module::ModuleCategory::Network,
            "filesystem" => module::ModuleCategory::Filesystem,
            "crypto" => module::ModuleCategory::Crypto,
            _ => module::ModuleCategory::Custom,
        };
        modules.into_iter().filter(|m| m.category == cat).collect()
    } else {
        modules
    };

    for m in modules {
        println!("{:20} [{}] - {}", m.name, m.category, m.description);
    }
    Ok(())
}

async fn show_deps(module_name: String) -> Result<()> {
    let deps = kernel::resolve_dependencies(&module_name).await?;
    println!("Dependencies for {}:", module_name);
    for dep in deps {
        println!("  {}", dep);
    }
    Ok(())
}

async fn validate_profile(profile_path: String) -> Result<()> {
    let profile_mgr = ProfileManager::new()?;
    profile_mgr.validate(&profile_path).await?;
    println!("Profile is valid");
    Ok(())
}

async fn generate_profile(output: String) -> Result<()> {
    let profile = profile::Profile::default();
    let content = toml::to_string_pretty(&profile)?;
    std::fs::write(&output, content)?;
    println!("Default profile generated: {}", output);
    Ok(())
}

async fn test_initramfs(initramfs: String, kernel: String, memory: u32) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        windows::test_in_qemu(&initramfs, &kernel, memory).await?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        anyhow::bail!("QEMU testing only supported on Windows in this build");
    }
    Ok(())
}