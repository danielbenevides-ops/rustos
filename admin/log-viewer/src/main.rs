use anyhow::{Context, Result};
use clap::{Parser, Subcommand, Args};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Scrollbar, ScrollbarOrientation, Wrap},
    Frame, Terminal,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::time::interval;
use tracing::{info, warn, error};

#[derive(Parser)]
#[command(name = "log-viewer")]
#[command(about = "Log viewer/journal (runit logs, dmesg, audit)")]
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
    /// View runit service logs
    Runit { service: String, #[arg(short, long, default_value = "100") lines: usize, #[arg(short, long)] follow: bool },
    /// View kernel log (dmesg)
    Dmesg { #[arg(short, long, default_value = "100") lines: usize, #[arg(short, long)] follow: bool, #[arg(short, long)] level: Option<String> },
    /// View audit log
    Audit { #[arg(short, long, default_value = "100") lines: usize, #[arg(short, long)] follow: bool },
    /// View journalctl
    Journal { 
        #[arg(short, long, default_value = "100") lines: usize, 
        #[arg(short, long)] follow: bool,
        #[arg(short, long)] unit: Option<String>,
        #[arg(short, long)] priority: Option<String>,
        #[arg(short, long)] since: Option<String>,
    },
    /// View custom log file
    File { path: PathBuf, #[arg(short, long, default_value = "100") lines: usize, #[arg(short, long)] follow: bool },
    /// List available log sources
    Sources,
    /// Search logs
    Search { query: String, #[arg(short, long)] source: Option<String>, #[arg(short, long)] regex: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LogEntry {
    timestamp: String,
    level: String,
    source: String,
    message: String,
    raw: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LogSource {
    name: String,
    path: PathBuf,
    format: LogFormat,
    enabled: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
enum LogFormat {
    Plain,
    Syslog,
    Journal,
    Runit,
    Dmesg,
    Audit,
}

struct LogViewer {
    sources: Vec<LogSource>,
    current_source: usize,
    entries: VecDeque<LogEntry>,
    filtered_entries: Vec<usize>,
    filter: String,
    filter_regex: Option<Regex>,
    follow: bool,
    scroll: usize,
    max_entries: usize,
    selected: usize,
    list_state: ListState,
    show_help: bool,
    search_mode: bool,
    search_query: String,
    last_update: Instant,
    tx: Option<mpsc::Sender<LogEntry>>,
}

impl LogViewer {
    fn new(config_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&config_dir)?;
        
        let mut viewer = Self {
            sources: Vec::new(),
            current_source: 0,
            entries: VecDeque::with_capacity(10000),
            filtered_entries: Vec::new(),
            filter: String::new(),
            filter_regex: None,
            follow: false,
            scroll: 0,
            max_entries: 10000,
            selected: 0,
            list_state: ListState::default(),
            show_help: false,
            search_mode: false,
            search_query: String::new(),
            last_update: Instant::now(),
            tx: None,
        };
        
        viewer.discover_sources()?;
        viewer.load_initial_logs()?;
        viewer.list_state.select(Some(0));
        Ok(viewer)
    }

    fn discover_sources(&mut self) -> Result<()> {
        // Runit service logs
        let runit_dir = Path::new("/var/log/runit");
        if runit_dir.exists() {
            for entry in fs::read_dir(runit_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    let service = entry.file_name().to_string_lossy().to_string();
                    let log_path = entry.path().join("current");
                    if log_path.exists() {
                        self.sources.push(LogSource {
                            name: format!("runit:{}", service),
                            path: log_path,
                            format: LogFormat::Runit,
                            enabled: true,
                        });
                    }
                }
            }
        }

        // System logs
        let system_logs = [
            ("kernel:dmesg", "/var/log/dmesg", LogFormat::Dmesg),
            ("kernel:kmsg", "/dev/kmsg", LogFormat::Dmesg),
            ("system:messages", "/var/log/messages", LogFormat::Syslog),
            ("system:syslog", "/var/log/syslog", LogFormat::Syslog),
            ("auth:auth", "/var/log/auth.log", LogFormat::Syslog),
            ("audit:audit", "/var/log/audit/audit.log", LogFormat::Audit),
        ];

        for (name, path, format) in system_logs {
            if Path::new(path).exists() {
                self.sources.push(LogSource {
                    name: name.to_string(),
                    path: PathBuf::from(path),
                    format,
                    enabled: true,
                });
            }
        }

        // Journalctl (if available)
        if Command::new("journalctl").arg("--version").output().is_ok() {
            self.sources.push(LogSource {
                name: "journal:system".to_string(),
                path: PathBuf::from("journalctl"),
                format: LogFormat::Journal,
                enabled: true,
            });
        }

        Ok(())
    }

    fn load_initial_logs(&mut self) -> Result<()> {
        if let Some(source) = self.sources.get(self.current_source) {
            self.load_source_logs(source, 100)?;
        }
        Ok(())
    }

    fn load_source_logs(&mut self, source: &LogSource, lines: usize) -> Result<()> {
        self.entries.clear();
        
        match source.format {
            LogFormat::Journal => {
                self.load_journal_logs(source, lines)?;
            }
            LogFormat::Dmesg => {
                self.load_dmesg_logs(source, lines)?;
            }
            _ => {
                self.load_file_logs(source, lines)?;
            }
        }
        
        self.apply_filter();
        Ok(())
    }

    fn load_file_logs(&mut self, source: &LogSource, lines: usize) -> Result<()> {
        let file = fs::File::open(&source.path)?;
        let reader = BufReader::new(file);
        let all_lines: Vec<String> = reader.lines().filter_map(|l| l.ok()).collect();
        
        let start = all_lines.len().saturating_sub(lines);
        for line in &all_lines[start..] {
            let entry = self.parse_log_line(line, &source.name, source.format)?;
            self.entries.push_back(entry);
        }
        
        Ok(())
    }

    fn load_journal_logs(&mut self, source: &LogSource, lines: usize) -> Result<()> {
        let mut cmd = Command::new("journalctl");
        cmd.args(["-n", &lines.to_string(), "-o", "json"]);
        
        let output = cmd.output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        
        for line in stdout.lines() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(line) {
                let entry = LogEntry {
                    timestamp: json["__REALTIME_TIMESTAMP"].as_str().unwrap_or("").to_string(),
                    level: Self::journal_priority_to_level(json["PRIORITY"].as_u64().unwrap_or(6)),
                    source: json["_SYSTEMD_UNIT"].as_str().unwrap_or("journal").to_string(),
                    message: json["MESSAGE"].as_str().unwrap_or("").to_string(),
                    raw: line.to_string(),
                };
                self.entries.push_back(entry);
            }
        }
        Ok(())
    }

    fn journal_priority_to_level(pri: u64) -> String {
        match pri {
            0 => "emerg".to_string(),
            1 => "alert".to_string(),
            2 => "crit".to_string(),
            3 => "err".to_string(),
            4 => "warning".to_string(),
            5 => "notice".to_string(),
            6 => "info".to_string(),
            7 => "debug".to_string(),
            _ => "info".to_string(),
        }
    }

    fn load_dmesg_logs(&mut self, source: &LogSource, lines: usize) -> Result<()> {
        let mut cmd = Command::new("dmesg");
        cmd.args(["-T", "--color=never"]);
        
        let output = cmd.output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let all_lines: Vec<&str> = stdout.lines().collect();
        
        let start = all_lines.len().saturating_sub(lines);
        for line in &all_lines[start..] {
            let entry = self.parse_log_line(line, "dmesg", LogFormat::Dmesg)?;
            self.entries.push_back(entry);
        }
        Ok(())
    }

    fn parse_log_line(&self, line: &str, source: &str, format: LogFormat) -> Result<LogEntry> {
        let (timestamp, level, message) = match format {
            LogFormat::Syslog => {
                // Parse syslog format: "Jan  1 12:00:00 hostname service: message"
                let parts: Vec<&str> = line.splitn(4, ' ').collect();
                if parts.len() >= 4 {
                    let ts = format!("{} {} {}", parts[0], parts[1], parts[2]);
                    let msg = parts[3];
                    let level = if msg.contains("error") || msg.contains("Error") { "error" }
                        else if msg.contains("warn") || msg.contains("Warn") { "warning" }
                        else { "info" };
                    (ts, level.to_string(), msg.to_string())
                } else {
                    (chrono::Local::now().format("%b %d %H:%M:%S").to_string(), "info".to_string(), line.to_string())
                }
            }
            LogFormat::Runit => {
                // Runit logs: "[timestamp] message"
                if let Some(end) = line.find(']') {
                    let ts = line[1..end].to_string();
                    let msg = line[end+1..].trim().to_string();
                    (ts, "info".to_string(), msg)
                } else {
                    (chrono::Local::now().format("%b %d %H:%M:%S").to_string(), "info".to_string(), line.to_string())
                }
            }
            LogFormat::Dmesg => {
                // dmesg -T format: "[    1.234567] message"
                if let Some(end) = line.find(']') {
                    let ts = line[1..end].trim().to_string();
                    let msg = line[end+1..].trim().to_string();
                    (ts, "kernel".to_string(), msg)
                } else {
                    (chrono::Local::now().format("%b %d %H:%M:%S").to_string(), "kernel".to_string(), line.to_string())
                }
            }
            LogFormat::Audit => {
                // audit.log format
                (chrono::Local::now().format("%b %d %H:%M:%S").to_string(), "audit".to_string(), line.to_string())
            }
            _ => {
                (chrono::Local::now().format("%b %d %H:%M:%S").to_string(), "info".to_string(), line.to_string())
            }
        };

        Ok(LogEntry {
            timestamp,
            level,
            source: source.to_string(),
            message,
            raw: line.to_string(),
        })
    }

    fn apply_filter(&mut self) {
        self.filtered_entries.clear();
        
        if self.filter.is_empty() && self.filter_regex.is_none() {
            self.filtered_entries = (0..self.entries.len()).collect();
        } else {
            for (i, entry) in self.entries.iter().enumerate() {
                let matches = if let Some(regex) = &self.filter_regex {
                    regex.is_match(&entry.message) || regex.is_match(&entry.raw)
                } else {
                    entry.message.to_lowercase().contains(&self.filter.to_lowercase())
                        || entry.raw.to_lowercase().contains(&self.filter.to_lowercase())
                        || entry.source.to_lowercase().contains(&self.filter.to_lowercase())
                };
                if matches {
                    self.filtered_entries.push(i);
                }
            }
        }
        
        if self.selected >= self.filtered_entries.len() {
            self.selected = self.filtered_entries.len().saturating_sub(1);
        }
    }

    fn set_filter(&mut self, filter: String, regex: bool) -> Result<()> {
        self.filter = filter;
        self.filter_regex = if regex && !self.filter.is_empty() {
            Some(Regex::new(&self.filter)?)
        } else {
            None
        };
        self.apply_filter();
        Ok(())
    }

    fn switch_source(&mut self, index: usize) -> Result<()> {
        if index < self.sources.len() {
            self.current_source = index;
            self.load_initial_logs()?;
            self.selected = 0;
            self.list_state.select(Some(0));
        }
        Ok(())
    }

    fn follow_logs(&mut self) {
        self.follow = true;
        // Start background tail task
        if let Some(source) = self.sources.get(self.current_source).cloned() {
            let (tx, mut rx) = mpsc::channel(100);
            self.tx = Some(tx);
            
            tokio::spawn(async move {
                let mut last_size = 0;
                let mut file = fs::File::open(&source.path).ok();
                
                loop {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    
                    if let Some(ref mut f) = file {
                        let metadata = fs::metadata(&source.path).ok();
                        if let Some(meta) = metadata {
                            if meta.len() > last_size {
                                let mut reader = BufReader::new(f);
                                reader.seek(SeekFrom::Start(last_size)).ok();
                                let mut new_content = String::new();
                                reader.read_to_string(&mut new_content).ok();
                                
                                for line in new_content.lines() {
                                    let entry = LogEntry {
                                        timestamp: chrono::Local::now().format("%b %d %H:%M:%S").to_string(),
                                        level: "info".to_string(),
                                        source: source.name.clone(),
                                        message: line.to_string(),
                                        raw: line.to_string(),
                                    };
                                    let _ = tx.send(entry).await;
                                }
                                last_size = meta.len();
                            }
                        }
                    }
                }
            });
        }
    }

    fn stop_follow(&mut self) {
        self.follow = false;
        self.tx = None;
    }

    fn handle_new_entries(&mut self) {
        if let Some(mut rx) = self.tx.as_ref().map(|tx| tx.clone()) {
            // This would need to be handled differently in real code
            // For now, we'll poll the receiver in the main loop
        }
    }
}

fn run_tui(mut viewer: LogViewer) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut last_tick = Instant::now();
    let tick_rate = Duration::from_millis(250);

    loop {
        terminal.draw(|f| ui(f, &mut viewer))?;

        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(tick_rate);
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    if viewer.search_mode {
                        match key.code {
                            KeyCode::Esc => {
                                viewer.search_mode = false;
                                viewer.search_query.clear();
                            }
                            KeyCode::Enter => {
                                viewer.set_filter(viewer.search_query.clone(), false)?;
                                viewer.search_mode = false;
                                viewer.search_query.clear();
                            }
                            KeyCode::Backspace => {
                                viewer.search_query.pop();
                            }
                            KeyCode::Char(c) => {
                                viewer.search_query.push(c);
                            }
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => {
                                if viewer.show_help {
                                    viewer.show_help = false;
                                } else if viewer.follow {
                                    viewer.stop_follow();
                                } else {
                                    break;
                                }
                            }
                            KeyCode::Up => {
                                if viewer.selected > 0 {
                                    viewer.selected -= 1;
                                    viewer.list_state.select(Some(viewer.selected));
                                }
                            }
                            KeyCode::Down => {
                                if viewer.selected + 1 < viewer.filtered_entries.len() {
                                    viewer.selected += 1;
                                    viewer.list_state.select(Some(viewer.selected));
                                }
                            }
                            KeyCode::PageUp => {
                                viewer.selected = viewer.selected.saturating_sub(20);
                                viewer.list_state.select(Some(viewer.selected));
                            }
                            KeyCode::PageDown => {
                                viewer.selected = (viewer.selected + 20).min(viewer.filtered_entries.len().saturating_sub(1));
                                viewer.list_state.select(Some(viewer.selected));
                            }
                            KeyCode::Home => {
                                viewer.selected = 0;
                                viewer.list_state.select(Some(0));
                            }
                            KeyCode::End => {
                                viewer.selected = viewer.filtered_entries.len().saturating_sub(1);
                                viewer.list_state.select(Some(viewer.selected));
                            }
                            KeyCode::Left => {
                                if viewer.current_source > 0 {
                                    viewer.switch_source(viewer.current_source - 1)?;
                                }
                            }
                            KeyCode::Right => {
                                if viewer.current_source + 1 < viewer.sources.len() {
                                    viewer.switch_source(viewer.current_source + 1)?;
                                }
                            }
                            KeyCode::Char('f') => {
                                viewer.follow_logs();
                            }
                            KeyCode::Char('F') => {
                                viewer.stop_follow();
                            }
                            KeyCode::Char('/') => {
                                viewer.search_mode = true;
                                viewer.search_query.clear();
                            }
                            KeyCode::Char('c') => {
                                viewer.set_filter(String::new(), false)?;
                            }
                            KeyCode::Char('r') => {
                                viewer.load_initial_logs()?;
                            }
                            KeyCode::Char('h') => {
                                viewer.show_help = !viewer.show_help;
                            }
                            KeyCode::Char('n') => {
                                // Next match (would need search implementation)
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            if viewer.follow {
                viewer.load_initial_logs()?;
            }
            last_tick = Instant::now();
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

fn ui(f: &mut Frame, viewer: &mut LogViewer) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    // Header with source tabs
    let source_tabs: Vec<Span> = viewer.sources.iter().enumerate().map(|(i, s)| {
        let style = if i == viewer.current_source {
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        Span::styled(format!(" {} ", s.name), style)
    }).collect();

    let header = Paragraph::new(Line::from(source_tabs))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL).title("Log Viewer"));
    f.render_widget(header, chunks[0]);

    if viewer.show_help {
        let help_text = vec![
            Line::from(vec![Span::styled("Log Viewer Help", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))]),
            Line::from(""),
            Line::from("Navigation:"),
            Line::from("  ↑/↓         - Scroll up/down"),
            Line::from("  PgUp/PgDn   - Page up/down"),
            Line::from("  Home/End    - Jump to start/end"),
            Line::from("  ←/→         - Switch log source"),
            Line::from(""),
            Line::from("Filtering:"),
            Line::from("  /           - Enter search filter"),
            Line::from("  c           - Clear filter"),
            Line::from(""),
            Line::from("Follow mode:"),
            Line::from("  f           - Follow (tail -f)"),
            Line::from("  F           - Stop following"),
            Line::from(""),
            Line::from("Other:"),
            Line::from("  r           - Reload logs"),
            Line::from("  h           - Toggle help"),
            Line::from("  q/Esc       - Quit / Close help"),
        ];
        
        let help_widget = Paragraph::new(help_text)
            .block(Block::default().borders(Borders::ALL).title("Help"))
            .wrap(Wrap { trim: true });
        
        let area = centered_rect(60, 70, f.area());
        f.render_widget(Clear, area);
        f.render_widget(help_widget, area);
    } else {
        // Log entries
        let items: Vec<ListItem> = viewer.filtered_entries.iter()
            .map(|&idx| {
                if let Some(entry) = viewer.entries.get(idx) {
                    let level_style = match entry.level.as_str() {
                        "emerg" | "alert" | "crit" | "err" | "error" => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                        "warning" | "warn" => Style::default().fg(Color::Yellow),
                        "notice" => Style::default().fg(Color::Cyan),
                        "info" => Style::default().fg(Color::Green),
                        "debug" => Style::default().fg(Color::Gray),
                        _ => Style::default(),
                    };
                    
                    let content = vec![
                        Line::from(vec![
                            Span::styled(&entry.timestamp, Style::default().fg(Color::Gray)),
                            Span::raw(" "),
                            Span::styled(format!("[{}]", entry.level.to_uppercase()), level_style),
                            Span::raw(" "),
                            Span::styled(&entry.source, Style::default().fg(Color::Blue)),
                            Span::raw(": "),
                            Span::raw(&entry.message),
                        ]),
                    ];
                    
                    ListItem::new(content)
                } else {
                    ListItem::new("")
                }
            })
            .collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(format!("Logs ({} entries)", viewer.filtered_entries.len())))
            .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[1], &mut viewer.list_state);

        // Filter status
        let filter_status = if !viewer.filter.is_empty() {
            format!("Filter: {} ({} matches)", viewer.filter, viewer.filtered_entries.len())
        } else if viewer.follow {
            "Following...".to_string()
        } else {
            format!("{} entries", viewer.filtered_entries.len())
        };
        
        let help = if viewer.search_mode {
            format!("Search: {}_ (Enter to apply, Esc to cancel)", viewer.search_query)
        } else {
            "↑/↓ Scroll | PgUp/PgDn Page | Home/End Jump | ←/→ Source | / Search | f Follow | F Stop | c Clear | r Reload | h Help | q Quit"
        };
        
        let footer = Paragraph::new(Line::from(vec![
            Span::styled(filter_status, Style::default().fg(Color::Yellow)),
            Span::raw(" | "),
            Span::styled(help, Style::default().fg(Color::Gray)),
        ]))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
        f.render_widget(footer, chunks[2]);
    }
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

fn run_cli(cli: Cli, viewer: &mut LogViewer) -> Result<()> {
    if let Some(cmd) = cli.command {
        match cmd {
            Commands::Runit { service, lines, follow } => {
                let source_name = format!("runit:{}", service);
                if let Some(idx) = viewer.sources.iter().position(|s| s.name == source_name) {
                    viewer.switch_source(idx)?;
                    viewer.follow = follow;
                    if follow {
                        viewer.follow_logs();
                        // Wait for Ctrl+C
                        std::thread::sleep(Duration::from_secs(3600));
                    } else {
                        for idx in &viewer.filtered_entries {
                            if let Some(entry) = viewer.entries.get(*idx) {
                                println!("{} [{}] {}: {}", entry.timestamp, entry.level.to_uppercase(), entry.source, entry.message);
                            }
                        }
                    }
                } else {
                    anyhow::bail!("Service log not found: {}", service);
                }
            }
            Commands::Dmesg { lines, follow, level } => {
                if let Some(idx) = viewer.sources.iter().position(|s| s.name == "kernel:dmesg") {
                    viewer.switch_source(idx)?;
                    if let Some(lvl) = level {
                        viewer.set_filter(lvl, false)?;
                    }
                    viewer.follow = follow;
                    if follow {
                        viewer.follow_logs();
                        std::thread::sleep(Duration::from_secs(3600));
                    } else {
                        for idx in &viewer.filtered_entries {
                            if let Some(entry) = viewer.entries.get(*idx) {
                                println!("{} [{}] {}", entry.timestamp, entry.level.to_uppercase(), entry.message);
                            }
                        }
                    }
                } else {
                    anyhow::bail!("dmesg log not available");
                }
            }
            Commands::Audit { lines, follow } => {
                if let Some(idx) = viewer.sources.iter().position(|s| s.name == "audit:audit") {
                    viewer.switch_source(idx)?;
                    viewer.follow = follow;
                    if follow {
                        viewer.follow_logs();
                        std::thread::sleep(Duration::from_secs(3600));
                    } else {
                        for idx in &viewer.filtered_entries {
                            if let Some(entry) = viewer.entries.get(*idx) {
                                println!("{} {}", entry.timestamp, entry.message);
                            }
                        }
                    }
                } else {
                    anyhow::bail!("audit log not available");
                }
            }
            Commands::Journal { lines, follow, unit, priority, since } => {
                if let Some(idx) = viewer.sources.iter().position(|s| s.name == "journal:system") {
                    viewer.switch_source(idx)?;
                    if let Some(u) = unit {
                        viewer.set_filter(u, false)?;
                    }
                    viewer.follow = follow;
                    if follow {
                        viewer.follow_logs();
                        std::thread::sleep(Duration::from_secs(3600));
                    } else {
                        for idx in &viewer.filtered_entries {
                            if let Some(entry) = viewer.entries.get(*idx) {
                                println!("{} [{}] {}: {}", entry.timestamp, entry.level.to_uppercase(), entry.source, entry.message);
                            }
                        }
                    }
                } else {
                    anyhow::bail!("journalctl not available");
                }
            }
            Commands::File { path, lines, follow } => {
                // Add temporary source
                viewer.sources.push(LogSource {
                    name: format!("file:{}", path.display()),
                    path,
                    format: LogFormat::Plain,
                    enabled: true,
                });
                viewer.switch_source(viewer.sources.len() - 1)?;
                viewer.follow = follow;
                if follow {
                    viewer.follow_logs();
                    std::thread::sleep(Duration::from_secs(3600));
                } else {
                    for idx in &viewer.filtered_entries {
                        if let Some(entry) = viewer.entries.get(*idx) {
                            println!("{} {}", entry.timestamp, entry.message);
                        }
                    }
                }
            }
            Commands::Sources => {
                for (i, s) in viewer.sources.iter().enumerate() {
                    println!("{}  {}  {}", i, s.name, s.path.display());
                }
            }
            Commands::Search { query, source, regex } => {
                if let Some(s) = source {
                    if let Some(idx) = viewer.sources.iter().position(|src| src.name == s) {
                        viewer.switch_source(idx)?;
                    }
                }
                viewer.set_filter(query, regex)?;
                for idx in &viewer.filtered_entries {
                    if let Some(entry) = viewer.entries.get(*idx) {
                        println!("{} [{}] {}: {}", entry.timestamp, entry.level.to_uppercase(), entry.source, entry.message);
                    }
                }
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

    let config_dir = cli.config_dir.unwrap_or_else(|| PathBuf::from("/etc/rustos/logs"));
    let mut viewer = LogViewer::new(config_dir)?;

    if cli.tui || cli.command.is_none() {
        run_tui(viewer)?;
    } else {
        run_cli(cli, &mut viewer)?;
    }

    Ok(())
}