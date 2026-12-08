use anyhow::{Context, Result};
use clap::{Parser, Subcommand, Args};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table, TableState, Wrap},
    Frame, Terminal,
};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{info, warn, error};

#[derive(Parser)]
#[command(name = "snapshot-manager")]
#[command(about = "System snapshot/rollback (btrfs/zfs/btrbk)")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[arg(short, long)]
    config_dir: Option<PathBuf>,

    #[arg(short, long)]
    tui: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a snapshot
    Create(CreateArgs),
    /// List snapshots
    List(ListArgs),
    /// Show snapshot info
    Info { snapshot: String },
    /// Rollback to snapshot
    Rollback { snapshot: String, #[arg(short, long)] force: bool },
    /// Delete snapshot
    Delete { snapshot: String, #[arg(short, long)] force: bool },
    /// Compare snapshots
    Diff { snapshot1: String, snapshot2: String },
    /// Configure backup policy
    Config(ConfigArgs),
    /// Run scheduled backups
    Run,
    /// Show backup status
    Status,
    /// Mount snapshot
    Mount { snapshot: String, mountpoint: PathBuf },
    /// Unmount snapshot
    Unmount { mountpoint: PathBuf },
}

#[derive(Args)]
struct CreateArgs {
    #[arg(short, long)]
    name: Option<String>,
    #[arg(short, long)]
    path: PathBuf,
    #[arg(short, long)]
    readonly: bool,
    #[arg(short, long)]
    description: Option<String>,
    #[arg(short, long)]
    tags: Vec<String>,
}

#[derive(Args)]
struct ListArgs {
    #[arg(short, long)]
    path: Option<PathBuf>,
    #[arg(short, long)]
    all: bool,
    #[arg(short, long)]
    limit: Option<usize>,
}

#[derive(Args)]
struct ConfigArgs {
    #[command(subcommand)]
    action: ConfigAction,
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Add backup policy
    AddPolicy { 
        name: String,
        path: PathBuf,
        #[arg(short, long)]
        schedule: String,
        #[arg(short, long)]
        keep_hourly: usize,
        #[arg(short, long)]
        keep_daily: usize,
        #[arg(short, long)]
        keep_weekly: usize,
        #[arg(short, long)]
        keep_monthly: usize,
        #[arg(short, long)]
        keep_yearly: usize,
    },
    /// Remove backup policy
    RemovePolicy { name: String },
    /// List policies
    ListPolicies,
    /// Set default backend
    SetBackend { backend: BackendType },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum BackendType {
    Btrfs,
    Zfs,
    Btrbk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Snapshot {
    id: String,
    name: String,
    path: PathBuf,
    backend: BackendType,
    timestamp: u64,
    readonly: bool,
    size: u64,
    parent: Option<String>,
    description: Option<String>,
    tags: Vec<String>,
    mounted: bool,
    mountpoint: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupPolicy {
    name: String,
    path: PathBuf,
    schedule: String,
    keep_hourly: usize,
    keep_daily: usize,
    keep_weekly: usize,
    keep_monthly: usize,
    keep_yearly: usize,
    enabled: bool,
    last_run: Option<u64>,
}

struct SnapshotManager {
    config_dir: PathBuf,
    snapshots: Vec<Snapshot>,
    policies: Vec<BackupPolicy>,
    selected: usize,
    list_state: ListState,
    show_details: bool,
    current_backend: BackendType,
}

impl SnapshotManager {
    fn new(config_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&config_dir)?;
        
        let mut manager = Self {
            config_dir,
            snapshots: Vec::new(),
            policies: Vec::new(),
            selected: 0,
            list_state: ListState::default(),
            show_details: false,
            current_backend: BackendType::Btrfs,
        };
        manager.load_config()?;
        manager.refresh()?;
        manager.list_state.select(Some(0));
        Ok(manager)
    }

    fn load_config(&mut self) -> Result<()> {
        let config_path = self.config_dir.join("snapshot.toml");
        if config_path.exists() {
            let content = fs::read_to_string(&config_path)?;
            let config: SnapshotConfig = toml::from_str(&content)?;
            self.policies = config.policies;
            self.current_backend = config.backend;
        }
        Ok(())
    }

    fn save_config(&self) -> Result<()> {
        let config = SnapshotConfig {
            backend: self.current_backend,
            policies: self.policies.clone(),
        };
        let config_path = self.config_dir.join("snapshot.toml");
        let content = toml::to_string_pretty(&config)?;
        fs::write(&config_path, content)?;
        Ok(())
    }

    fn refresh(&mut self) -> Result<()> {
        self.snapshots = self.list_snapshots(None)?;
        Ok(())
    }

    fn list_snapshots(&self, path: Option<PathBuf>) -> Result<Vec<Snapshot>> {
        let mut snapshots = Vec::new();
        
        match self.current_backend {
            BackendType::Btrfs => {
                snapshots.extend(self.list_btrfs_snapshots(path)?);
            }
            BackendType::Zfs => {
                snapshots.extend(self.list_zfs_snapshots(path)?);
            }
            BackendType::Btrbk => {
                snapshots.extend(self.list_btrbk_snapshots(path)?);
            }
        }
        
        // Sort by timestamp descending
        snapshots.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(snapshots)
    }

    fn list_btrfs_snapshots(&self, path: Option<PathBuf>) -> Result<Vec<Snapshot>> {
        let mut snapshots = Vec::new();
        
        let target = path.unwrap_or_else(|| PathBuf::from("/"));
        
        // Find btrfs subvolumes
        let output = Command::new("btrfs")
            .args(["subvolume", "list", "-t", &target.to_string_lossy()])
            .output()?;
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines().skip(1) { // Skip header
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 9 {
                let id = parts[0].to_string();
                let gen = parts[1].parse().unwrap_or(0);
                let top_level = parts[2].to_string();
                let path_str = parts[8..].join(" ");
                
                let snap_path = target.join(&path_str);
                if snap_path.exists() {
                    let metadata = fs::metadata(&snap_path)?;
                    let readonly = metadata.permissions().readonly();
                    
                    snapshots.push(Snapshot {
                        id: id.clone(),
                        name: path_str.split('/').last().unwrap_or(&path_str).to_string(),
                        path: snap_path,
                        backend: BackendType::Btrfs,
                        timestamp: gen,
                        readonly,
                        size: 0, // Would need btrfs qgroup for accurate size
                        parent: if top_level != "5" { Some(top_level) } else { None },
                        description: None,
                        tags: Vec::new(),
                        mounted: false,
                        mountpoint: None,
                    });
                }
            }
        }
        
        Ok(snapshots)
    }

    fn list_zfs_snapshots(&self, _path: Option<PathBuf>) -> Result<Vec<Snapshot>> {
        let mut snapshots = Vec::new();
        
        let output = Command::new("zfs")
            .args(["list", "-t", "snapshot", "-o", "name,creation,used,refer,origin", "-H"])
            .output()?;
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 5 {
                let name = parts[0].to_string();
                let creation = parts[1].parse().unwrap_or(0);
                let used = Self::parse_size(parts[2]);
                let refer = Self::parse_size(parts[3]);
                let origin = if parts[4] != "-" { Some(parts[4].to_string()) } else { None };
                
                snapshots.push(Snapshot {
                    id: name.clone(),
                    name: name.split('@').nth(1).unwrap_or(&name).to_string(),
                    path: PathBuf::new(), // ZFS doesn't use paths the same way
                    backend: BackendType::Zfs,
                    timestamp: creation,
                    readonly: true,
                    size: used,
                    parent: origin,
                    description: None,
                    tags: Vec::new(),
                    mounted: false,
                    mountpoint: None,
                });
            }
        }
        
        Ok(snapshots)
    }

    fn list_btrbk_snapshots(&self, path: Option<PathBuf>) -> Result<Vec<Snapshot>> {
        let target = path.unwrap_or_else(|| PathBuf::from("/"));
        let mut snapshots = Vec::new();
        
        if target.join(".snapshots").exists() {
            for entry in fs::read_dir(target.join(".snapshots"))? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let metadata = fs::metadata(entry.path())?;
                    let timestamp = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_secs();
                    
                    snapshots.push(Snapshot {
                        id: name.clone(),
                        name: name.clone(),
                        path: entry.path(),
                        backend: BackendType::Btrbk,
                        timestamp,
                        readonly: true,
                        size: 0,
                        parent: None,
                        description: None,
                        tags: Vec::new(),
                        mounted: false,
                        mountpoint: None,
                    });
                }
            }
        }
        
        Ok(snapshots)
    }

    fn parse_size(s: &str) -> u64 {
        let s = s.trim();
        let (num_str, unit) = if s.ends_with('K') || s.ends_with('M') || s.ends_with('G') || s.ends_with('T') {
            (&s[..s.len()-1], s.chars().last().unwrap())
        } else {
            (s, 'B')
        };
        let num: f64 = num_str.parse().unwrap_or(0.0);
        let mult = match unit {
            'K' => 1024.0,
            'M' => 1024.0 * 1024.0,
            'G' => 1024.0 * 1024.0 * 1024.0,
            'T' => 1024.0 * 1024.0 * 1024.0 * 1024.0,
            _ => 1.0,
        };
        (num * mult) as u64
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

    fn create_snapshot(&self, args: CreateArgs) -> Result<Snapshot> {
        let name = args.name.unwrap_or_else(|| {
            chrono::DateTime::from_timestamp(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64, 0)
                .map(|d| d.format("snap-%Y%m%d-%H%M%S").to_string())
                .unwrap_or_else(|| format!("snap-{}", SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs()))
        });
        
        let snapshot = match self.current_backend {
            BackendType::Btrfs => {
                let snap_path = args.path.join(&name);
                let mut cmd_args = vec!["subvolume", "snapshot"];
                if args.readonly { cmd_args.push("-r"); }
                cmd_args.extend([args.path.to_str().unwrap(), snap_path.to_str().unwrap()]);
                self.run_cmd("btrfs", &cmd_args)?;
                
                Snapshot {
                    id: name.clone(),
                    name: name.clone(),
                    path: snap_path,
                    backend: BackendType::Btrfs,
                    timestamp: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                    readonly: args.readonly,
                    size: 0,
                    parent: None,
                    description: args.description,
                    tags: args.tags,
                    mounted: false,
                    mountpoint: None,
                }
            }
            BackendType::Zfs => {
                let fs_name = args.path.to_string_lossy(); // Should be dataset name
                let snap_name = format!("{}@{}", fs_name, name);
                self.run_cmd("zfs", &["snapshot", &snap_name])?;
                
                Snapshot {
                    id: snap_name.clone(),
                    name: name.clone(),
                    path: PathBuf::new(),
                    backend: BackendType::Zfs,
                    timestamp: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                    readonly: true,
                    size: 0,
                    parent: Some(fs_name.to_string()),
                    description: args.description,
                    tags: args.tags,
                    mounted: false,
                    mountpoint: None,
                }
            }
            BackendType::Btrbk => {
                let snap_dir = args.path.join(".snapshots").join(&name);
                fs::create_dir_all(&snap_dir)?;
                // btrbk would typically use rsync or btrfs send/receive
                // For now just create the directory structure
                
                Snapshot {
                    id: name.clone(),
                    name: name.clone(),
                    path: snap_dir,
                    backend: BackendType::Btrbk,
                    timestamp: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                    readonly: true,
                    size: 0,
                    parent: None,
                    description: args.description,
                    tags: args.tags,
                    mounted: false,
                    mountpoint: None,
                }
            }
        };
        
        info!("Created snapshot: {}", name);
        Ok(snapshot)
    }

    fn delete_snapshot(&self, snapshot: &Snapshot, force: bool) -> Result<()> {
        match snapshot.backend {
            BackendType::Btrfs => {
                let mut args = vec!["subvolume", "delete"];
                if force { args.push("-c"); }
                args.push(snapshot.path.to_str().unwrap());
                self.run_cmd("btrfs", &args)?;
            }
            BackendType::Zfs => {
                let mut args = vec!["destroy"];
                if force { args.push("-r"); }
                args.push(&snapshot.id);
                self.run_cmd("zfs", &args)?;
            }
            BackendType::Btrbk => {
                fs::remove_dir_all(&snapshot.path)?;
            }
        }
        info!("Deleted snapshot: {}", snapshot.name);
        Ok(())
    }

    fn rollback_snapshot(&self, snapshot: &Snapshot, force: bool) -> Result<()> {
        match snapshot.backend {
            BackendType::Btrfs => {
                // For btrfs, we typically set the default subvolume
                let parent = snapshot.path.parent().unwrap();
                self.run_cmd("btrfs", &["subvolume", "set-default", snapshot.path.to_str().unwrap(), parent.to_str().unwrap()])?;
            }
            BackendType::Zfs => {
                let mut args = vec!["rollback"];
                if force { args.push("-r"); }
                args.push(&snapshot.id);
                self.run_cmd("zfs", &args)?;
            }
            BackendType::Btrbk => {
                // btrbk rollback would restore from backup
                anyhow::bail!("btrbk rollback not implemented");
            }
        }
        info!("Rolled back to snapshot: {}", snapshot.name);
        Ok(())
    }

    fn mount_snapshot(&self, snapshot: &Snapshot, mountpoint: &Path) -> Result<()> {
        fs::create_dir_all(mountpoint)?;
        
        match snapshot.backend {
            BackendType::Btrfs => {
                self.run_cmd("mount", &["-o", "subvol=" + snapshot.path.to_str().unwrap(), mountpoint.to_str().unwrap()])?;
            }
            BackendType::Zfs => {
                self.run_cmd("zfs", &["mount", &snapshot.id])?;
            }
            BackendType::Btrbk => {
                self.run_cmd("mount", &["--bind", snapshot.path.to_str().unwrap(), mountpoint.to_str().unwrap()])?;
            }
        }
        info!("Mounted snapshot {} at {}", snapshot.name, mountpoint.display());
        Ok(())
    }

    fn unmount_snapshot(&self, mountpoint: &Path) -> Result<()> {
        self.run_cmd("umount", &[mountpoint.to_str().unwrap()])?;
        info!("Unmounted {}", mountpoint.display());
        Ok(())
    }

    fn diff_snapshots(&self, snap1: &Snapshot, snap2: &Snapshot) -> Result<String> {
        match snap1.backend {
            BackendType::Btrfs => {
                self.run_cmd("btrfs", &["subvolume", "find-new", snap1.path.to_str().unwrap(), snap2.path.to_str().unwrap()])
            }
            BackendType::Zfs => {
                self.run_cmd("zfs", &["diff", &snap1.id, &snap2.id])
            }
            BackendType::Btrbk => {
                anyhow::bail!("Diff not supported for btrbk")
            }
        }
    }

    fn add_policy(&mut self, policy: BackupPolicy) -> Result<()> {
        self.policies.push(policy);
        self.save_config()?;
        Ok(())
    }

    fn remove_policy(&mut self, name: &str) -> Result<()> {
        self.policies.retain(|p| p.name != name);
        self.save_config()?;
        Ok(())
    }

    fn run_backups(&mut self) -> Result<()> {
        for policy in &mut self.policies {
            if !policy.enabled { continue; }
            
            info!("Running backup policy: {}", policy.name);
            
            // Create snapshot
            let args = CreateArgs {
                name: Some(format!("{}-{}", policy.name, chrono::DateTime::from_timestamp(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64, 0).map(|d| d.format("%Y%m%d-%H%M%S").to_string()).unwrap_or_default())),
                path: policy.path.clone(),
                readonly: true,
                description: Some(format!("Automatic backup via policy {}", policy.name)),
                tags: vec!["auto".to_string(), policy.name.clone()],
            };
            
            let snapshot = self.create_snapshot(args)?;
            
            // Apply retention
            self.apply_retention(policy)?;
            
            policy.last_run = Some(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
        }
        
        self.save_config()?;
        Ok(())
    }

    fn apply_retention(&self, policy: &BackupPolicy) -> Result<()> {
        let mut snapshots: Vec<_> = self.snapshots.iter()
            .filter(|s| s.tags.contains(&policy.name) && s.tags.contains(&"auto".to_string()))
            .collect();
        
        snapshots.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        
        // This is a simplified retention - real implementation would be more complex
        let keep_total = policy.keep_hourly + policy.keep_daily + policy.keep_weekly + policy.keep_monthly + policy.keep_yearly;
        
        if snapshots.len() > keep_total {
            for snap in &snapshots[keep_total..] {
                self.delete_snapshot(snap, false)?;
            }
        }
        
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct SnapshotConfig {
    backend: BackendType,
    policies: Vec<BackupPolicy>,
}

fn run_tui(mut manager: SnapshotManager) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut last_tick = std::time::Instant::now();
    let tick_rate = Duration::from_millis(250);

    loop {
        terminal.draw(|f| ui(f, &mut manager))?;

        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(tick_rate);
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            if manager.show_details {
                                manager.show_details = false;
                            } else {
                                break;
                            }
                        }
                        KeyCode::Up => {
                            if manager.selected > 0 {
                                manager.selected -= 1;
                                manager.list_state.select(Some(manager.selected));
                            }
                        }
                        KeyCode::Down => {
                            if manager.selected + 1 < manager.snapshots.len() {
                                manager.selected += 1;
                                manager.list_state.select(Some(manager.selected));
                            }
                        }
                        KeyCode::Enter => {
                            manager.show_details = true;
                        }
                        KeyCode::Char('c') => {
                            // Create snapshot
                        }
                        KeyCode::Char('d') => {
                            // Delete snapshot
                        }
                        KeyCode::Char('r') => {
                            // Rollback
                        }
                        KeyCode::Char('R') => {
                            manager.refresh()?;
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

fn ui(f: &mut Frame, manager: &mut SnapshotManager) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    let header = Paragraph::new(format!("RustOS Snapshot Manager ({:?})", manager.current_backend))
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, chunks[0]);

    let rows: Vec<Row> = manager.snapshots.iter().enumerate().map(|(i, snap)| {
        let dt = chrono::DateTime::from_timestamp(snap.timestamp as i64, 0)
            .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| "Unknown".to_string());
        
        let style = if i == manager.selected {
            Style::default().bg(Color::Blue).fg(Color::White)
        } else {
            Style::default()
        };

        Row::new(vec![
            Cell::from(snap.name.as_str()),
            Cell::from(dt),
            Cell::from(format!("{:.1}G", snap.size as f64 / 1_073_741_824.0)),
            Cell::from(if snap.readonly { "RO" } else { "RW" }),
            Cell::from(snap.tags.join(",")),
            Cell::from(snap.description.as_deref().unwrap_or("-")),
        ]).style(style)
    }).collect();

    let widths = [
        Constraint::Percentage(20),
        Constraint::Percentage(20),
        Constraint::Percentage(10),
        Constraint::Percentage(8),
        Constraint::Percentage(15),
        Constraint::Percentage(27),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Name", "Timestamp", "Size", "Mode", "Tags", "Description"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title("Snapshots"))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    f.render_stateful_widget(table, chunks[1], &mut manager.list_state);

    let help = "↑/↓ Navigate | Enter Details | c Create | d Delete | r Rollback | R Refresh | q Quit";
    let footer = Paragraph::new(help)
        .style(Style::default().fg(Color::Gray))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(footer, chunks[2]);
}

fn run_cli(cli: Cli, manager: &mut SnapshotManager) -> Result<()> {
    if let Some(cmd) = cli.command {
        match cmd {
            Commands::Create(args) => {
                let snapshot = manager.create_snapshot(args)?;
                println!("Created snapshot: {} ({})", snapshot.name, snapshot.id);
            }
            Commands::List(args) => {
                let snaps = if let Some(path) = args.path {
                    manager.list_snapshots(Some(path))?
                } else {
                    manager.snapshots.clone()
                };
                
                let limit = args.limit.unwrap_or(snaps.len());
                for snap in snaps.iter().take(limit) {
                    let dt = chrono::DateTime::from_timestamp(snap.timestamp as i64, 0)
                        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                        .unwrap_or_else(|| "Unknown".to_string());
                    println!("{}  {}  {:>8}  {}  {}", 
                        snap.name, dt, 
                        format!("{:.1}G", snap.size as f64 / 1_073_741_824.0),
                        if snap.readonly { "RO" } else { "RW" },
                        snap.description.as_deref().unwrap_or("-")
                    );
                }
            }
            Commands::Info { snapshot } => {
                if let Some(snap) = manager.snapshots.iter().find(|s| s.name == snapshot || s.id == snapshot) {
                    let dt = chrono::DateTime::from_timestamp(snap.timestamp as i64, 0)
                        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                        .unwrap_or_else(|| "Unknown".to_string());
                    println!("Name: {}", snap.name);
                    println!("ID: {}", snap.id);
                    println!("Path: {}", snap.path.display());
                    println!("Backend: {:?}", snap.backend);
                    println!("Timestamp: {}", dt);
                    println!("Read-only: {}", snap.readonly);
                    println!("Size: {:.1}G", snap.size as f64 / 1_073_741_824.0);
                    println!("Parent: {}", snap.parent.as_deref().unwrap_or("-"));
                    println!("Description: {}", snap.description.as_deref().unwrap_or("-"));
                    println!("Tags: {}", snap.tags.join(", "));
                } else {
                    anyhow::bail!("Snapshot not found: {}", snapshot);
                }
            }
            Commands::Rollback { snapshot, force } => {
                if let Some(snap) = manager.snapshots.iter().find(|s| s.name == snapshot || s.id == snapshot) {
                    manager.rollback_snapshot(snap, force)?;
                    println!("Rolled back to {}", snap.name);
                } else {
                    anyhow::bail!("Snapshot not found: {}", snapshot);
                }
            }
            Commands::Delete { snapshot, force } => {
                if let Some(snap) = manager.snapshots.iter().find(|s| s.name == snapshot || s.id == snapshot) {
                    manager.delete_snapshot(snap, force)?;
                    println!("Deleted {}", snap.name);
                } else {
                    anyhow::bail!("Snapshot not found: {}", snapshot);
                }
            }
            Commands::Diff { snapshot1, snapshot2 } => {
                let snap1 = manager.snapshots.iter().find(|s| s.name == snapshot1 || s.id == snapshot1)
                    .ok_or_else(|| anyhow::anyhow!("Snapshot not found: {}", snapshot1))?;
                let snap2 = manager.snapshots.iter().find(|s| s.name == snapshot2 || s.id == snapshot2)
                    .ok_or_else(|| anyhow::anyhow!("Snapshot not found: {}", snapshot2))?;
                let diff = manager.diff_snapshots(snap1, snap2)?;
                println!("{}", diff);
            }
            Commands::Config(action) => match action {
                ConfigAction::AddPolicy { name, path, schedule, keep_hourly, keep_daily, keep_weekly, keep_monthly, keep_yearly } => {
                    let policy = BackupPolicy {
                        name,
                        path,
                        schedule,
                        keep_hourly,
                        keep_daily,
                        keep_weekly,
                        keep_monthly,
                        keep_yearly,
                        enabled: true,
                        last_run: None,
                    };
                    manager.add_policy(policy)?;
                    println!("Added backup policy");
                }
                ConfigAction::RemovePolicy { name } => {
                    manager.remove_policy(&name)?;
                    println!("Removed backup policy");
                }
                ConfigAction::ListPolicies => {
                    for p in &manager.policies {
                        println!("{}: {} (schedule: {}, keep: {}h/{}d/{}w/{}m/{}y)", 
                            p.name, p.path.display(), p.schedule,
                            p.keep_hourly, p.keep_daily, p.keep_weekly, p.keep_monthly, p.keep_yearly);
                    }
                }
                ConfigAction::SetBackend { backend } => {
                    manager.current_backend = backend;
                    manager.save_config()?;
                    println!("Backend set to {:?}", backend);
                }
            },
            Commands::Run => {
                manager.run_backups()?;
                println!("Backup run completed");
            }
            Commands::Status => {
                println!("Backend: {:?}", manager.current_backend);
                println!("Snapshots: {}", manager.snapshots.len());
                println!("Policies: {}", manager.policies.len());
                for p in &manager.policies {
                    let status = if p.enabled { "enabled" } else { "disabled" };
                    let last = p.last_run.map(|t| chrono::DateTime::from_timestamp(t as i64, 0).map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()).unwrap_or_else(|| "never".to_string());
                    println!("  {}: {} (last: {})", p.name, status, last);
                }
            }
            Commands::Mount { snapshot, mountpoint } => {
                if let Some(snap) = manager.snapshots.iter().find(|s| s.name == snapshot || s.id == snapshot) {
                    manager.mount_snapshot(snap, &mountpoint)?;
                    println!("Mounted {} at {}", snap.name, mountpoint.display());
                } else {
                    anyhow::bail!("Snapshot not found: {}", snapshot);
                }
            }
            Commands::Unmount { mountpoint } => {
                manager.unmount_snapshot(&mountpoint)?;
                println!("Unmounted {}", mountpoint.display());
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

    let config_dir = cli.config_dir.unwrap_or_else(|| PathBuf::from("/etc/rustos/snapshots"));
    let mut manager = SnapshotManager::new(config_dir)?;

    if cli.tui || cli.command.is_none() {
        run_tui(manager)?;
    } else {
        run_cli(cli, &mut manager)?;
    }

    Ok(())
}