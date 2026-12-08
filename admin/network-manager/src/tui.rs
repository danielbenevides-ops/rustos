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

use crate::interface::InterfaceManager;
use crate::dhcpcd::DhcpcdManager;
use crate::wifi::WifiManager;
use crate::wireguard::WireGuardManager;
use crate::vlan::VlanManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Interfaces,
    Dhcpcd,
    Wifi,
    Wireguard,
    Vlan,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Interfaces => "Interfaces",
            Tab::Dhcpcd => "DHCP",
            Tab::Wifi => "WiFi",
            Tab::Wireguard => "WireGuard",
            Tab::Vlan => "VLAN",
        }
    }
}

pub async fn run_tui(
    iface_mgr: InterfaceManager,
    dhcpcd_mgr: DhcpcdManager,
    wifi_mgr: WifiManager,
    wg_mgr: WireGuardManager,
    vlan_mgr: VlanManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = NetApp::new(iface_mgr, dhcpcd_mgr, wifi_mgr, wg_mgr, vlan_mgr);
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

struct NetApp {
    iface_mgr: InterfaceManager,
    dhcpcd_mgr: DhcpcdManager,
    wifi_mgr: WifiManager,
    wg_mgr: WireGuardManager,
    vlan_mgr: VlanManager,
    
    current_tab: Tab,
    interfaces: Vec<crate::interface::NetworkInterface>,
    iface_state: ListState,
    selected_iface: Option<usize>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl NetApp {
    fn new(
        iface_mgr: InterfaceManager,
        dhcpcd_mgr: DhcpcdManager,
        wifi_mgr: WifiManager,
        wg_mgr: WireGuardManager,
        vlan_mgr: VlanManager,
    ) -> Self {
        let mut iface_state = ListState::default();
        iface_state.select(Some(0));
        
        Self {
            iface_mgr,
            dhcpcd_mgr,
            wifi_mgr,
            wg_mgr,
            vlan_mgr,
            current_tab: Tab::Interfaces,
            interfaces: Vec::new(),
            iface_state,
            selected_iface: Some(0),
            show_details: false,
            last_refresh: std::time::Instant::now(),
        }
    }

    async fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        let mut refresh_interval = interval(std::time::Duration::from_secs(3));
        
        // Initial load
        self.refresh_all().await;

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
                                    self.previous_iface();
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_details {
                                    self.next_iface();
                                }
                            }
                            KeyCode::Enter => {
                                if !self.show_details {
                                    self.show_details = true;
                                }
                            }
                            KeyCode::Char('r') => {
                                self.refresh_all().await;
                            }
                            KeyCode::Char('u') => {
                                if let Some(idx) = self.selected_iface {
                                    if let Some(iface) = self.interfaces.get(idx) {
                                        let _ = self.iface_mgr.up(&iface.name);
                                        self.refresh_all().await;
                                    }
                                }
                            }
                            KeyCode::Char('d') => {
                                if let Some(idx) = self.selected_iface {
                                    if let Some(iface) = self.interfaces.get(idx) {
                                        let _ = self.iface_mgr.down(&iface.name);
                                        self.refresh_all().await;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }

            if self.last_refresh.elapsed().as_secs() >= 3 {
                self.refresh_all().await;
                self.last_refresh = std::time::Instant::now();
            }

            refresh_interval.tick().await;
        }
    }

    fn next_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Interfaces => Tab::Dhcpcd,
            Tab::Dhcpcd => Tab::Wifi,
            Tab::Wifi => Tab::Wireguard,
            Tab::Wireguard => Tab::Vlan,
            Tab::Vlan => Tab::Interfaces,
        };
        self.show_details = false;
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Interfaces => Tab::Vlan,
            Tab::Dhcpcd => Tab::Interfaces,
            Tab::Wifi => Tab::Dhcpcd,
            Tab::Wireguard => Tab::Wifi,
            Tab::Vlan => Tab::Wireguard,
        };
        self.show_details = false;
    }

    fn next_iface(&mut self) {
        if self.interfaces.is_empty() { return; }
        let i = self.selected_iface.unwrap_or(0);
        self.selected_iface = Some((i + 1) % self.interfaces.len());
        self.iface_state.select(self.selected_iface);
    }

    fn previous_iface(&mut self) {
        if self.interfaces.is_empty() { return; }
        let i = self.selected_iface.unwrap_or(0);
        self.selected_iface = Some(if i == 0 { self.interfaces.len() - 1 } else { i - 1 });
        self.iface_state.select(self.selected_iface);
    }

    async fn refresh_all(&mut self) {
        if let Ok(interfaces) = self.iface_mgr.list_interfaces() {
            self.interfaces = interfaces;
            if self.selected_iface.is_none() && !self.interfaces.is_empty() {
                self.selected_iface = Some(0);
                self.iface_state.select(Some(0));
            }
        }
    }

    fn ui(&mut self, f: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(0)])
            .split(f.area());

        // Tabs
        let tabs = Tabs::new(
            Tab::all().iter().map(|t| t.title()).collect::<Vec<_>>()
        )
        .block(Block::default().borders(Borders::ALL).title(" Network Manager "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Interfaces => self.render_interfaces(f, chunks[1]),
            Tab::Dhcpcd => self.render_dhcpcd(f, chunks[1]),
            Tab::Wifi => self.render_wifi(f, chunks[1]),
            Tab::Wireguard => self.render_wireguard(f, chunks[1]),
            Tab::Vlan => self.render_vlan(f, chunks[1]),
        }
    }

    fn render_interfaces(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(area);

        // Interface list
        let items: Vec<ListItem> = self.interfaces.iter().enumerate().map(|(i, iface)| {
            let style = if self.selected_iface == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else if matches!(iface.state, crate::interface::InterfaceState::Up) {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Red)
            };

            let state_str = match iface.state {
                crate::interface::InterfaceState::Up => "UP",
                crate::interface::InterfaceState::Down => "DOWN",
                _ => "UNKNOWN",
            };

            let ips = iface.ip_addresses.iter()
                .map(|a| format!("{}/{}", a.ip, a.prefix))
                .collect::<Vec<_>>()
                .join(", ");

            let content = Line::from(vec![
                Span::styled(format!("{:<12} ", iface.name), style),
                Span::styled(format!("{:<6} ", state_str), style),
                Span::styled(format!("{:<18} ", iface.mac.as_deref().unwrap_or("-")), style),
                Span::styled(ips, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Interfaces "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.iface_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_iface {
                if let Some(iface) = self.interfaces.get(idx) {
                    let text = Text::from(iface.detailed());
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

    fn render_dhcpcd(&self, f: &mut Frame, area: Rect) {
        let status = self.dhcpcd_mgr.status().unwrap_or_else(|e| format!("Error: {}", e));
        let paragraph = Paragraph::new(status)
            .block(Block::default().borders(Borders::ALL).title(" DHCP Status "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_wifi(&self, f: &mut Frame, area: Rect) {
        let paragraph = Paragraph::new("WiFi Management\n\nPress 's' to scan\nPress 'c' to connect\nPress 'd' to disconnect")
            .block(Block::default().borders(Borders::ALL).title(" WiFi "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_wireguard(&self, f: &mut Frame, area: Rect) {
        let interfaces = self.wg_mgr.list_interfaces().unwrap_or_default();
        let text = if interfaces.is_empty() {
            "No WireGuard interfaces configured".to_string()
        } else {
            interfaces.iter().map(|i| i.detailed()).collect::<Vec<_>>().join("\n\n")
        };
        
        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" WireGuard "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_vlan(&self, f: &mut Frame, area: Rect) {
        let vlans = self.vlan_mgr.list_vlans().unwrap_or_default();
        let text = if vlans.is_empty() {
            "No VLAN interfaces configured".to_string()
        } else {
            vlans.iter().map(|v| v.detailed()).collect::<Vec<_>>().join("\n\n")
        };
        
        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" VLAN "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    fn render_help(&self, f: &mut Frame, area: Rect) {
        let help = r#"Key Bindings:
  Tab / → / l    - Next tab
  Shift+Tab / ← / h - Previous tab
  ↑ / k, ↓ / j   - Navigate interfaces
  Enter          - Show details
  u              - Bring interface up
  d              - Bring interface down
  r              - Refresh
  q / Esc        - Quit / Close panel

Tabs:
  Interfaces  - Network interfaces
  DHCP        - DHCP client status
  WiFi        - Wireless networks
  WireGuard   - VPN tunnels
  VLAN        - Virtual LANs"#;
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 5] {
        [Tab::Interfaces, Tab::Dhcpcd, Tab::Wifi, Tab::Wireguard, Tab::Vlan]
    }
}