use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{error, info};

mod builder;
mod chroot;
mod lint;
mod repo;
mod template;

use builder::{BuildConfig, BuildResult, Builder};
use chroot::Chroot;
use lint::{LintConfig, Linter};
use num_cpus;
use repo::{RepoConfig, Repository};
use template::Template;

#[derive(Parser)]
#[command(
    name = "xbps-src",
    version,
    about = "Rust implementation of xbps-src package build system"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Root directory for templates
    #[arg(short, long, default_value = "templates")]
    templates_dir: PathBuf,

    /// Root directory for build output
    #[arg(short, long, default_value = "builddir")]
    build_dir: PathBuf,

    /// Root directory for hostdir (downloaded sources, etc.)
    #[arg(long, default_value = "hostdir")]
    host_dir: PathBuf,

    /// Repository directory for binary packages
    #[arg(long, default_value = "repo")]
    repo_dir: PathBuf,

    /// Number of parallel jobs
    #[arg(short, long, default_value_t = num_cpus::get())]
    jobs: usize,

    /// Enable verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Cross-compilation target triplet
    #[arg(long)]
    target: Option<String>,

    /// Architecture
    #[arg(long)]
    arch: Option<String>,

    /// Skip linting
    #[arg(long)]
    no_lint: bool,

    /// Keep build directory on failure
    #[arg(long)]
    keep_build_dir: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Build a package from template
    Build {
        /// Package name(s) to build
        packages: Vec<String>,

        /// Build dependencies only
        #[arg(long)]
        deps_only: bool,

        /// Force rebuild even if package exists
        #[arg(long)]
        force: bool,

        /// Ignore dependencies
        #[arg(long)]
        ignore_deps: bool,
    },

    /// Build all packages in a category
    BuildCategory {
        category: String,

        /// Force rebuild even if package exists
        #[arg(long)]
        force: bool,
    },

    /// Show package information
    Show { package: String },

    /// Lint a template
    Lint {
        package: String,

        /// Fix linting issues automatically
        #[arg(long)]
        fix: bool,
    },

    /// Clean build artifacts
    Clean {
        /// Package to clean (clean all if not specified)
        package: Option<String>,

        /// Clean everything including downloaded sources
        #[arg(long)]
        all: bool,
    },

    /// Generate repository index
    Index {
        /// Repository directory
        #[arg(long)]
        repo_dir: Option<PathBuf>,

        /// Sign packages
        #[arg(long)]
        sign: bool,
    },

    /// Show dependency graph
    DepGraph {
        package: String,

        /// Show reverse dependencies
        #[arg(long)]
        reverse: bool,

        /// Output format (dot, json, text)
        #[arg(long, default_value = "text")]
        format: String,
    },

    /// Update checksums for a package
    Checksum { package: String },

    /// Show build order for packages
    BuildOrder { packages: Vec<String> },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize tracing
    let filter = if cli.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = BuildConfig {
        templates_dir: cli.templates_dir,
        build_dir: cli.build_dir,
        host_dir: cli.host_dir,
        repo_dir: cli.repo_dir,
        jobs: cli.jobs,
        target: cli.target,
        arch: cli.arch,
        lint: !cli.no_lint,
        keep_build_dir: cli.keep_build_dir,
    };

    let builder = Builder::new(config.clone()).await?;

    match cli.command {
        Commands::Build {
            packages,
            deps_only,
            force,
            ignore_deps,
        } => {
            if packages.is_empty() {
                error!("No packages specified");
                std::process::exit(1);
            }
            for pkg in packages {
                let result = builder
                    .build_package(&pkg, force, ignore_deps, deps_only)
                    .await?;
                match result {
                    BuildResult::Success => info!("Successfully built {}", pkg),
                    BuildResult::Skipped => info!("Skipped {} (already built)", pkg),
                    BuildResult::Failed(e) => {
                        error!("Failed to build {}: {}", pkg, e);
                        std::process::exit(1);
                    }
                }
            }
        }
        Commands::BuildCategory { category, force } => {
            builder.build_category(&category, force).await?;
        }
        Commands::Show { package } => {
            let template = builder.load_template(&package).await?;
            println!("{}", template);
        }
        Commands::Lint { package, fix } => {
            let template = builder.load_template(&package).await?;
            let linter = Linter::new(LintConfig { fix });
            let issues = linter.lint(&template)?;
            if issues.is_empty() {
                info!("No linting issues found");
            } else {
                for issue in issues {
                    println!("{}", issue);
                }
                if !fix {
                    std::process::exit(1);
                }
            }
        }
        Commands::Clean { package, all } => {
            builder.clean(package.as_deref(), all).await?;
        }
        Commands::Index { repo_dir, sign } => {
            let repo_dir = repo_dir.unwrap_or_else(|| config.repo_dir.clone());
            let repo = Repository::new(RepoConfig { repo_dir, sign });
            repo.generate_index().await?;
        }
        Commands::DepGraph {
            package,
            reverse,
            format,
        } => {
            builder.show_dep_graph(&package, reverse, &format).await?;
        }
        Commands::Checksum { package } => {
            builder.update_checksums(&package).await?;
        }
        Commands::BuildOrder { packages } => {
            let order = builder.compute_build_order(&packages).await?;
            for pkg in order {
                println!("{}", pkg);
            }
        }
    }

    Ok(())
}
