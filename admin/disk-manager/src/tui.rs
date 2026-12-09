use anyhow::{Context, Result};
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
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs, Wrap},
    Frame, Terminal,
};
use std::io;
use tokio::time::interval;

use crate::partition::PartitionManager;
use crate::filesystem::FilesystemManager;
use crate::lvm::LvmManager;
use crate::btrfs::BtrfsManager;
use crate::mount::MountManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Disks,
    Lvm,
    Btrfs,
    Mounts,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Disks => "Disks",
            Tab::Lvm => "LVM",
            Tab::Btrfs => "Btrfs",
            Tab::Mounts => "Mounts",
        }
    }
}

pub async fn run_tui(
    part_mgr: PartitionManager,
    fs_mgr: FilesystemManager,
    lvm_mgr: LvmManager,
    btrfs_mgr: BtrfsManager,
    mount_mgr: MountManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = DiskApp::new(part_mgr, fs_mgr, lvm_mgr, btrfs_mgr, mount_mgr);
    let res = app.run(&mut terminal).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

struct DiskApp {
    part_mgr: PartitionManager,
    fs_mgr: FilesystemManager,
    lvm_mgr: LvmManager,
    btrfs_mgr: BtrfsManager,
    mount_mgr: MountManager,
    
    current_tab: Tab,
    disks: Vec<crate::partition::DiskInfo>,
    disk_state: ListState,
    selected_disk: Option<usize>,
    pvs: Vec<crate::lvm::PhysicalVolume>,
    vgs: Vec<crate::lvm::VolumeGroup>,
    lvs: Vec<crate::lvm::LogicalVolume>,
    mounts: Vec<crate::mount::MountInfo>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl DiskApp {
    fn new(
        part_mgr: PartitionManager,
        fs_mgr: FilesystemManager,
        lvm_mgr: LvmManager,
        btrfs_mgr: BtrfsManager,
        mount_mgr: MountManager,
    ) -> Self {
        let mut disk_state = ListState::default();
        disk_state.select(Some(0));
        
        Self {
            part_mgr,
            fs_mgr,
            lvm_mgr,
            btrfs_mgr,
            mount_mgr,
            current_tab: Tab::Disks,
            disks: Vec::new(),
            disk_state,
            selected_disk: Some(0),
            pvs: Vec::new(),
            vgs: Vec::new(),
            lvs: Vec::new(),
            mounts: Vec::new(),
            show_details: false,
            last_refresh: std::time::Instant::now(),
        }
    }

    async fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        let mut refresh_interval = interval(std::time::Duration::from_secs(5));
        
        // Initial load
        self.refresh_all();

        loop {
            terminal.draw(|f| self.ui(f))?;

            if event::poll(std::time::Duration::from_millis(100))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => {
                                if self.show_details {
                                    self.show_details = false;
                                } else {
                                    return Ok(());
                                }
                            }
                            KeyCode::Right | KeyCode::Char('l') => {
                                self.next_tab();
                            }
                            KeyCode::Left | KeyCode::Char('h') => {
                                self.prev_tab();
                            }
                            KeyCode::Tab => {
                                self.next_tab();
                            }
                            KeyCode::BackTab => {
                                self.prev_tab();
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                if !self.show_details {
                                    self.previous_item();
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_details {
                                    self.next_item();
                                }
                            }
                            KeyCode::Enter => {
                                if !self.show_details {
                                    self.show_details = true;
                                }
                            }
                            KeyCode::Char('r') => {
                                self.refresh_all();
                            }
                            _ => {}
                        }
                    }
                }
            }

            if self.last_refresh.elapsed().as_secs() >= 5 {
                self.refresh_all();
                self.last_refresh = std::time::Instant::now();
            }

            refresh_interval.tick().await;
        }
    }

    fn next_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Disks => Tab::Lvm,
            Tab::Lvm => Tab::Btrfs,
            Tab::Btrfs => Tab::Mounts,
            Tab::Mounts => Tab::Disks,
        };
        self.show_details = false;
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Disks => Tab::Mounts,
            Tab::Lvm => Tab::Disks,
            Tab::Btrfs => Tab::Lvm,
            Tab::Mounts => Tab::Btrfs,
        };
        self.show_details = false;
    }

    fn next_item(&mut self) {
        let items = match self.current_tab {
            Tab::Disks => &self.disks,
            Tab::Lvm => &self.lvs,
            Tab::Btrfs => &Vec::new(),
            Tab::Mounts => &self.mounts,
        };
        
        if items.is_empty() { return; }
        
        match self.current_tab {
            Tab::Disks => {
                let i = self.selected_disk.unwrap_or(0);
                self.selected_disk = Some((i + 1) % items.len());
                self.disk_state.select(self.selected_disk);
            }
            Tab::Lvm => {
                // Navigate LVs
            }
            Tab::Mounts => {
                // Navigate mounts
            }
            _ => {}
        }
    }

    fn previous_item(&mut self) {
        let items = match self.current_tab {
            Tab::Disks => &self.disks,
            Tab::Lvm => &self.lvs,
            Tab::Btrfs => &Vec::new(),
            Tab::Mounts => &self.mounts,
        };
        
        if items.is_empty() { return; }
        
        match self.current_tab {
            Tab::Disks => {
                let i = self.selected_disk.unwrap_or(0);
                self.selected_disk = Some(if i == 0 { items.len() - 1 } else { i - 1 });
                self.disk_state.select(self.selected_disk);
            }
            Tab::Lvm => {}
            Tab::Mounts => {}
            _ => {}
        }
    }

    fn refresh_all(&mut self) {
        if let Ok(disks) = self.part_mgr.list_disks() {
            self.disks = disks;
            if self.selected_disk.is_none() && !self.disks.is_empty() {
                self.selected_disk = Some(0);
                self.disk_state.select(Some(0));
            }
        }
        
        if let Ok(pvs) = self.lvm_mgr.pv_display() {
            self.pvs = pvs;
        }
        
        if let Ok(vgs) = self.lvm_mgr.vg_display() {
            self.vgs = vgs;
        }
        
        if let Ok(lvs) = self.lvm_mgr.lv_display() {
            self.lvs = lvs;
        }
        
        if let Ok(mounts) = self.mount_mgr.list_mounts() {
            self.mounts = mounts;
        }
    }

    fn ui(&mut self, f: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(0)])
            .split(f.size());

        // Tabs
        let tabs = Tabs::new(
            Tab::all().iter().map(|t| t.title()).collect::<Vec<_>>()
        )
        .block(Block::default().borders(Borders::ALL).title(" Disk Manager "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Disks => self.render_disks(f, chunks[1]),
            Tab::Lvm => self.render_lvm(f, chunks[1]),
            Tab::Btrfs => self.render_btrfs(f, chunks[1]),
            Tab::Mounts => self.render_mounts(f, chunks[1]),
        }
    }

    fn render_disks(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        // Disk list
        let items: Vec<ListItem> = self.disks.iter().enumerate().map(|(i, disk)| {
            let style = if self.selected_disk == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let type_str = if disk.rotational { "HDD" } else { "SSD" };
            let removable = if disk.removable { " [R]" } else { "" };
            
            let content = Line::from(vec![
                Span::styled(format!("{:<8} ", disk.name), style),
                Span::styled(format!("{:<10} ", crate::partition::format_bytes(disk.size)), style),
                Span::styled(format!("{:<6} ", type_str), style),
                Span::styled(format!("{:<20} ", disk.model), style),
                Span::styled(removable, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Disks "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.disk_state);

        // Details or partitions
        if self.show_details {
            if let Some(idx) = self.selected_disk {
                if let Some(disk) = self.disks.get(idx) {
                    let text = Text::from(disk.detailed());
                    let paragraph = Paragraph::new(text)
                        .block(Block::default().borders(Borders::ALL).title(" Details "))
                        .wrap(Wrap { trim: true });
                    f.render_widget(paragraph, chunks[1]);
                }
            }
        } else if let Some(idx) = self.selected_disk {
            if let Some(disk) = self.disks.get(idx) {
                if !disk.partitions.is_empty() {
                    let items: Vec<ListItem> = disk.partitions.iter().map(|part| {
                        let content = Line::from(vec![
                            Span::styled(format!("  {:<3} ", part.number), Style::default()),
                            Span::styled(format!("{:<10} ", crate::partition::format_bytes(part.size)), Style::default()),
                            Span::styled(format!("{:<10} ", part.fs_type), Style::default()),
                            Span::styled(format!("{:<15} ", part.label), Style::default()),
                            Span::styled(part.flags.join(","), Style::default()),
                        ]);
                        ListItem::new(content)
                    }).collect();

                    let list = List::new(items)
                        .block(Block::default().borders(Borders::ALL).title(" Partitions "))
                        .highlight_style(Style::default().add_modifier(Modifier::BOLD));
                    
                    let mut state = ListState::default();
                    f.render_stateful_widget(list, chunks[1], &mut state);
                } else {
                    let paragraph = Paragraph::new("No partitions")
                        .block(Block::default().borders(Borders::ALL).title(" Partitions "))
                        .wrap(Wrap { trim: true });
                    f.render_widget(paragraph, chunks[1]);
                }
            }
        } else {
            self.render_help(f, chunks[1]);
        }
    }

    fn render_lvm(&self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Ratio(1, 3), Constraint::Ratio(1, 3), Constraint::Ratio(1, 3)])
            .split(area);

        // PVs
        let pv_items: Vec<ListItem> = self.pvs.iter().map(|pv| {
            let content = Line::from(vec![
                Span::styled(format!("{:<20} ", pv.name), Style::default()),
                Span::styled(format!("{:<20} ", pv.vg_name), Style::default()),
                Span::styled(format!("{:<10} ", crate::lvm::format_bytes(pv.size)), Style::default()),
                Span::styled(format!("{:<10} ", crate::lvm::format_bytes(pv.free)), Style::default()),
                Span::styled(&pv.attrs, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let pv_list = List::new(pv_items)
            .block(Block::default().borders(Borders::ALL).title(" Physical Volumes "));
        f.render_widget(pv_list, chunks[0]);

        // VGs
        let vg_items: Vec<ListItem> = self.vgs.iter().map(|vg| {
            let content = Line::from(vec![
                Span::styled(format!("{:<20} ", vg.name), Style::default()),
                Span::styled(format!("{:<10} ", crate::lvm::format_bytes(vg.size)), Style::default()),
                Span::styled(format!("{:<10} ", crate::lvm::format_bytes(vg.free)), Style::default()),
                Span::styled(format!("PV:{:<3} LV:{:<3} SN:{:<3} ", vg.pv_count, vg.lv_count, vg.snap_count), Style::default()),
                Span::styled(&vg.attrs, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let vg_list = List::new(vg_items)
            .block(Block::default().borders(Borders::ALL).title(" Volume Groups "));
        f.render_widget(vg_list, chunks[1]);

        // LVs
        let lv_items: Vec<ListItem> = self.lvs.iter().map(|lv| {
            let content = Line::from(vec![
                Span::styled(format!("{:<20} ", lv.name), Style::default()),
                Span::styled(format!("{:<20} ", lv.vg_name), Style::default()),
                Span::styled(format!("{:<10} ", crate::lvm::format_bytes(lv.size)), Style::default()),
                Span::styled(&lv.attrs, Style::default()),
                Span::styled(&lv.devices, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let lv_list = List::new(lv_items)
            .block(Block::default().borders(Borders::ALL).title(" Logical Volumes "));
        f.render_widget(lv_list, chunks[2]);
    }

    fn render_btrfs(&self, f: &mut Frame, area: Rect) {
        let paragraph = Paragraph::new("Btrfs Management\n\nUse CLI commands for btrfs operations")
            .block(Block::default().borders(Borders::ALL).title(" Btrfs "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_mounts(&self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self.mounts.iter().map(|mnt| {
            let content = Line::from(vec![
                Span::styled(format!("{:<30} ", mnt.device), Style::default()),
                Span::styled(format!("{:<25} ", mnt.mountpoint), Style::default()),
                Span::styled(format!("{:<10} ", mnt.fstype), Style::default()),
                Span::styled(&mnt.options, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Mount Points "));
        f.render_widget(list, area);
    }

    fn render_help(&self, f: &mut Frame, area: Rect) {
        let help = r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate list
  Enter          - Show details
  r              - Refresh
  q / Esc        - Quit / Close panel

Tabs:
  Disks  - Block devices and partitions
  LVM    - Physical/Volume Groups, Logical Volumes
  Btrfs  - Btrfs filesystems
  Mounts - Mounted filesystems"#;
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 4] {
        [Tab::Disks, Tab::Lvm, Tab::Btrfs, Tab::Mounts]
    }
}