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
use crate::bootloader::BootloaderManager;
use crate::user_setup::UserSetupManager;
use crate::config::InstallConfig;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Disk,
    Bootloader,
    Users,
    Config,
    Install,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Disk => "Disk",
            Tab::Bootloader => "Bootloader",
            Tab::Users => "Users",
            Tab::Config => "Config",
            Tab::Install => "Install",
        }
    }
}

pub async fn run_tui(
    partition_mgr: PartitionManager,
    bootloader_mgr: BootloaderManager,
    user_mgr: UserSetupManager,
    config: InstallConfig,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = InstallApp::new(partition_mgr, bootloader_mgr, user_mgr, config);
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

struct InstallApp {
    partition_mgr: PartitionManager,
    bootloader_mgr: BootloaderManager,
    user_mgr: UserSetupManager,
    config: InstallConfig,
    
    current_tab: Tab,
    disks: Vec<String>,
    disk_state: ListState,
    selected_disk: Option<usize>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl InstallApp {
    fn new(
        partition_mgr: PartitionManager,
        bootloader_mgr: BootloaderManager,
        user_mgr: UserSetupManager,
        config: InstallConfig,
    ) -> Self {
        let mut disk_state = ListState::default();
        disk_state.select(Some(0));
        
        Self {
            partition_mgr,
            bootloader_mgr,
            user_mgr,
            config,
            current_tab: Tab::Disk,
            disks: Vec::new(),
            disk_state,
            selected_disk: Some(0),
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
                                return Ok(());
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
                                self.previous_item();
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                self.next_item();
                            }
                            KeyCode::Enter => {
                                self.show_details = true;
                            }
                            KeyCode::Char('r') => {
                                self.refresh_all();
                            }
                            KeyCode::Char('i') => {
                                if self.current_tab == Tab::Install {
                                    self.run_install().await?;
                                }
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
            Tab::Disk => Tab::Bootloader,
            Tab::Bootloader => Tab::Users,
            Tab::Users => Tab::Config,
            Tab::Config => Tab::Install,
            Tab::Install => Tab::Disk,
        };
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Disk => Tab::Install,
            Tab::Bootloader => Tab::Disk,
            Tab::Users => Tab::Bootloader,
            Tab::Config => Tab::Users,
            Tab::Install => Tab::Config,
        };
    }

    fn next_item(&mut self) {
        if self.disks.is_empty() { return; }
        let i = self.selected_disk.unwrap_or(0);
        self.selected_disk = Some((i + 1) % self.disks.len());
        self.disk_state.select(self.selected_disk);
    }

    fn previous_item(&mut self) {
        if self.disks.is_empty() { return; }
        let i = self.selected_disk.unwrap_or(0);
        self.selected_disk = Some(if i == 0 { self.disks.len() - 1 } else { i - 1 });
        self.disk_state.select(self.selected_disk);
    }

    fn refresh_all(&mut self) {
        if let Ok(disks) = self.partition_mgr.list_disks() {
            self.disks = disks;
            if self.selected_disk.is_none() && !self.disks.is_empty() {
                self.selected_disk = Some(0);
                self.disk_state.select(Some(0));
            }
        }
    }

    async fn run_install(&self) -> Result<()> {
        if let Some(idx) = self.selected_disk {
            if let Some(disk) = self.disks.get(idx) {
                // This would run the installation
                // For now just show a message
                return Ok(());
            }
        }
        Ok(())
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
        .block(Block::default().borders(Borders::ALL).title(" System Installer "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Disk => self.render_disk(f, chunks[1]),
            Tab::Bootloader => self.render_bootloader(f, chunks[1]),
            Tab::Users => self.render_users(f, chunks[1]),
            Tab::Config => self.render_config(f, chunks[1]),
            Tab::Install => self.render_install(f, chunks[1]),
        }
    }

    fn render_disk(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(area);

        // Disk list
        let items: Vec<ListItem> = self.disks.iter().enumerate().map(|(i, disk)| {
            let style = if self.selected_disk == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(disk, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Disks "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.disk_state);

        // Disk info
        if let Some(idx) = self.selected_disk {
            if let Some(disk) = self.disks.get(idx) {
                let info = self.partition_mgr.get_disk_info(disk).unwrap_or_default();
                let paragraph = Paragraph::new(info)
                    .block(Block::default().borders(Borders::ALL).title(" Disk Info "))
                    .wrap(Wrap { trim: true });
                f.render_widget(paragraph, chunks[1]);
            }
        }
    }

    fn render_bootloader(&self, f: &mut Frame, area: Rect) {
        let info = format!("EFI: {}\nTarget: {}", 
            if self.config.efi { "Yes" } else { "No" },
            if let Some(idx) = self.selected_disk {
                self.disks.get(idx).map(|s| s.as_str()).unwrap_or("None")
            } else {
                "None"
            });
        
        let paragraph = Paragraph::new(info)
            .block(Block::default().borders(Borders::ALL).title(" Bootloader Config "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_users(&self, f: &mut Frame, area: Rect) {
        let mut text = String::new();
        text.push_str(&format!("Root password: {}\n", if self.config.root_password.is_some() { "Set" } else { "Not set" }));
        text.push_str(&format!("Users: {}\n", self.config.users.len()));
        for user in &self.config.users {
            text.push_str(&format!("  {} (sudo: {})\n", user.username, user.sudo));
        }

        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" User Setup "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_config(&self, f: &mut Frame, area: Rect) {
        let config_text = toml::to_string_pretty(&self.config).unwrap_or_default();
        let paragraph = Paragraph::new(config_text)
            .block(Block::default().borders(Borders::ALL).title(" Configuration "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_install(&self, f: &mut Frame, area: Rect) {
        let mut text = String::new();
        text.push_str("System Installation\n\n");
        text.push_str(&format!("Target disk: {}\n", if let Some(idx) = self.selected_disk {
            self.disks.get(idx).map(|s| s.as_str()).unwrap_or("None")
        } else {
            "None"
        }));
        text.push_str(&format!("EFI mode: {}\n", if self.config.efi { "Yes" } else { "No" }));
        text.push_str(&format!("Partition layout: {}\n", self.config.partition_layout));
        text.push_str(&format!("Hostname: {}\n", self.config.hostname));
        text.push_str(&format!("Timezone: {}\n", self.config.timezone));
        text.push_str(&format!("Dry run: {}\n", if self.config.dry_run { "Yes" } else { "No" }));
        text.push_str("\nPress 'i' to start installation (Enter on Install tab)");

        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" Install "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 5] {
        [Tab::Disk, Tab::Bootloader, Tab::Users, Tab::Config, Tab::Install]
    }
}