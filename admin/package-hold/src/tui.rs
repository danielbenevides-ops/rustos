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

use crate::hold::HoldManager;
use crate::upgrade::UpgradeManager;
use crate::config::ConfigManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Holds,
    Upgrades,
    Config,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Holds => "Holds",
            Tab::Upgrades => "Upgrades",
            Tab::Config => "Config",
        }
    }
}

pub async fn run_tui(
    hold_mgr: HoldManager,
    upgrade_mgr: UpgradeManager,
    config_mgr: ConfigManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = PkgApp::new(hold_mgr, upgrade_mgr, config_mgr);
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

struct PkgApp {
    hold_mgr: HoldManager,
    upgrade_mgr: UpgradeManager,
    config_mgr: ConfigManager,
    
    current_tab: Tab,
    held_packages: Vec<crate::hold::HeldPackage>,
    hold_state: ListState,
    selected_hold: Option<usize>,
    upgradable: Vec<crate::upgrade::UpgradablePackage>,
    upgrade_state: ListState,
    selected_upgrade: Option<usize>,
    config: crate::config::PackageHoldConfig,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl PkgApp {
    fn new(hold_mgr: HoldManager, upgrade_mgr: UpgradeManager, config_mgr: ConfigManager) -> Self {
        let mut hold_state = ListState::default();
        hold_state.select(Some(0));
        let mut upgrade_state = ListState::default();
        upgrade_state.select(Some(0));
        
        let config = config_mgr.get_config().unwrap_or_default();
        
        Self {
            hold_mgr,
            upgrade_mgr,
            config_mgr,
            current_tab: Tab::Holds,
            held_packages: Vec::new(),
            hold_state,
            selected_hold: Some(0),
            upgradable: Vec::new(),
            upgrade_state,
            selected_upgrade: Some(0),
            config,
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
                                        Tab::Holds => self.previous_hold(),
                                        Tab::Upgrades => self.previous_upgrade(),
                                        Tab::Config => {},
                                    }
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_details {
                                    match self.current_tab {
                                        Tab::Holds => self.next_hold(),
                                        Tab::Upgrades => self.next_upgrade(),
                                        Tab::Config => {},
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
                            KeyCode::Char('u') => {
                                if self.current_tab == Tab::Holds {
                                    if let Some(idx) = self.selected_hold {
                                        if let Some(pkg) = self.held_packages.get(idx) {
                                            let _ = self.hold_mgr.unhold_package(&pkg.name);
                                            self.refresh_all();
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('a') => {
                                if self.current_tab == Tab::Holds {
                                    // Add hold - would need input dialog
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
            Tab::Holds => Tab::Upgrades,
            Tab::Upgrades => Tab::Config,
            Tab::Config => Tab::Holds,
        };
        self.show_details = false;
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Holds => Tab::Config,
            Tab::Upgrades => Tab::Holds,
            Tab::Config => Tab::Upgrades,
        };
        self.show_details = false;
    }

    fn next_hold(&mut self) {
        if self.held_packages.is_empty() { return; }
        let i = self.selected_hold.unwrap_or(0);
        self.selected_hold = Some((i + 1) % self.held_packages.len());
        self.hold_state.select(self.selected_hold);
    }

    fn previous_hold(&mut self) {
        if self.held_packages.is_empty() { return; }
        let i = self.selected_hold.unwrap_or(0);
        self.selected_hold = Some(if i == 0 { self.held_packages.len() - 1 } else { i - 1 });
        self.hold_state.select(self.selected_hold);
    }

    fn next_upgrade(&mut self) {
        if self.upgradable.is_empty() { return; }
        let i = self.selected_upgrade.unwrap_or(0);
        self.selected_upgrade = Some((i + 1) % self.upgradable.len());
        self.upgrade_state.select(self.selected_upgrade);
    }

    fn previous_upgrade(&mut self) {
        if self.upgradable.is_empty() { return; }
        let i = self.selected_upgrade.unwrap_or(0);
        self.selected_upgrade = Some(if i == 0 { self.upgradable.len() - 1 } else { i - 1 });
        self.upgrade_state.select(self.selected_upgrade);
    }

    fn refresh_all(&mut self) {
        if let Ok(held) = self.hold_mgr.list_held() {
            self.held_packages = held;
            if self.selected_hold.is_none() && !self.held_packages.is_empty() {
                self.selected_hold = Some(0);
                self.hold_state.select(Some(0));
            }
        }
        
        if let Ok(upgradable) = self.upgrade_mgr.check_upgrades() {
            self.upgradable = upgradable;
            if self.selected_upgrade.is_none() && !self.upgradable.is_empty() {
                self.selected_upgrade = Some(0);
                self.upgrade_state.select(Some(0));
            }
        }
        
        if let Ok(config) = self.config_mgr.get_config() {
            self.config = config;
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
        .block(Block::default().borders(Borders::ALL).title(" Package Hold Manager "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Holds => self.render_holds(f, chunks[1]),
            Tab::Upgrades => self.render_upgrades(f, chunks[1]),
            Tab::Config => self.render_config(f, chunks[1]),
        }
    }

    fn render_holds(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // Held packages list
        let items: Vec<ListItem> = self.held_packages.iter().enumerate().map(|(i, pkg)| {
            let style = if self.selected_hold == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default().fg(Color::Yellow)
            };

            let content = Line::from(vec![
                Span::styled(format!("{:<40} ", pkg.name), style),
                Span::styled(format!("{:<20} ", pkg.version), style),
                Span::styled(&pkg.reason, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Held Packages (u=unhold) "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.hold_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_hold {
                if let Some(pkg) = self.held_packages.get(idx) {
                    let text = Text::from(format!("Package: {}\nVersion: {}\nReason: {}\nDate: {}", 
                        pkg.name, pkg.version, pkg.reason, pkg.date));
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

    fn render_upgrades(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // Upgradable packages list
        let items: Vec<ListItem> = self.upgradable.iter().enumerate().map(|(i, pkg)| {
            let style = if self.selected_upgrade == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default().fg(Color::Green)
            };

            let content = Line::from(vec![
                Span::styled(format!("{:<40} ", pkg.name), style),
                Span::styled(format!("{:<20} ", pkg.current_version), style),
                Span::styled(format!("→ {:<20} ", pkg.new_version), style),
                Span::styled(format!("[{}] ", pkg.repo), style),
                Span::styled(crate::upgrade::format_bytes(pkg.size), style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Upgradable Packages "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.upgrade_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_upgrade {
                if let Some(pkg) = self.upgradable.get(idx) {
                    let text = Text::from(format!("Package: {}\nCurrent: {}\nNew: {}\nRepo: {}\nSize: {}", 
                        pkg.name, pkg.current_version, pkg.new_version, pkg.repo, crate::upgrade::format_bytes(pkg.size)));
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

    fn render_config(&self, f: &mut Frame, area: Rect) {
        let config_text = toml::to_string_pretty(&self.config).unwrap_or_default();
        let paragraph = Paragraph::new(config_text)
            .block(Block::default().borders(Borders::ALL).title(" Configuration "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_help(&self, f: &mut Frame, area: Rect) {
        let help = match self.current_tab {
            Tab::Holds => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate holds
  Enter          - Show details
  u              - Unhold selected package
  a              - Add hold (not implemented in TUI)
  r              - Refresh
  q / Esc        - Quit / Close panel"#,
            Tab::Upgrades => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate upgrades
  Enter          - Show details
  r              - Refresh
  q / Esc        - Quit / Close panel

Run upgrade from CLI:
  pkghold upgrade all --yes"#,
            Tab::Config => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  r              - Refresh
  q / Esc        - Quit / Close panel

Edit config from CLI:
  pkghold config edit"#,
        };
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 3] {
        [Tab::Holds, Tab::Upgrades, Tab::Config]
    }
}