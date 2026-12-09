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

use crate::runit_log::RunitLogManager;
use crate::dmesg::DmesgManager;
use crate::audit::AuditManager;
use crate::journal::JournalManager;
use crate::filter::LogFilter;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Runit,
    Dmesg,
    Audit,
    Journal,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Runit => "Runit",
            Tab::Dmesg => "Dmesg",
            Tab::Audit => "Audit",
            Tab::Journal => "Journal",
        }
    }
}

pub async fn run_tui(
    runit_mgr: RunitLogManager,
    dmesg_mgr: DmesgManager,
    audit_mgr: AuditManager,
    journal_mgr: JournalManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = LogApp::new(runit_mgr, dmesg_mgr, audit_mgr, journal_mgr);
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

struct LogApp {
    runit_mgr: RunitLogManager,
    dmesg_mgr: DmesgManager,
    audit_mgr: AuditManager,
    journal_mgr: JournalManager,
    
    current_tab: Tab,
    runit_services: Vec<String>,
    runit_state: ListState,
    selected_runit: Option<usize>,
    runit_logs: Vec<String>,
    runit_log_state: ListState,
    selected_log: Option<usize>,
    filter: LogFilter,
    show_filter: bool,
    filter_input: String,
    last_refresh: std::time::Instant,
}

impl LogApp {
    fn new(
        runit_mgr: RunitLogManager,
        dmesg_mgr: DmesgManager,
        audit_mgr: AuditManager,
        journal_mgr: JournalManager,
    ) -> Self {
        let mut runit_state = ListState::default();
        runit_state.select(Some(0));
        let mut runit_log_state = ListState::default();
        runit_log_state.select(Some(0));
        
        Self {
            runit_mgr,
            dmesg_mgr,
            audit_mgr,
            journal_mgr,
            current_tab: Tab::Runit,
            runit_services: Vec::new(),
            runit_state,
            selected_runit: Some(0),
            runit_logs: Vec::new(),
            runit_log_state,
            selected_log: Some(0),
            filter: LogFilter::new(),
            show_filter: false,
            filter_input: String::new(),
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
                        if self.show_filter {
                            match key.code {
                                KeyCode::Esc => {
                                    self.show_filter = false;
                                    self.filter_input.clear();
                                }
                                KeyCode::Enter => {
                                    self.apply_filter();
                                    self.show_filter = false;
                                }
                                KeyCode::Backspace => {
                                    self.filter_input.pop();
                                }
                                KeyCode::Char(c) => {
                                    self.filter_input.push(c);
                                }
                                _ => {}
                            }
                            continue;
                        }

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
                                self.load_logs();
                            }
                            KeyCode::Char('r') => {
                                self.refresh_all();
                            }
                            KeyCode::Char('/') => {
                                self.show_filter = true;
                                self.filter_input.clear();
                            }
                            KeyCode::Char('c') => {
                                self.filter = LogFilter::new();
                                self.refresh_logs();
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
            Tab::Runit => Tab::Dmesg,
            Tab::Dmesg => Tab::Audit,
            Tab::Audit => Tab::Journal,
            Tab::Journal => Tab::Runit,
        };
        self.selected_log = None;
        self.runit_logs.clear();
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Runit => Tab::Journal,
            Tab::Dmesg => Tab::Runit,
            Tab::Audit => Tab::Dmesg,
            Tab::Journal => Tab::Audit,
        };
        self.selected_log = None;
        self.runit_logs.clear();
    }

    fn next_item(&mut self) {
        let items = match self.current_tab {
            Tab::Runit => &self.runit_services,
            Tab::Dmesg => &Vec::new(),
            Tab::Audit => &Vec::new(),
            Tab::Journal => &Vec::new(),
        };
        
        if items.is_empty() { return; }
        
        match self.current_tab {
            Tab::Runit => {
                let i = self.selected_runit.unwrap_or(0);
                self.selected_runit = Some((i + 1) % items.len());
                self.runit_state.select(self.selected_runit);
            }
            _ => {}
        }
    }

    fn previous_item(&mut self) {
        let items = match self.current_tab {
            Tab::Runit => &self.runit_services,
            _ => &Vec::new(),
        };
        
        if items.is_empty() { return; }
        
        match self.current_tab {
            Tab::Runit => {
                let i = self.selected_runit.unwrap_or(0);
                self.selected_runit = Some(if i == 0 { items.len() - 1 } else { i - 1 });
                self.runit_state.select(self.selected_runit);
            }
            _ => {}
        }
    }

    fn refresh_all(&mut self) {
        if let Ok(services) = self.runit_mgr.list_services() {
            self.runit_services = services;
            if self.selected_runit.is_none() && !self.runit_services.is_empty() {
                self.selected_runit = Some(0);
                self.runit_state.select(Some(0));
            }
        }
    }

    fn load_logs(&mut self) {
        if self.current_tab == Tab::Runit {
            if let Some(idx) = self.selected_runit {
                if let Some(service) = self.runit_services.get(idx) {
                    if let Ok(logs) = self.runit_mgr.show_logs(service, 500) {
                        self.runit_logs = logs.lines().map(|s| s.to_string()).collect();
                        self.selected_log = Some(0);
                        self.runit_log_state.select(Some(0));
                    }
                }
            }
        }
    }

    fn apply_filter(&mut self) {
        if !self.filter_input.is_empty() {
            let _ = self.filter.add_pattern(&self.filter_input, None, false);
            self.filter_input.clear();
            self.refresh_logs();
        }
    }

    fn refresh_logs(&mut self) {
        if self.current_tab == Tab::Runit {
            if let Some(idx) = self.selected_runit {
                if let Some(service) = self.runit_services.get(idx) {
                    if let Ok(logs) = self.runit_mgr.show_logs(service, 500) {
                        let all_logs: Vec<String> = logs.lines().map(|s| s.to_string()).collect();
                        self.runit_logs = all_logs.into_iter()
                            .filter(|line| self.filter.matches(line))
                            .collect();
                        self.selected_log = Some(0);
                        self.runit_log_state.select(Some(0));
                    }
                }
            }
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
        .block(Block::default().borders(Borders::ALL).title(" Log Viewer "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Runit => self.render_runit(f, chunks[1]),
            Tab::Dmesg => self.render_dmesg(f, chunks[1]),
            Tab::Audit => self.render_audit(f, chunks[1]),
            Tab::Journal => self.render_journal(f, chunks[1]),
        }
    }

    fn render_runit(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(area);

        // Service list
        let items: Vec<ListItem> = self.runit_services.iter().enumerate().map(|(i, svc)| {
            let style = if self.selected_runit == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(svc, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Services "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.runit_state);

        // Logs
        let items: Vec<ListItem> = self.runit_logs.iter().enumerate().map(|(i, line)| {
            let style = if self.selected_log == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else if let Some(color) = self.filter.get_highlight_color(line) {
                Style::default().fg(Color::Rgb(color.0, color.1, color.2))
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(line, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Logs (Enter to load, / to filter, c to clear) "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[1], &mut self.runit_log_state);

        // Filter input
        if self.show_filter {
            let filter_area = Rect::new(area.x + 2, area.y + area.height - 3, area.width - 4, 1);
            let paragraph = Paragraph::new(format!("Filter: {}", self.filter_input))
                .block(Block::default().borders(Borders::ALL).title(" Filter "));
            f.render_widget(paragraph, filter_area);
        }
    }

    fn render_dmesg(&self, f: &mut Frame, area: Rect) {
        let logs = self.dmesg_mgr.show_logs(false, None, 200).unwrap_or_default();
        let paragraph = Paragraph::new(logs)
            .block(Block::default().borders(Borders::ALL).title(" Dmesg (Kernel Ring Buffer) "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_audit(&self, f: &mut Frame, area: Rect) {
        let logs = self.audit_mgr.show_logs(200).unwrap_or_default();
        let paragraph = Paragraph::new(logs)
            .block(Block::default().borders(Borders::ALL).title(" Audit Logs "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_journal(&self, f: &mut Frame, area: Rect) {
        let logs = self.journal_mgr.show_logs(None, None, None, None, 200).unwrap_or_default();
        let paragraph = Paragraph::new(logs)
            .block(Block::default().borders(Borders::ALL).title(" Systemd Journal "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 4] {
        [Tab::Runit, Tab::Dmesg, Tab::Audit, Tab::Journal]
    }
}