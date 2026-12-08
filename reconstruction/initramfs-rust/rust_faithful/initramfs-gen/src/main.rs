//! Initramfs generator - main CLI entry point

use std::{
    path::{Path, PathBuf},
    process,
    time::Instant,
};

use clap::{Parser, Subcommand, ValueEnum};
use initramfs_core::{
    Config, CompressionAlgorithm, Error, HostOnlyMode, InstallPlan, Installer, KernelInfo,
    KernelVersion, ModuleDatabase, Result,
    cpio::create_initramfs_compressed,
    init::generate_init,
    utils::command_exists,
};
use tracing::{debug, info, warn, Level};
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(name = "initramfs-gen")]
#[command(about = "Initramfs generator (dracut-like)", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Kernel version to use (default: current)
    #[arg(short, long, global = true)]
    kernel: Option<String>,

    /// Kernel modules directory
    #[arg(short = 'k', long, global = true)]
    kernel_dir: Option<PathBuf>,

    /// Output file
    #[arg(short, long, global = true)]
    output: Option<PathBuf>,

    /// Compression algorithm
    #[arg(short, long, global = true, value_enum)]
    compression: Option<CompressionArg>,

    /// Compression level
    #[arg(long, global = true)]
    compress_level: Option<i32>,

    /// Host-only mode
    #[arg(long, global = true, value_enum)]
    host_only: Option<HostOnlyArg>,

    /// Add kernel drivers
    #[arg(long, global = true)]
    add_drivers: Vec<String>,

    /// Force kernel drivers
    #[arg(long, global = true)]
    force_drivers: Vec<String>,

    /// Omit kernel drivers
    #[arg(long, global = true)]
    omit_drivers: Vec<String>,

    /// Add modules
    #[arg(long, global = true)]
    add_modules: Vec<String>,

    /// Force modules
    #[arg(long, global = true)]
    force_modules: Vec<String>,

    /// Omit modules
    #[arg(long, global = true)]
    omit_modules: Vec<String>,

    /// Install items
    #[arg(long, global = true)]
    install: Vec<String>,

    /// Install optional items
    #[arg(long, global = true)]
    install_optional: Vec<String>,

    /// Verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Quiet output
    #[arg(short, long, global = true)]
    quiet: bool,

    /// Debug output
    #[arg(long, global = true)]
    debug: bool,

    /// Dry run
    #[arg(long, global = true)]
    dry_run: bool,

    /// No compression
    #[arg(long, global = true)]
    no_compress: bool,

    /// Show modules
    #[arg(long, global = true)]
    show_modules: bool,

    /// List modules
    #[arg(long, global = true)]
    list_modules: bool,

    /// Kernel only
    #[arg(long, global = true)]
    kernel_only: bool,

    /// No kernel
    #[arg(long, global = true)]
    no_kernel: bool,

    /// Configuration files
    #[arg(short = 'c', long = "conf", global = true)]
    config_files: Vec<PathBuf>,

    /// Early microcode
    #[arg(long, global = true)]
    early_microcode: bool,

    /// No early microcode
    #[arg(long, global = true)]
    no_early_microcode: bool,

    /// Reproducible build
    #[arg(long, global = true)]
    reproducible: bool,

    /// No reproducible build
    #[arg(long, global = true)]
    no_reproducible: bool,

    /// Strip binaries
    #[arg(long, global = true)]
    strip: bool,

    /// Hardlink files
    #[arg(long, global = true)]
    hardlink: bool,

    /// No hardlink
    #[arg(long, global = true)]
    no_hardlink: bool,

    /// Kernel command line
    #[arg(long, global = true)]
    kernel_cmdline: Option<String>,

    /// Kernel command line file
    #[arg(long, global = true)]
    kernel_cmdline_file: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Generate initramfs
    Generate {
        /// Output file (required unless --dry-run)
        output: Option<PathBuf>,
    },
    /// List modules in initramfs
    List {
        /// Input initramfs file
        input: PathBuf,
    },
    /// Verify initramfs
    Verify {
        /// Input initramfs file
        input: PathBuf,
    },
    /// Extract initramfs
    Extract {
        /// Input initramfs file
        input: PathBuf,
        /// Output directory
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Show module dependencies
    Modules {
        /// Module name
        module: Option<String>,
    },
}

