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

use crate::btrfs_snap::BtrfsSnapshotManager;
use crate::zfs_snap::ZfsSnapshotManager;
use crate::btrbk::BtrbkManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Btrfs,
    Zfs,
    Btrbk,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Btrfs => "Btrfs",
            Tab::Zfs => "ZFS",
            Tab::Btrbk => "Btrbk",
        }
    }
}

pub async fn run_tui(
    btrfs_mgr: BtrfsSnapshotManager,
    zfs_mgr: ZfsSnapshotManager,
    btrbk_mgr: BtrbkManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = SnapApp::new(btrfs_mgr, zfs_mgr, btrbk_mgr);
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

struct SnapApp {
    btrfs_mgr: BtrfsSnapshotManager,
    zfs_mgr: ZfsSnapshotManager,
    btrbk_mgr: BtrbkManager,
    
    current_tab: Tab,
    btrfs_snapshots: Vec<crate::btrfs_snap::BtrfsSnapshot>,
    btrfs_state: ListState,
    selected_btrfs: Option<usize>,
    zfs_snapshots: Vec<crate::zfs_snap::ZfsSnapshot>,
    zfs_state: ListState,
    selected_zfs: Option<usize>,
    btrbk_backups: Vec<crate::btrbk::BtrbkBackup>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl SnapApp {
    fn new(
        btrfs_mgr: BtrfsSnapshotManager,
        zfs_mgr: ZfsSnapshotManager,
        btrbk_mgr: BtrbkManager,
    ) -> Self {
        let mut btrfs_state = ListState::default();
        btrfs_state.select(Some(0));
        let mut zfs_state = ListState::default();
        zfs_state.select(Some(0));
        
        Self {
            btrfs_mgr,
            zfs_mgr,
            btrbk_mgr,
            current_tab: Tab::Btrfs,
            btrfs_snapshots: Vec::new(),
            btrfs_state,
            selected_btrfs: Some(0),
            zfs_snapshots: Vec::new(),
            zfs_state,
            selected_zfs: Some(0),
            btrbk_backups: Vec::new(),
            show_details: false,
            last_refresh: std::time::Instant::now(),
        }
    }

    async fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        let mut refresh_interval = interval(std::time::Duration::from_secs(10));
        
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
                                    match self.current_tab {
                                        Tab::Btrfs => self.previous_btrfs(),
                                        Tab::Zfs => self.previous_zfs(),
                                        Tab::Btrbk => {},
                                    }
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_details {
                                    match self.current_tab {
                                        Tab::Btrfs => self.next_btrfs(),
                                        Tab::Zfs => self.next_zfs(),
                                        Tab::Btrbk => {},
                                    }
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
                            KeyCode::Char('d') => {
                                if self.current_tab == Tab::Btrfs {
                                    if let Some(idx) = self.selected_btrfs {
                                        if let Some(snap) = self.btrfs_snapshots.get(idx) {
                                            let _ = self.btrfs_mgr.delete_snapshot(&snap.path);
                                            self.refresh_all();
                                        }
                                    }
                                } else if self.current_tab == Tab::Zfs {
                                    if let Some(idx) = self.selected_zfs {
                                        if let Some(snap) = self.zfs_snapshots.get(idx) {
                                            let _ = self.zfs_mgr.delete_snapshot(&snap.name);
                                            self.refresh_all();
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }

            if self.last_refresh.elapsed().as_secs() >= 10 {
                self.refresh_all();
                self.last_refresh = std::time::Instant::now();
            }

            refresh_interval.tick().await;
        }
    }

    fn next_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Btrfs => Tab::Zfs,
            Tab::Zfs => Tab::Btrbk,
            Tab::Btrbk => Tab::Btrfs,
        };
        self.show_details = false;
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Btrfs => Tab::Btrbk,
            Tab::Zfs => Tab::Btrfs,
            Tab::Btrbk => Tab::Zfs,
        };
        self.show_details = false;
    }

    fn next_btrfs(&mut self) {
        if self.btrfs_snapshots.is_empty() { return; }
        let i = self.selected_btrfs.unwrap_or(0);
        self.selected_btrfs = Some((i + 1) % self.btrfs_snapshots.len());
        self.btrfs_state.select(self.selected_btrfs);
    }

    fn previous_btrfs(&mut self) {
        if self.btrfs_snapshots.is_empty() { return; }
        let i = self.selected_btrfs.unwrap_or(0);
        self.selected_btrfs = Some(if i == 0 { self.btrfs_snapshots.len() - 1 } else { i - 1 });
        self.btrfs_state.select(self.selected_btrfs);
    }

    fn next_zfs(&mut self) {
        if self.zfs_snapshots.is_empty() { return; }
        let i = self.selected_zfs.unwrap_or(0);
        self.selected_zfs = Some((i + 1) % self.zfs_snapshots.len());
        self.zfs_state.select(self.selected_zfs);
    }

    fn previous_zfs(&mut self) {
        if self.zfs_snapshots.is_empty() { return; }
        let i = self.selected_zfs.unwrap_or(0);
        self.selected_zfs = Some(if i == 0 { self.zfs_snapshots.len() - 1 } else { i - 1 });
        self.zfs_state.select(self.selected_zfs);
    }

    fn refresh_all(&mut self) {
        // For btrfs, we'd need a path - using root for now
        if let Ok(snaps) = self.btrfs_mgr.list_snapshots("/") {
            self.btrfs_snapshots = snaps;
            if self.selected_btrfs.is_none() && !self.btrfs_snapshots.is_empty() {
                self.selected_btrfs = Some(0);
                self.btrfs_state.select(Some(0));
            }
        }
        
        if let Ok(snaps) = self.zfs_mgr.list_snapshots(None) {
            self.zfs_snapshots = snaps;
            if self.selected_zfs.is_none() && !self.zfs_snapshots.is_empty() {
                self.selected_zfs = Some(0);
                self.zfs_state.select(Some(0));
            }
        }
        
        if let Ok(backups) = self.btrbk_mgr.list_backups(None) {
            self.btrbk_backups = backups;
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
        .block(Block::default().borders(Borders::ALL).title(" Snapshot Manager "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Btrfs => self.render_btrfs(f, chunks[1]),
            Tab::Zfs => self.render_zfs(f, chunks[1]),
            Tab::Btrbk => self.render_btrbk(f, chunks[1]),
        }
    }

    fn render_btrfs(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // Btrfs snapshots list
        let items: Vec<ListItem> = self.btrfs_snapshots.iter().enumerate().map(|(i, snap)| {
            let style = if self.selected_btrfs == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(format!("ID {:<8} ", snap.id), style),
                Span::styled(format!("gen {:<8} ", snap.gen), style),
                Span::styled(format!("top {:<8} ", snap.top_level), style),
                Span::styled(&snap.path, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Btrfs Snapshots (d=delete) "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.btrfs_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_btrfs {
                if let Some(snap) = self.btrfs_snapshots.get(idx) {
                    let text = Text::from(format!("Path: {}\nID: {}\nGen: {}\nTop Level: {}", 
                        snap.path, snap.id, snap.gen, snap.top_level));
                    let paragraph = Paragraph::new(text)
                        .block(Block::default().borders(Borders::ALL).title(" Details "))
                        .wrap(Wrap { trim: true });
                    f.render_widget(paragraph, chunks[1]);
                }
            }
        } else {
            self.render_help(f, chunks[1]);
        }
    }

    fn render_zfs(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // ZFS snapshots list
        let items: Vec<ListItem> = self.zfs_snapshots.iter().enumerate().map(|(i, snap)| {
            let style = if self.selected_zfs == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(format!("{:<60} ", snap.name), style),
                Span::styled(format!("{:<10} ", snap.used), style),
                Span::styled(format!("{:<10} ", snap.refer), style),
                Span::styled(&snap.creation, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" ZFS Snapshots (d=delete) "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.zfs_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_zfs {
                if let Some(snap) = self.zfs_snapshots.get(idx) {
                    let text = Text::from(format!("Name: {}\nUsed: {}\nRefer: {}\nCreated: {}\nHolds: {}", 
                        snap.name, snap.used, snap.refer, snap.creation, snap.holds.join(", ")));
                    let paragraph = Paragraph::new(text)
                        .block(Block::default().borders(Borders::ALL).title(" Details "))
                        .wrap(Wrap { trim: true });
                    f.render_widget(paragraph, chunks[1]);
                }
            }
        } else {
            self.render_help(f, chunks[1]);
        }
    }

    fn render_btrbk(&self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self.btrbk_backups.iter().map(|backup| {
            let content = Line::from(vec![
                Span::styled(format!("{:<40} ", backup.name), Style::default()),
                Span::styled(format!("{:<20} ", backup.timestamp), Style::default()),
                Span::styled(format!("{:<10} ", backup.size), Style::default()),
                Span::styled(&backup.status, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Btrbk Backups "));
        f.render_widget(list, area);
    }

    fn render_help(&self, f: &mut Frame, area: Rect) {
        let help = match self.current_tab {
            Tab::Btrfs => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate snapshots
  Enter          - Show details
  d              - Delete selected snapshot
  r              - Refresh
  q / Esc        - Quit / Close panel

Create snapshot from CLI:
  snapmgr btrfs create /path name --readonly"#,
            Tab::Zfs => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate snapshots
  Enter          - Show details
  d              - Delete selected snapshot
  r              - Refresh
  q / Esc        - Quit / Close panel

Create snapshot from CLI:
  snapmgr zfs create dataset name"#,
            Tab::Btrbk => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  r              - Refresh
  q / Esc        - Quit / Close panel

Run backup from CLI:
  snapmgr btrbk run"#,
        };
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 3] {
        [Tab::Btrfs, Tab::Zfs, Tab::Btrbk]
    }
}