use anyhow::{Context, Result};
use clap::{Parser, Subcommand, Args};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tracing::{info, warn, error};

#[derive(Parser)]
#[command(name = "system-installer")]
#[command(about = "System installer (disk partition, bootloader, user setup)")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[arg(short, long)]
    config_dir: Option<PathBuf>,

    #[arg(short, long)]
    target: Option<PathBuf>,

    #[arg(short, long)]
    tui: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Interactive installation
    Install,
    /// Partition disk
    Partition(PartitionArgs),
    /// Format partitions
    Format(FormatArgs),
    /// Mount filesystems
    Mount(MountArgs),
    /// Install base system
    Base(BaseArgs),
    /// Configure bootloader
    Bootloader(BootloaderArgs),
    /// Configure users
    Users(UsersArgs),
    /// Configure network
    Network(NetworkArgs),
    /// Generate fstab
    Fstab,
    /// Generate initramfs
    Initramfs,
    /// Chroot into target
    Chroot { command: Vec<String> },
    /// Show installation status
    Status,
}

#[derive(Args)]
struct PartitionArgs {
    #[arg(short, long)]
    device: String,
    #[arg(short, long)]
    scheme: PartitionScheme,
    #[arg(short, long)]
    efi_size: Option<String>,
    #[arg(short, long)]
    swap_size: Option<String>,
    #[arg(short, long)]
    root_size: Option<String>,
    #[arg(short, long)]
    home_size: Option<String>,
}

#[derive(Args)]
struct FormatArgs {
    #[arg(short, long)]
    root_fs: FsType,
    #[arg(short, long)]
    home_fs: Option<FsType>,
    #[arg(short, long)]
    efi_partition: String,
    #[arg(short, long)]
    root_partition: String,
    #[arg(short, long)]
    swap_partition: Option<String>,
    #[arg(short, long)]
    home_partition: Option<String>,
}

#[derive(Args)]
struct MountArgs {
    #[arg(short, long)]
    root_partition: String,
    #[arg(short, long)]
    efi_partition: Option<String>,
    #[arg(short, long)]
    home_partition: Option<String>,
    #[arg(short, long)]
    target: PathBuf,
}

#[derive(Args)]
struct BaseArgs {
    #[arg(short, long)]
    target: PathBuf,
    #[arg(short, long)]
    packages: Vec<String>,
    #[arg(short, long)]
    repository: Option<String>,
}

#[derive(Args)]
struct BootloaderArgs {
    #[arg(short, long)]
    target: PathBuf,
    #[arg(short, long)]
    efi_partition: String,
    #[arg(short, long)]
    bootloader: BootloaderType,
    #[arg(short, long)]
    kernel_params: String,
}

#[derive(Args)]
struct UsersArgs {
    #[arg(short, long)]
    target: PathBuf,
    #[arg(short, long)]
    root_password: Option<String>,
    #[arg(short, long)]
    username: Option<String>,
    #[arg(short, long)]
    user_password: Option<String>,
    #[arg(short, long)]
    user_groups: Vec<String>,
    #[arg(short, long)]
    shell: String,
}

