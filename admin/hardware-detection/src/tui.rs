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

use crate::pci::PciManager;
use crate::usb::UsbManager;
use crate::sensors::SensorsManager;
use crate::cpu::CpuManager;
use crate::memory::MemoryManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Pci,
    Usb,
    Sensors,
    Cpu,
    Memory,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Pci => "PCI",
            Tab::Usb => "USB",
            Tab::Sensors => "Sensors",
            Tab::Cpu => "CPU",
            Tab::Memory => "Memory",
        }
    }
}

pub async fn run_tui(
    pci_mgr: PciManager,
    usb_mgr: UsbManager,
    sensors_mgr: SensorsManager,
    cpu_mgr: CpuManager,
    memory_mgr: MemoryManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = HwApp::new(pci_mgr, usb_mgr, sensors_mgr, cpu_mgr, memory_mgr);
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

struct HwApp {
    pci_mgr: PciManager,
    usb_mgr: UsbManager,
    sensors_mgr: SensorsManager,
    cpu_mgr: CpuManager,
    memory_mgr: MemoryManager,
    
    current_tab: Tab,
    pci_devices: Vec<crate::pci::PciDevice>,
    pci_state: ListState,
    selected_pci: Option<usize>,
    usb_devices: Vec<crate::usb::UsbDevice>,
    usb_state: ListState,
    selected_usb: Option<usize>,
    sensor_chips: Vec<crate::sensors::SensorChip>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl HwApp {
    fn new(
        pci_mgr: PciManager,
        usb_mgr: UsbManager,
        sensors_mgr: SensorsManager,
        cpu_mgr: CpuManager,
        memory_mgr: MemoryManager,
    ) -> Self {
        let mut pci_state = ListState::default();
        pci_state.select(Some(0));
        let mut usb_state = ListState::default();
        usb_state.select(Some(0));
        
        Self {
            pci_mgr,
            usb_mgr,
            sensors_mgr,
            cpu_mgr,
            memory_mgr,
            current_tab: Tab::Pci,
            pci_devices: Vec::new(),
            pci_state,
            selected_pci: Some(0),
            usb_devices: Vec::new(),
            usb_state,
            selected_usb: Some(0),
            sensor_chips: Vec::new(),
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
                                    match self.current_tab {
                                        Tab::Pci => self.previous_pci(),
                                        Tab::Usb => self.previous_usb(),
                                        Tab::Sensors => {},
                                        Tab::Cpu => {},
                                        Tab::Memory => {},
                                    }
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_details {
                                    match self.current_tab {
                                        Tab::Pci => self.next_pci(),
                                        Tab::Usb => self.next_usb(),
                                        Tab::Sensors => {},
                                        Tab::Cpu => {},
                                        Tab::Memory => {},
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
            Tab::Pci => Tab::Usb,
            Tab::Usb => Tab::Sensors,
            Tab::Sensors => Tab::Cpu,
            Tab::Cpu => Tab::Memory,
            Tab::Memory => Tab::Pci,
        };
        self.show_details = false;
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Pci => Tab::Memory,
            Tab::Usb => Tab::Pci,
            Tab::Sensors => Tab::Usb,
            Tab::Cpu => Tab::Sensors,
            Tab::Memory => Tab::Cpu,
        };
        self.show_details = false;
    }

    fn next_pci(&mut self) {
        if self.pci_devices.is_empty() { return; }
        let i = self.selected_pci.unwrap_or(0);
        self.selected_pci = Some((i + 1) % self.pci_devices.len());
        self.pci_state.select(self.selected_pci);
    }

    fn previous_pci(&mut self) {
        if self.pci_devices.is_empty() { return; }
        let i = self.selected_pci.unwrap_or(0);
        self.selected_pci = Some(if i == 0 { self.pci_devices.len() - 1 } else { i - 1 });
        self.pci_state.select(self.selected_pci);
    }

    fn next_usb(&mut self) {
        if self.usb_devices.is_empty() { return; }
        let i = self.selected_usb.unwrap_or(0);
        self.selected_usb = Some((i + 1) % self.usb_devices.len());
        self.usb_state.select(self.selected_usb);
    }

    fn previous_usb(&mut self) {
        if self.usb_devices.is_empty() { return; }
        let i = self.selected_usb.unwrap_or(0);
        self.selected_usb = Some(if i == 0 { self.usb_devices.len() - 1 } else { i - 1 });
        self.usb_state.select(self.selected_usb);
    }

    fn refresh_all(&mut self) {
        if let Ok(devices) = self.pci_mgr.list_devices() {
            self.pci_devices = devices;
            if self.selected_pci.is_none() && !self.pci_devices.is_empty() {
                self.selected_pci = Some(0);
                self.pci_state.select(Some(0));
            }
        }
        
        if let Ok(devices) = self.usb_mgr.list_devices() {
            self.usb_devices = devices;
            if self.selected_usb.is_none() && !self.usb_devices.is_empty() {
                self.selected_usb = Some(0);
                self.usb_state.select(Some(0));
            }
        }
        
        if let Ok(chips) = self.sensors_mgr.list_sensors() {
            self.sensor_chips = chips;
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
        .block(Block::default().borders(Borders::ALL).title(" Hardware Detection "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Pci => self.render_pci(f, chunks[1]),
            Tab::Usb => self.render_usb(f, chunks[1]),
            Tab::Sensors => self.render_sensors(f, chunks[1]),
            Tab::Cpu => self.render_cpu(f, chunks[1]),
            Tab::Memory => self.render_memory(f, chunks[1]),
        }
    }

    fn render_pci(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // PCI devices list
        let items: Vec<ListItem> = self.pci_devices.iter().enumerate().map(|(i, dev)| {
            let style = if self.selected_pci == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(format!("{:<10} ", dev.slot), style),
                Span::styled(format!("[{}:{}] ", dev.vendor, dev.device), style),
                Span::styled(format!("[{}:{}] ", dev.subsystem_vendor, dev.subsystem_device), style),
                Span::styled(&dev.driver, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" PCI Devices "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.pci_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_pci {
                if let Some(dev) = self.pci_devices.get(idx) {
                    let text = Text::from(dev.detailed());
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

    fn render_usb(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // USB devices list
        let items: Vec<ListItem> = self.usb_devices.iter().enumerate().map(|(i, dev)| {
            let style = if self.selected_usb == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(format!("{}:{} ", dev.bus, dev.device), style),
                Span::styled(format!("{:<40} ", dev.product), style),
                Span::styled(format!("{:<15} ", dev.class), style),
                Span::styled(&dev.speed, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" USB Devices "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.usb_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_usb {
                if let Some(dev) = self.usb_devices.get(idx) {
                    let text = Text::from(dev.detailed());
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

    fn render_sensors(&self, f: &mut Frame, area: Rect) {
        let mut text = String::new();
        
        for chip in &self.sensor_chips {
            text.push_str(&format!("{}:\n", chip.name));
            if !chip.adapter.is_empty() {
                text.push_str(&format!("  Adapter: {}\n", chip.adapter));
            }
            for sensor in &chip.sensors {
                let alarm = if sensor.alarm { " ALARM!" } else { "" };
                text.push_str(&format!("  {:<30} {:>8.2} {}{}\n", sensor.label, sensor.value, sensor.unit, alarm));
            }
            text.push_str("\n");
        }

        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" Sensors "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_cpu(&self, f: &mut Frame, area: Rect) {
        let info = self.cpu_mgr.get_info().unwrap_or_else(|_| "Failed to get CPU info".to_string());
        let paragraph = Paragraph::new(info)
            .block(Block::default().borders(Borders::ALL).title(" CPU Information "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_memory(&self, f: &mut Frame, area: Rect) {
        let info = self.memory_mgr.get_info().unwrap_or_else(|_| "Failed to get memory info".to_string());
        let paragraph = Paragraph::new(info)
            .block(Block::default().borders(Borders::ALL).title(" Memory Information "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_help(&self, f: &mut Frame, area: Rect) {
        let help = match self.current_tab {
            Tab::Pci => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate devices
  Enter          - Show details
  r              - Refresh
  q / Esc        - Quit / Close panel"#,
            Tab::Usb => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate devices
  Enter          - Show details
  r              - Refresh
  q / Esc        - Quit / Close panel"#,
            Tab::Sensors => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  r              - Refresh
  q / Esc        - Quit / Close panel

Watch sensors from CLI:
  hwd sensors watch"#,
            Tab::Cpu => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  r              - Refresh
  q / Esc        - Quit / Close panel"#,
            Tab::Memory => r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  r              - Refresh
  q / Esc        - Quit / Close panel"#,
        };
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 5] {
        [Tab::Pci, Tab::Usb, Tab::Sensors, Tab::Cpu, Tab::Memory]
    }
}