#[derive(Clone, ValueEnum, Debug)]
enum CompressionArg {
    Gzip,
    Xz,
    Zstd,
    Lz4,
    Cat,
}

impl From<CompressionArg> for CompressionAlgorithm {
    fn from(arg: CompressionArg) -> Self {
        match arg {
            CompressionArg::Gzip => CompressionAlgorithm::Gzip,
            CompressionArg::Xz => CompressionAlgorithm::Xz,
            CompressionArg::Zstd => CompressionAlgorithm::Zstd,
            CompressionArg::Lz4 => CompressionAlgorithm::Lz4,
            CompressionArg::Cat => CompressionAlgorithm::Cat,
        }
    }
}

#[derive(Clone, ValueEnum, Debug)]
enum HostOnlyArg {
    HostOnly,
    NoHostOnly,
    Auto,
}

impl From<HostOnlyArg> for HostOnlyMode {
    fn from(arg: HostOnlyArg) -> Self {
        match arg {
            HostOnlyArg::HostOnly => HostOnlyMode::HostOnly,
            HostOnlyArg::NoHostOnly => HostOnlyMode::NoHostOnly,
            HostOnlyArg::Auto => HostOnlyMode::Auto,
        }
    }
}

fn main() {
    let cli = Cli::parse();
    init_logging(&cli);

    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        process::exit(1);
    }
}

fn init_logging(cli: &Cli) {
    let level = if cli.debug {
        Level::DEBUG
    } else if cli.verbose {
        Level::INFO
    } else if cli.quiet {
        Level::WARN
    } else {
        Level::INFO
    };

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive(level.into()))
        .with_target(false)
        .init();
}

fn run(cli: Cli) -> Result<()> {
    let start = Instant::now();

    // Load configuration
    let mut config = load_config(&cli)?;

    // Override with CLI arguments
    apply_cli_overrides(&mut config, &cli)?;

    // Detect kernel version
    let kernel_version = if let Some(k) = &cli.kernel {
        KernelVersion::new(k.clone())
    } else {
        KernelVersion::current()?
    };

    info!("Kernel version: {}", kernel_version);

    // Load kernel info
    let kernel_info = KernelInfo::detect(config.kernel_dir.as_deref())?;
    config.kernel_dir = Some(kernel_info.module_dir.clone());

    // Load module database
    let module_db = ModuleDatabase::load(&kernel_info.module_dir)?;

    // Show modules if requested
    if cli.show_modules || cli.list_modules {
        list_modules(&module_db, cli.list_modules);
        return Ok(());
    }

    // Handle subcommands
    match cli.command {
        Commands::Generate { output } => {
            generate_initramfs(config, module_db, kernel_version, output, cli.dry_run)?;
        }
        Commands::List { input } => {
            list_initramfs(&input)?;
        }
        Commands::Verify { input } => {
            verify_initramfs(&input)?;
        }
        Commands::Extract { input, output } => {
            extract_initramfs(&input, output.as_deref())?;
        }
        Commands::Modules { module } => {
            if let Some(m) = module {
                show_module_deps(&module_db, &m)?;
            } else {
                list_all_modules(&module_db);
            }
        }
    }

    info!("Completed in {:.2}s", start.elapsed().as_secs_f64());
    Ok(())
}