#[derive(Args)]
struct NetworkArgs {
    #[arg(short, long)]
    target: PathBuf,
    #[arg(short, long)]
    hostname: String,
    #[arg(short, long)]
    timezone: String,
    #[arg(short, long)]
    locale: String,
    #[arg(short, long)]
    keymap: String,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum PartitionScheme {
    Auto,
    Uefi,
    Bios,
    Lvm,
    Btrfs,
    Zfs,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum FsType {
    Ext4,
    Ext3,
    Xfs,
    Btrfs,
    F2fs,
    Fat32,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum BootloaderType {
    Grub,
    SystemdBoot,
    Limine,
    RefInd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstallConfig {
    device: String,
    scheme: PartitionScheme,
    partitions: PartitionLayout,
    filesystems: FilesystemConfig,
    bootloader: BootloaderConfig,
    users: UserConfig,
    network: NetworkConfig,
    packages: Vec<String>,
    target: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PartitionLayout {
    efi: Option<PartitionInfo>,
    swap: Option<PartitionInfo>,
    root: PartitionInfo,
    home: Option<PartitionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PartitionInfo {
    device: String,
    size: String,
    fstype: FsType,
    label: Option<String>,
    mountpoint: String,
    number: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FilesystemConfig {
    root: FsType,
    home: Option<FsType>,
    efi: FsType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BootloaderConfig {
    bootloader: BootloaderType,
    efi_partition: String,
    kernel_params: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UserConfig {
    root_password: Option<String>,
    username: Option<String>,
    user_password: Option<String>,
    user_groups: Vec<String>,
    shell: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NetworkConfig {
    hostname: String,
    timezone: String,
    locale: String,
    keymap: String,
}

struct SystemInstaller {
    config_dir: PathBuf,
    config: Option<InstallConfig>,
    step: InstallStep,
    steps: Vec<InstallStep>,
    current_step: usize,
    list_state: ListState,
    show_help: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum InstallStep {
    Welcome,
    DiskSelection,
    Partitioning,
    Formatting,
    Mounting,
    BaseInstall,
    Bootloader,
    UserSetup,
    NetworkConfig,
    Finalize,
    Complete,
}

impl SystemInstaller {
    fn new(config_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&config_dir)?;
        
        let steps = vec![
            InstallStep::Welcome,
            InstallStep::DiskSelection,
            InstallStep::Partitioning,
            InstallStep::Formatting,
            InstallStep::Mounting,
            InstallStep::BaseInstall,
            InstallStep::Bootloader,
            InstallStep::UserSetup,
            InstallStep::NetworkConfig,
            InstallStep::Finalize,
            InstallStep::Complete,
        ];
        
        Ok(Self {
            config_dir,
            config: None,
            step: InstallStep::Welcome,
            steps,
            current_step: 0,
            list_state: ListState::default(),
            show_help: false,
        })
    }

    fn load_config(&mut self) -> Result<()> {
        let config_path = self.config_dir.join("installer.toml");
        if config_path.exists() {
            let content = fs::read_to_string(&config_path)?;
            self.config = Some(toml::from_str(&content)?);
        }
        Ok(())
    }

    fn save_config(&self) -> Result<()> {
        if let Some(config) = &self.config {
            let config_path = self.config_dir.join("installer.toml");
            let content = toml::to_string_pretty(config)?;
            fs::write(&config_path, content)?;
        }
        Ok(())
    }

    fn run_cmd(&self, cmd: &str, args: &[&str]) -> Result<String> {
        let output = Command::new(cmd)
            .args(args)
            .output()?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Command failed: {} {}", cmd, stderr);
        }
        
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    fn run_cmd_chroot(&self, target: &Path, cmd: &str, args: &[&str]) -> Result<String> {
        let mut full_args = vec!["chroot", target.to_str().unwrap(), cmd];
        full_args.extend(args.iter().map(|s| *s));
        
        let output = Command::new("chroot")
            .args(&full_args[1..])
            .output()?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Chroot command failed: {} {}", cmd, stderr);
        }
        
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    fn get_disks(&self) -> Result<Vec<DiskInfo>> {
        let output = Command::new("lsblk")
            .args(["-J", "-o", "NAME,SIZE,TYPE,MODEL,TRAN"])
            .output()?;
        
        let json: serde_json::Value = serde_json::from_slice(&output.stdout)?;
        let mut disks = Vec::new();
        
        if let Some(blockdevices) = json["blockdevices"].as_array() {
            for dev in blockdevices {
                if dev["type"].as_str() == Some("disk") {
                    disks.push(DiskInfo {
                        name: dev["name"].as_str().unwrap_or("").to_string(),
                        size: dev["size"].as_str().unwrap_or("").to_string(),
                        model: dev["model"].as_str().unwrap_or("").to_string(),
                        transport: dev["tran"].as_str().unwrap_or("").to_string(),
                    });
                }
            }
        }
        
        Ok(disks)
    }

    fn partition_disk(&self, config: &InstallConfig) -> Result<()> {
        let device = format!("/dev/{}", config.device);
        
        // Wipe partition table
        self.run_cmd("wipefs", &["-a", &device])?;
        
        // Create partition table
        match config.scheme {
            PartitionScheme::Uefi | PartitionScheme::Auto => {
                self.run_cmd("parted", &["-s", &device, "mklabel", "gpt"])?;
            }
            PartitionScheme::Bios => {
                self.run_cmd("parted", &["-s", &device, "mklabel", "msdos"])?;
            }
            _ => {
                self.run_cmd("parted", &["-s", &device, "mklabel", "gpt"])?;
            }
        }
        
        let mut start = "1MiB".to_string();
        let mut part_num = 1;
        
        // EFI partition
        if let Some(efi) = &config.partitions.efi {
            let end = format!("{}", efi.size);
            self.run_cmd("parted", &["-s", &device, "mkpart", "ESP", "fat32", &start, &end])?;
            self.run_cmd("parted", &["-s", &device, "set", &part_num.to_string(), "esp", "on"])?;
            start = end;
            part_num += 1;
        }
        
        // Swap partition
        if let Some(swap) = &config.partitions.swap {
            let end = format!("{}", swap.size);
            self.run_cmd("parted", &["-s", &device, "mkpart", "primary", "linux-swap", &start, &end])?;
            start = end;
            part_num += 1;
        }
        
        // Root partition
        let root = &config.partitions.root;
        let end = root.size.parse::<u64>().map_or("100%".to_string(), |_| "100%".to_string());
        self.run_cmd("parted", &["-s", &device, "mkpart", "primary", root.fstype.as_str().to_lowercase(), &start, &end])?;
        
        if matches!(config.scheme, PartitionScheme::Bios) {
            self.run_cmd("parted", &["-s", &device, "set", &part_num.to_string(), "boot", "on"])?;
        }
        part_num += 1;
        start = end;
        
        // Home partition
        if let Some(home) = &config.partitions.home {
            let end = format!("{}", home.size);
            self.run_cmd("parted", &["-s", &device, "mkpart", "primary", home.fstype.as_str().to_lowercase(), &start, &end])?;
        }
        
        // Reload partition table
        self.run_cmd("partprobe", &[&device])?;
        std::thread::sleep(Duration::from_secs(1));
        
        Ok(())
    }

    fn format_partitions(&self, config: &InstallConfig) -> Result<()> {
        // Format EFI
        if let Some(efi) = &config.partitions.efi {
            self.run_cmd("mkfs.fat", &["-F32", &efi.device])?;
        }
        
        // Format swap
        if let Some(swap) = &config.partitions.swap {
            self.run_cmd("mkswap", &[&swap.device])?;
        }
        
        // Format root
        let root = &config.partitions.root;
        match root.fstype {
            FsType::Ext4 => self.run_cmd("mkfs.ext4", &["-F", &root.device])?,
            FsType::Ext3 => self.run_cmd("mkfs.ext3", &["-F", &root.device])?,
            FsType::Xfs => self.run_cmd("mkfs.xfs", &["-f", &root.device])?,
            FsType::Btrfs => self.run_cmd("mkfs.btrfs", &["-f", &root.device])?,
            FsType::F2fs => self.run_cmd("mkfs.f2fs", &["-f", &root.device])?,
            FsType::Fat32 => self.run_cmd("mkfs.fat", &["-F32", &root.device])?,
        }
        
        // Format home
        if let Some(home) = &config.partitions.home {
            match home.fstype {
                FsType::Ext4 => self.run_cmd("mkfs.ext4", &["-F", &home.device])?,
                FsType::Ext3 => self.run_cmd("mkfs.ext3", &["-F", &home.device])?,
                FsType::Xfs => self.run_cmd("mkfs.xfs", &["-f", &home.device])?,
                FsType::Btrfs => self.run_cmd("mkfs.btrfs", &["-f", &home.device])?,
                FsType::F2fs => self.run_cmd("mkfs.f2fs", &["-f", &home.device])?,
                FsType::Fat32 => self.run_cmd("mkfs.fat", &["-F32", &home.device])?,
            }
        }
        
        Ok(())
    }

    fn mount_filesystems(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        fs::create_dir_all(target)?;
        
        // Mount root
        self.run_cmd("mount", &[&config.partitions.root.device, target.to_str().unwrap()])?;
        
        // Mount EFI
        if let Some(efi) = &config.partitions.efi {
            let efi_dir = target.join("boot/efi");
            fs::create_dir_all(&efi_dir)?;
            self.run_cmd("mount", &[&efi.device, efi_dir.to_str().unwrap()])?;
        }
        
        // Mount home
        if let Some(home) = &config.partitions.home {
            let home_dir = target.join("home");
            fs::create_dir_all(&home_dir)?;
            self.run_cmd("mount", &[&home.device, home_dir.to_str().unwrap()])?;
        }
        
        // Enable swap
        if let Some(swap) = &config.partitions.swap {
            self.run_cmd("swapon", &[&swap.device])?;
        }
        
        Ok(())
    }

    fn install_base(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        
        // Use xbps-install or similar
        let mut packages = vec!["base-system", "linux", "linux-headers"];
        packages.extend(config.packages.iter().map(|s| s.as_str()));
        
        let mut args = vec!["-S", "-r", target.to_str().unwrap()];
        args.extend(packages);
        
        self.run_cmd("xbps-install", &args)?;
        
        Ok(())
    }

    fn install_bootloader(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        let bootloader = &config.bootloader;
        
        match bootloader.bootloader {
            BootloaderType::Grub => {
                // Install GRUB
                let args = vec![
                    "chroot", target.to_str().unwrap(),
                    "grub-install",
                    "--target=x86_64-efi",
                    "--efi-directory=/boot/efi",
                    "--bootloader-id=RustOS",
                    "--recheck",
                    "/dev/sda" // Would need to determine actual device
                ];
                Command::new("chroot")
                    .args(&args[1..])
                    .status()?;
                
                // Generate config
                self.run_cmd_chroot(target, "grub-mkconfig", &["-o", "/boot/grub/grub.cfg"])?;
            }
            BootloaderType::SystemdBoot => {
                // Install systemd-boot
                self.run_cmd_chroot(target, "bootctl", &["install", "--path=/boot/efi"])?;
                
                // Create loader entry
                let entry = format!(
                    "title RustOS\nlinux /vmlinuz-linux\ninitrd /initramfs-linux.img\noptions {}",
                    bootloader.kernel_params
                );
                let loader_dir = target.join("boot/efi/loader/entries");
                fs::create_dir_all(&loader_dir)?;
                fs::write(loader_dir.join("rustos.conf"), entry)?;
                
                // Update loader.conf
                let loader_conf = "default rustos\ntimeout 3\nconsole-mode keep";
                fs::write(target.join("boot/efi/loader/loader.conf"), loader_conf)?;
            }
            BootloaderType::Limine => {
                // Install Limine
                self.run_cmd_chroot(target, "limine-install", &[&bootloader.efi_partition])?;
            }
            BootloaderType::RefInd => {
                // Install rEFInd
                self.run_cmd_chroot(target, "refind-install", &["--usedefault", "/dev/sda"])?;
            }
        }
        
        Ok(())
    }

    fn configure_users(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        let users = &config.users;
        
        // Set root password
        if let Some(pass) = &users.root_password {
            self.run_cmd_chroot(target, "chpasswd", &[])?;
            // Would need to pipe password
        }
        
        // Create user
        if let Some(username) = &users.username {
            let mut args = vec!["useradd", "-m", "-s", &users.shell];
            if !users.user_groups.is_empty() {
                args.extend(["-G", &users.user_groups.join(",")]);
            }
            args.push(username);
            
            self.run_cmd_chroot(target, "useradd", &args[1..])?;
            
            if let Some(pass) = &users.user_password {
                // Set user password
            }
        }
        
        Ok(())
    }

    fn configure_network(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        let network = &config.network;
        
        // Set hostname
        fs::write(target.join("etc/hostname"), &network.hostname)?;
        
        // Set timezone
        let tz_path = format!("/usr/share/zoneinfo/{}", network.timezone);
        if Path::new(&tz_path).exists() {
            let _ = fs::remove_file(target.join("etc/localtime"));
            std::os::unix::fs::symlink(&tz_path, target.join("etc/localtime"))?;
        }
        
        // Set locale
        let locale_conf = format!("LANG={}\n", network.locale);
        fs::write(target.join("etc/locale.conf"), locale_conf)?;
        
        // Set keymap
        let vconsole_conf = format!("KEYMAP={}\n", network.keymap);
        fs::write(target.join("etc/vconsole.conf"), vconsole_conf)?;
        
        // Generate locale
        self.run_cmd_chroot(target, "locale-gen", &[])?;
        
        Ok(())
    }

    fn generate_fstab(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        let mut fstab = String::new();
        
        fstab.push_str("# <file system> <dir> <type> <options> <dump> <pass>\n");
        
        // Root
        let root_uuid = self.get_uuid(&config.partitions.root.device)?;
        fstab.push_str(&format!("UUID={}  /  {}  defaults  0  1\n", root_uuid, config.partitions.root.fstype.as_str().to_lowercase()));
        
        // EFI
        if let Some(efi) = &config.partitions.efi {
            let efi_uuid = self.get_uuid(&efi.device)?;
            fstab.push_str(&format!("UUID={}  /boot/efi  vfat  defaults,noatime  0  2\n", efi_uuid));
        }
        
        // Home
        if let Some(home) = &config.partitions.home {
            let home_uuid = self.get_uuid(&home.device)?;
            fstab.push_str(&format!("UUID={}  /home  {}  defaults  0  2\n", home_uuid, home.fstype.as_str().to_lowercase()));
        }
        
        // Swap
        if let Some(swap) = &config.partitions.swap {
            let swap_uuid = self.get_uuid(&swap.device)?;
            fstab.push_str(&format!("UUID={}  none  swap  defaults  0  0\n", swap_uuid));
        }
        
        fs::write(target.join("etc/fstab"), fstab)?;
        Ok(())
    }

    fn get_uuid(&self, device: &str) -> Result<String> {
        let output = Command::new("blkid")
            .args(["-s", "UUID", "-o", "value", device])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn generate_initramfs(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        self.run_cmd_chroot(target, "mkinitcpio", &["-P"])?;
        Ok(())
    }

    fn finalize(&self, config: &InstallConfig) -> Result<()> {
        let target = &config.target;
        
        // Enable services
        let services = ["dhcpcd", "sshd", "ntpd"];
        for svc in services {
            let _ = self.run_cmd_chroot(target, "ln", &["-sf", &format!("/etc/sv/{}", svc), "/etc/runit/runsvdir/default/"]);
        }
        
        // Set permissions
        self.run_cmd_chroot(target, "chmod", &["755", "/"])?;
        
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DiskInfo {
    name: String,
    size: String,
    model: String,
    transport: String,
}

impl FsType {
    fn as_str(&self) -> &'static str {
        match self {
            FsType::Ext4 => "ext4",
            FsType::Ext3 => "ext3",
            FsType::Xfs => "xfs",
            FsType::Btrfs => "btrfs",
            FsType::F2fs => "f2fs",
            FsType::Fat32 => "vfat",
        }
    }
}

fn run_tui(mut installer: SystemInstaller) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut last_tick = std::time::Instant::now();
    let tick_rate = Duration::from_millis(250);

    loop {
        terminal.draw(|f| ui(f, &mut installer))?;

        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(tick_rate);
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            if installer.show_help {
                                installer.show_help = false;
                            } else if installer.step == InstallStep::Welcome {
                                break;
                            } else if installer.current_step > 0 {
                                installer.current_step -= 1;
                                installer.step = installer.steps[installer.current_step];
                            }
                        }
                        KeyCode::Enter | KeyCode::Char(' ') => {
                            if installer.current_step + 1 < installer.steps.len() {
                                installer.current_step += 1;
                                installer.step = installer.steps[installer.current_step];
                            }
                        }
                        KeyCode::Char('h') => {
                            installer.show_help = !installer.show_help;
                        }
                        KeyCode::Char('r') => {
                            // Run current step
                        }
                        _ => {}
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            last_tick = std::time::Instant::now();
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

fn ui(f: &mut Frame, installer: &mut SystemInstaller) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    let header = Paragraph::new("RustOS System Installer")
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, chunks[0]);

    if installer.show_help {
        let help_text = vec![
            Line::from(vec![Span::styled("System Installer Help", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))]),
            Line::from(""),
            Line::from("Navigation:"),
            Line::from("  Enter/Space  - Next step"),
            Line::from("  q/Esc        - Previous step / Quit"),
            Line::from("  r            - Run current step"),
            Line::from("  h            - Toggle help"),
            Line::from(""),
            Line::from("Installation Steps:"),
            Line::from("  1. Welcome"),
            Line::from("  2. Disk Selection"),
            Line::from("  3. Partitioning"),
            Line::from("  4. Formatting"),
            Line::from("  5. Mounting"),
            Line::from("  6. Base System Install"),
            Line::from("  7. Bootloader"),
            Line::from("  8. User Setup"),
            Line::from("  9. Network Config"),
            Line::from("  10. Finalize"),
            Line::from("  11. Complete"),
        ];
        
        let help_widget = Paragraph::new(help_text)
            .block(Block::default().borders(Borders::ALL).title("Help"))
            .wrap(Wrap { trim: true });
        
        let area = centered_rect(60, 70, f.area());
        f.render_widget(Clear, area);
        f.render_widget(help_widget, area);
    } else {
        // Show steps
        let items: Vec<ListItem> = installer.steps.iter().enumerate().map(|(i, step)| {
            let style = if i == installer.current_step {
                Style::default().bg(Color::Blue).fg(Color::White).add_modifier(Modifier::BOLD)
            } else if i < installer.current_step {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Gray)
            };
            
            let status = if i < installer.current_step { "✓ " } else if i == installer.current_step { "► " } else { "  " };
            
            ListItem::new(Line::from(vec![
                Span::styled(status, Style::default().fg(Color::Yellow)),
                Span::styled(format!("{:?}", step), style),
            ])).style(style)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title("Installation Steps"))
            .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
        
        f.render_stateful_widget(list, chunks[1], &mut installer.list_state);

        // Show current step details
        let detail = match installer.step {
            InstallStep::Welcome => "Welcome to RustOS Installer. This will guide you through installing RustOS on your system.",
            InstallStep::DiskSelection => "Select the target disk for installation. All data on the selected disk will be erased.",
            InstallStep::Partitioning => "Configure partition layout (EFI, swap, root, home). Choose partition scheme (UEFI/BIOS).",
            InstallStep::Formatting => "Format partitions with selected filesystems (ext4, xfs, btrfs, etc.).",
            InstallStep::Mounting => "Mount filesystems to target directory (/mnt).",
            InstallStep::BaseInstall => "Install base system packages using xbps.",
            InstallStep::Bootloader => "Install and configure bootloader (GRUB, systemd-boot, limine, rEFInd).",
            InstallStep::UserSetup => "Configure root password and create user account.",
            InstallStep::NetworkConfig => "Set hostname, timezone, locale, and keymap.",
            InstallStep::Finalize => "Generate fstab, initramfs, enable services, finalize installation.",
            InstallStep::Complete => "Installation complete! You can now reboot into your new system.",
        };

        let detail_widget = Paragraph::new(detail)
            .block(Block::default().borders(Borders::ALL).title("Current Step"))
            .wrap(Wrap { trim: true });
        
        // We'll just show it in the main area for now
    }

    let help = "Enter/Space Next | q/Esc Prev/Quit | r Run Step | h Help";
    let footer = Paragraph::new(help)
        .style(Style::default().fg(Color::Gray))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(footer, chunks[2]);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn run_cli(cli: Cli, installer: &mut SystemInstaller) -> Result<()> {
    if let Some(cmd) = cli.command {
        match cmd {
            Commands::Install => {
                // Interactive installation would run TUI
                println!("Run with --tui for interactive installation");
            }
            Commands::Partition(args) => {
                println!("Partitioning {} with scheme {:?}", args.device, args.scheme);
            }
            Commands::Format(args) => {
                println!("Formatting partitions");
            }
            Commands::Mount(args) => {
                println!("Mounting filesystems");
            }
            Commands::Base(args) => {
                println!("Installing base system to {}", args.target.display());
            }
            Commands::Bootloader(args) => {
                println!("Installing {:?} bootloader", args.bootloader);
            }
            Commands::Users(args) => {
                println!("Configuring users");
            }
            Commands::Network(args) => {
                println!("Configuring network");
            }
            Commands::Fstab => {
                println!("Generating fstab");
            }
            Commands::Initramfs => {
                println!("Generating initramfs");
            }
            Commands::Chroot { command } => {
                println!("Running chroot command: {:?}", command);
            }
            Commands::Status => {
                println!("Installation status");
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let config_dir = cli.config_dir.unwrap_or_else(|| PathBuf::from("/etc/rustos/installer"));
    let mut installer = SystemInstaller::new(config_dir)?;

    if cli.tui || cli.command.is_none() {
        run_tui(installer)?;
    } else {
        run_cli(cli, &mut installer)?;
    }

    Ok(())
}