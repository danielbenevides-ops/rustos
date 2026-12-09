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

use crate::user::UserManager;
use crate::group::GroupManager;
use crate::sudo::SudoManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Users,
    Groups,
    Sudo,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Users => "Users",
            Tab::Groups => "Groups",
            Tab::Sudo => "Sudo",
        }
    }
}

pub async fn run_tui(
    user_mgr: UserManager,
    group_mgr: GroupManager,
    sudo_mgr: SudoManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = UserApp::new(user_mgr, group_mgr, sudo_mgr);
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

struct UserApp {
    user_mgr: UserManager,
    group_mgr: GroupManager,
    sudo_mgr: SudoManager,
    
    current_tab: Tab,
    users: Vec<crate::user::UserInfo>,
    user_state: ListState,
    selected_user: Option<usize>,
    groups: Vec<crate::group::GroupInfo>,
    group_state: ListState,
    selected_group: Option<usize>,
    sudo_rules: Vec<crate::sudo::SudoRule>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl UserApp {
    fn new(user_mgr: UserManager, group_mgr: GroupManager, sudo_mgr: SudoManager) -> Self {
        let mut user_state = ListState::default();
        user_state.select(Some(0));
        let mut group_state = ListState::default();
        group_state.select(Some(0));
        
        Self {
            user_mgr,
            group_mgr,
            sudo_mgr,
            current_tab: Tab::Users,
            users: Vec::new(),
            user_state,
            selected_user: Some(0),
            groups: Vec::new(),
            group_state,
            selected_group: Some(0),
            sudo_rules: Vec::new(),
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
                                        Tab::Users => self.previous_user(),
                                        Tab::Groups => self.previous_group(),
                                        Tab::Sudo => {},
                                    }
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !self.show_details {
                                    match self.current_tab {
                                        Tab::Users => self.next_user(),
                                        Tab::Groups => self.next_group(),
                                        Tab::Sudo => {},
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
            Tab::Users => Tab::Groups,
            Tab::Groups => Tab::Sudo,
            Tab::Sudo => Tab::Users,
        };
        self.show_details = false;
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Users => Tab::Sudo,
            Tab::Groups => Tab::Users,
            Tab::Sudo => Tab::Groups,
        };
        self.show_details = false;
    }

    fn next_user(&mut self) {
        if self.users.is_empty() { return; }
        let i = self.selected_user.unwrap_or(0);
        self.selected_user = Some((i + 1) % self.users.len());
        self.user_state.select(self.selected_user);
    }

    fn previous_user(&mut self) {
        if self.users.is_empty() { return; }
        let i = self.selected_user.unwrap_or(0);
        self.selected_user = Some(if i == 0 { self.users.len() - 1 } else { i - 1 });
        self.user_state.select(self.selected_user);
    }

    fn next_group(&mut self) {
        if self.groups.is_empty() { return; }
        let i = self.selected_group.unwrap_or(0);
        self.selected_group = Some((i + 1) % self.groups.len());
        self.group_state.select(self.selected_group);
    }

    fn previous_group(&mut self) {
        if self.groups.is_empty() { return; }
        let i = self.selected_group.unwrap_or(0);
        self.selected_group = Some(if i == 0 { self.groups.len() - 1 } else { i - 1 });
        self.group_state.select(self.selected_group);
    }

    fn refresh_all(&mut self) {
        if let Ok(users) = self.user_mgr.list_users() {
            self.users = users;
            if self.selected_user.is_none() && !self.users.is_empty() {
                self.selected_user = Some(0);
                self.user_state.select(Some(0));
            }
        }
        
        if let Ok(groups) = self.group_mgr.list_groups() {
            self.groups = groups;
            if self.selected_group.is_none() && !self.groups.is_empty() {
                self.selected_group = Some(0);
                self.group_state.select(Some(0));
            }
        }
        
        if let Ok(rules) = self.sudo_mgr.list_rules() {
            self.sudo_rules = rules;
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
        .block(Block::default().borders(Borders::ALL).title(" User Manager "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Users => self.render_users(f, chunks[1]),
            Tab::Groups => self.render_groups(f, chunks[1]),
            Tab::Sudo => self.render_sudo(f, chunks[1]),
        }
    }

    fn render_users(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(area);

        // User list
        let items: Vec<ListItem> = self.users.iter().enumerate().map(|(i, user)| {
            let style = if self.selected_user == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else if user.locked {
                Style::default().fg(Color::Red)
            } else if user.expired {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };

            let status = if user.locked { "🔒" } else if user.expired { "⏰" } else { "  " };
            
            let content = Line::from(vec![
                Span::styled(format!("{} {:<20} ", status, user.username), style),
                Span::styled(format!("{:<6} {:<6} ", user.uid, user.gid), style),
                Span::styled(&user.home, style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Users "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.user_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_user {
                if let Some(user) = self.users.get(idx) {
                    let text = Text::from(user.detailed());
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

    fn render_groups(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(area);

        // Group list
        let items: Vec<ListItem> = self.groups.iter().enumerate().map(|(i, group)| {
            let style = if self.selected_group == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else if group.system {
                Style::default().fg(Color::Gray)
            } else {
                Style::default()
            };

            let prefix = if group.system { "SYS " } else { "    " };
            
            let content = Line::from(vec![
                Span::styled(format!("{} {:<20} ", prefix, group.name), style),
                Span::styled(format!("{:<6} ", group.gid), style),
                Span::styled(group.members.join(", "), style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Groups "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.group_state);

        // Details or help
        if self.show_details {
            if let Some(idx) = self.selected_group {
                if let Some(group) = self.groups.get(idx) {
                    let text = Text::from(group.detailed());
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

    fn render_sudo(&self, f: &mut Frame, area: Rect) {
        let text = if self.sudo_rules.is_empty() {
            "No sudo rules configured".to_string()
        } else {
            self.sudo_rules.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n")
        };
        
        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title(" Sudo Rules "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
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
  Users  - System users
  Groups - System groups
  Sudo   - Sudo rules

User Status:
  🔒 Locked
  ⏰ Expired
  (empty) Active

Group Status:
  SYS  System group
       Regular group"#;
        
        let paragraph = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title(" Help "))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }
}

impl Tab {
    fn all() -> [Tab; 3] {
        [Tab::Users, Tab::Groups, Tab::Sudo]
    }
}