fn load_config(cli: &Cli) -> Result<Config> {
    let mut config = Config::default();

    // Load default config files
    let default_configs = [
        "/etc/dracut.conf",
        "/etc/dracut.conf.d/",
        "/usr/lib/dracut/dracut.conf.d/",
    ];

    for path in &default_configs {
        let p = Path::new(path);
        if p.exists() {
            if p.is_dir() {
                for entry in std::fs::read_dir(p)? {
                    let entry = entry?;
                    if entry.path().extension().and_then(|s| s.to_str()) == Some("conf") {
                        let file_config = Config::load_from_file(&entry.path())?;
                        config.merge(file_config);
                    }
                }
            } else {
                let file_config = Config::load_from_file(p)?;
                config.merge(file_config);
            }
        }
    }

    // Load user-specified config files
    for path in &cli.config_files {
        if path.exists() {
            let file_config = Config::load_from_file(path)?;
            config.merge(file_config);
        }
    }

    Ok(config)
}

fn apply_cli_overrides(config: &mut Config, cli: &Cli) -> Result<()> {
    if let Some(c) = &cli.compression {
        config.compression = c.clone().into();
    }
    if let Some(l) = cli.compress_level {
        config.compress_level = Some(l);
    }
    if let Some(h) = &cli.host_only {
        config.host_only = h.clone().into();
    }
    if !cli.add_drivers.is_empty() {
        config.add_drivers.extend(cli.add_drivers.clone());
    }
    if !cli.force_drivers.is_empty() {
        config.force_drivers.extend(cli.force_drivers.clone());
    }
    if !cli.omit_drivers.is_empty() {
        config.omit_drivers.extend(cli.omit_drivers.clone());
    }
    if !cli.add_modules.is_empty() {
        config.add_modules.extend(cli.add_modules.clone());
    }
    if !cli.force_modules.is_empty() {
        config.force_modules.extend(cli.force_modules.clone());
    }
    if !cli.omit_modules.is_empty() {
        config.omit_modules.extend(cli.omit_modules.clone());
    }
    if !cli.install.is_empty() {
        config.install_items.extend(cli.install.clone());
    }
    if !cli.install_optional.is_empty() {
        config.install_optional_items.extend(cli.install_optional.clone());
    }
    if cli.verbose {
        config.verbose = true;
    }
    if cli.quiet {
        config.quiet = true;
    }
    if cli.debug {
        config.debug = true;
    }
    if cli.dry_run {
        config.dry_run = true;
    }
    if cli.no_compress {
        config.no_compress = true;
        config.compression = CompressionAlgorithm::Cat;
    }
    if cli.early_microcode {
        config.early_microcode = true;
    }
    if cli.no_early_microcode {
        config.no_early_microcode = true;
    }
    if cli.reproducible {
        config.reproducibility = true;
    }
    if cli.no_reproducible {
        config.no_reproducibility = true;
    }
    if cli.strip {
        config.strip = true;
    }
    if cli.hardlink {
        config.hardlink = true;
    }
    if cli.no_hardlink {
        config.no_hardlink = true;
    }
    if let Some(k) = &cli.kernel_cmdline {
        config.kernel_cmdline = Some(k.clone());
    }
    if let Some(k) = &cli.kernel_cmdline_file {
        config.kernel_cmdline_file = Some(k.clone());
    }
    if let Some(o) = &cli.output {
        config.output_dir = Some(o.parent().unwrap_or(Path::new(".")).to_path_buf());
    }
    if let Some(kd) = &cli.kernel_dir {
        config.kernel_dir = Some(kd.clone());
    }

    Ok(())
}

