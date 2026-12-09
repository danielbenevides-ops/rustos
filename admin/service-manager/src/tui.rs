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
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use std::io;
use std::time::Duration;
use tokio::time::interval;

use crate::runit::RunitManager;
use crate::service::Service;

pub async fn run_tui(manager: RunitManager) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(manager);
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

struct App {
    manager: RunitManager,
    services: Vec<Service>,
    list_state: ListState,
    selected: Option<usize>,
    show_details: bool,
    show_logs: bool,
    log_lines: Vec<String>,
    last_refresh: std::time::Instant,
}

impl App {
    fn new(manager: RunitManager) -> Self {
        let services = manager.list_services().unwrap_or_default();
        let mut list_state = ListState::default();
        if !services.is_empty() {
            list_state.select(Some(0));
        }
        
        Self {
            manager,
            services,
            list_state,
            selected: Some(0),
            show_details: false,
            show_logs: false,
            log_lines: Vec::new(),
            last_refresh: std::time::Instant::now(),
        }
    }

    async fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        let mut refresh_interval = interval(Duration::from_secs(2));
        
        loop {
            // Auto-refresh
            if self.last_refresh.elapsed().as_secs() >= 2 {
                self.refresh_services();
                self.last_refresh = std::time::Instant::now();
            }

            terminal.draw(|f| self.ui(f))?;

            // Handle events with timeout
            if event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => {
                                if self.show_logs || self.show_details {
                                    self.show_logs = false;
                                    self.show_details = false;
                                } else {
                                    return Ok(());
                                }
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                if !self.show_logs {
                                    self.previous();
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_logs {
                                    self.next();
                                }
                            }
                            KeyCode::Enter => {
                                if !self.show_logs && self.selected.is_some() {
                                    self.show_details = true;
                                }
                            }
                            KeyCode::Char(' ') => {
                                if let Some(idx) = self.selected {
                                    self.toggle_service(idx).await?;
                                }
                            }
                            KeyCode::Char('e') => {
                                if let Some(idx) = self.selected {
                                    self.enable_service(idx).await?;
                                }
                            }
                            KeyCode::Char('d') => {
                                if let Some(idx) = self.selected {
                                    self.disable_service(idx).await?;
                                }
                            }
                            KeyCode::Char('r') => {
                                if let Some(idx) = self.selected {
                                    self.restart_service(idx).await?;
                                }
                            }
                            KeyCode::Char('l') => {
                                if let Some(idx) = self.selected {
                                    self.show_logs = true;
                                    self.load_logs(idx).await?;
                                }
                            }
                            KeyCode::Char('R') => {
                                self.refresh_services();
                            }
                            _ => {}
                        }
                    }
                }
            }

            refresh_interval.tick().await;
        }
    }

    fn refresh_services(&mut self) {
        if let Ok(services) = self.manager.list_services() {
            let selected_name = self.selected.and_then(|i| self.services.get(i)).map(|s| s.name.clone());
            self.services = services;
            
            if let Some(name) = selected_name {
                self.selected = self.services.iter().position(|s| s.name == name);
            } else if !self.services.is_empty() {
                self.selected = Some(0);
            } else {
                self.selected = None;
            }
            
            self.list_state.select(self.selected);
        }
    }

    fn next(&mut self) {
        if self.services.is_empty() { return; }
        let i = self.selected.unwrap_or(0);
        self.selected = Some((i + 1) % self.services.len());
        self.list_state.select(self.selected);
    }

    fn previous(&mut self) {
        if self.services.is_empty() { return; }
        let i = self.selected.unwrap_or(0);
        self.selected = Some(if i == 0 { self.services.len() - 1 } else { i - 1 });
        self.list_state.select(self.selected);
    }

    async fn toggle_service(&mut self, idx: usize) -> Result<()> {
        let service = &self.services[idx];
        if service.running {
            self.manager.stop_service(&service.name)?;
        } else {
            self.manager.start_service(&service.name)?;
        }
        self.refresh_services();
        Ok(())
    }

    async fn enable_service(&mut self, idx: usize) -> Result<()> {
        let service = &self.services[idx];
        if !service.enabled {
            self.manager.enable_service(&service.name)?;
            self.refresh_services();
        }
        Ok(())
    }

    async fn disable_service(&mut self, idx: usize) -> Result<()> {
        let service = &self.services[idx];
        if service.enabled {
            self.manager.disable_service(&service.name)?;
            self.refresh_services();
        }
        Ok(())
    }

    async fn restart_service(&mut self, idx: usize) -> Result<()> {
        let service = &self.services[idx];
        self.manager.restart_service(&service.name)?;
        self.refresh_services();
        Ok(())
    }

    async fn load_logs(&mut self, idx: usize) -> Result<()> {
        let service = &self.services[idx];
        if let Some(log_path) = self.manager.get_service_log_path(&service.name) {
            let content = tokio::fs::read_to_string(&log_path).await?;
            self.log_lines = content.lines().rev().take(200).map(|s| s.to_string()).collect();
            self.log_lines.reverse();
        }
        Ok(())
    }

    fn ui(&mut self, f: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(f.size());

        self.render_service_list(f, chunks[0]);
        
        if self.show_logs {
            self.render_logs(f, chunks[1]);
        } else if self.show_details {
            self.render_details(f, chunks[1]);
        } else {
            self.render_help(f, chunks[1]);
        }
    }

    fn render_service_list(&mut self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self.services.iter().enumerate().map(|(i, svc)| {
            let style = if self.selected == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else if svc.running {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Red)
            };

            let status = if svc.running { "● RUNNING" } else { "○ STOPPED" };
            let enabled = if svc.enabled { "[ENABLED]" } else { "[DISABLED]" };
            
            let content = Line::from(vec![
                Span::styled(format!("{:<3} ", status), style),
                Span::styled(format!("{:<12} ", enabled), style),
                Span::styled(&svc.name, style),
                Span::styled("  ", style),
                Span::styled(svc.description.as_deref().unwrap_or(""), style.fg(Color::Gray)),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Services "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, area, &mut self.list_state);
    }

    fn render_details(&self, f: &mut Frame, area: Rect) {
        if let Some(idx) = self.selected {
            let svc = &self.services[idx];
            let text = Text::from(svc.detailed_status());
            let paragraph = Paragraph::new(text)
                .block(Block::default().borders(Borders::ALL).title(" Details "))
                .wrap(Wrap { trim: true });
            f.render_widget(paragraph, area);
        }
    }

    fn render_logs(&self, f: &mut Frame, area: Rect) {
        let text = Text::from(self.log_lines.join("\n"));
        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" Logs (press Esc to close) "))
            .wrap(Wrap { trim: true })
            .scroll(((self.log_lines.len().saturating_sub(area.height as usize - 2)) as u16, 0));
        f.render_widget(paragraph, area);
    }

    fn render_help(&self, f: &mut Frame, area: Rect) {
        let help = r#"Key Bindings:
  ↑/k, ↓/j     - Navigate services
  Enter        - Show details
  Space        - Start/Stop service
  e            - Enable service
  d            - Disable service
  r            - Restart service
  l            - View logs
  R            - Refresh list
  q/Esc        - Quit / Close panel

Legend:
  ● Green  = Running
  ○ Red    = Stopped
  [ENABLED]   = Symlink exists in /run/runit
  [DISABLED]  = No symlink"#;
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Left);
        f.render_widget(paragraph, area);
    }
}