fn generate_initramfs(
    config: Config,
    module_db: ModuleDatabase,
    kernel_version: KernelVersion,
    output: Option<PathBuf>,
    dry_run: bool,
) -> Result<()> {
    info!("Generating initramfs for kernel {}", kernel_version);

    // Create install plan
    let mut plan = InstallPlan::new();
    let mut installer = Installer::new(config.clone()).with_module_db(module_db);
    let db = installer.plan().db.as_ref().unwrap().clone();

    // Determine which modules to include
    let modules = determine_modules(&config, &db)?;
    info!("Including {} modules", modules.len());

    // Install kernel modules
    for module in &modules {
        installer.plan_mut().add_module(module, &db, Path::new(""))?;
    }

    // Install firmware
    for module_name in &modules {
        if let Some(module) = db.get_module(module_name) {
            for fw in &module.firmware {
                installer.plan_mut().add_firmware(fw, &config.firmware_dirs, Path::new(""))?;
            }
        }
    }

    // Install binaries
    let binaries = default_binaries();
    for bin in &binaries {
        if command_exists(bin) {
            installer.plan_mut().add_binary(bin, Path::new("").join("bin").join(bin), &config.binary_dirs, true)?;
        }
    }

    // Generate init script
    let kernel_cmdline = config.kernel_cmdline.as_deref();
    let init_script = generate_init(&config, kernel_cmdline)?;
    installer.plan_mut().add_generated("init", init_script.into_bytes(), Path::new(""));

    // Add microcode if enabled
    if config.early_microcode && !config.no_early_microcode {
        add_microcode(&mut installer.plan_mut(), &config)?;
    }

    // Finalize plan
    installer.plan_mut().finalize();

    // Dry run: just show what would be installed
    if dry_run {
        println!("Dry run - would install {} items:", installer.plan().items.len());
        for item in &installer.plan().items {
            println!("  {} -> {}", item.source_description(), item.destination.display());
        }
        return Ok(());
    }

    // Determine output path
    let output = output.or_else(|| config.output_dir.clone().map(|d| d.join(format!(
        "initramfs-{}.cpio.{}",
        kernel_version,
        config.compression.extension()
    ))))
    .unwrap_or_else(|| PathBuf::from(format!(
        "initramfs-{}.cpio.{}",
        kernel_version,
        config.compression.extension()
    )));

    info!("Writing initramfs to {}", output.display());

    // Create initramfs
    let compression = if config.no_compress {
        CompressionAlgorithm::Cat
    } else {
        config.compression
    };

    create_initramfs_compressed(
        installer.plan(),
        &config,
        &output,
        compression,
        config.compress_level,
    )?;

    info!("Initramfs created successfully: {}", output.display());
    Ok(())
}

fn determine_modules(config: &Config, db: &ModuleDatabase) -> Result<Vec<String>> {
    let mut modules = HashSet::new();

    // Add forced modules
    for m in &config.force_modules {
        modules.insert(m.clone());
    }
    for m in &config.force_drivers {
        modules.insert(m.clone());
    }

    // Add requested modules
    for m in &config.add_modules {
        modules.insert(m.clone());
    }
    for m in &config.add_drivers {
        modules.insert(m.clone());
    }

    // Host-only: detect hardware modules
    if matches!(config.host_only, HostOnlyMode::HostOnly | HostOnlyMode::Auto) {
        let detected = detect_hardware_modules(db)?;
        modules.extend(detected);
    }

    // Remove omitted modules
    for m in &config.omit_modules {
        modules.remove(m);
    }
    for m in &config.omit_drivers {
        modules.remove(m);
    }

    // Resolve dependencies
    let resolved = db.resolve_dependencies(&modules.into_iter().collect::<Vec<_>>())?;

    Ok(resolved)
}

fn detect_hardware_modules(db: &ModuleDatabase) -> Result<Vec<String>> {
    let mut modules = Vec::new();

    // Check loaded modules
    if let Ok(content) = std::fs::read_to_string("/proc/modules") {
        for line in content.lines() {
            if let Some(name) = line.split_whitespace().next() {
                modules.push(name.replace('-', "_"));
            }
        }
    }

    // Check PCI devices
    if let Ok(output) = std::process::Command::new("lspci").args(["-n"]).output() {
        let content = String::from_utf8_lossy(&output.stdout);
        for line in content.lines() {
            if let Some(alias) = line.split_whitespace().nth(2) {
                // alias is like "0200" (class code), use it directly
                if let Ok(resolved) = db.resolve_aliases(&[format!("pci:v*d*sv*sd*bc*{}sc*i*", alias)]) {
                    modules.extend(resolved);
                }
            }
        }
    }

    // Check USB devices
    if let Ok(output) = std::process::Command::new("lsusb").args(["-t"]).output() {
        let content = String::from_utf8_lossy(&output.stdout);
        for line in content.lines() {
            if line.contains("Class=") {
                // Could parse USB class and find matching modules
            }
        }
    }

    Ok(modules)
}

fn default_binaries() -> Vec<&'static str> {
    vec![
        "busybox",
        "sh",
        "mount",
        "umount",
        "switch_root",
        "cryptsetup",
        "dmsetup",
        "mdadm",
        "iscsistart",
        "udevd",
        "udevadm",
        "modprobe",
        "lsmod",
        "insmod",
        "rmmod",
        "blkid",
        "findfs",
        "fsck",
        "fsck.ext4",
        "fsck.xfs",
        "fsck.btrfs",
        "kexec",
        "reboot",
        "poweroff",
    ]
}

fn add_microcode(plan: &mut InstallPlan, config: &Config) -> Result<()> {
    let arch = initramfs_core::arch::Architecture::current();
    let microcode = initramfs_core::arch::Microcode::detect();

    if microcode.has_microcode() {
        info!("Adding early microcode");
        // Add microcode files to initramfs
        if let Some(intel) = microcode.intel_path {
            plan.add_file(intel, PathBuf::from("intel-ucode.img"), false)?;
        }
        if let Some(amd) = microcode.amd_path {
            plan.add_file(amd, PathBuf::from("amd-ucode.img"), false)?;
        }
    }
    Ok(())
}

fn list_modules(db: &ModuleDatabase, verbose: bool) {
    let mut modules: Vec<_> = db.modules.values().collect();
    modules.sort_by(|a, b| a.name.cmp(&b.name));

    for module in modules {
        if verbose {
            println!("{} ({})", module.name, module.path.display());
            if !module.dependencies.is_empty() {
                println!("  depends: {}", module.dependencies.join(", "));
            }
            if !module.firmware.is_empty() {
                println!("  firmware: {}", module.firmware.join(", "));
            }
        } else {
            println!("{}", module.name);
        }
    }
}

fn list_all_modules(db: &ModuleDatabase) {
    list_modules(db, false);
}

fn show_module_deps(db: &ModuleDatabase, module: &str) -> Result<()> {
    let deps = db.resolve_dependencies(&[module.to_string()])?;
    println!("Dependencies for {}:", module);
    for dep in deps {
        println!("  {}", dep);
    }
    Ok(())
}

fn list_initramfs(path: &Path) -> Result<()> {
    use initramfs_core::cpio::CpioArchive;
    use std::fs::File;
    use std::io::BufReader;

    let file = File::open(path)?;
    let compression = initramfs_core::compress::detect_compression(path);
    let decompressor = initramfs_core::compress::Decompressor::new(compression, file)?;
    let mut reader = BufReader::new(decompressor);

    // Read CPIO entries
    println!("Listing initramfs: {}", path.display());
    // Implementation would parse CPIO entries here
    println!("(CPIO listing not fully implemented)");
    Ok(())
}

fn verify_initramfs(path: &Path) -> Result<()> {
    println!("Verifying initramfs: {}", path.display());
    // Implementation would verify CPIO integrity
    println!("(Verification not fully implemented)");
    Ok(())
}

fn extract_initramfs(path: &Path, output: Option<&Path>) -> Result<()> {
    let output = output.unwrap_or(Path::new("."));
    println!("Extracting initramfs: {} -> {}", path.display(), output.display());
    // Implementation would extract CPIO entries
    println!("(Extraction not fully implemented)");
    Ok(())
}

use std::collections::HashSet;