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

use crate::nftables_mgr::NftablesManager;
use crate::ruleset::RulesetManager;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Tables,
    Chains,
    Rules,
    Rulesets,
}

impl Tab {
    fn title(&self) -> &'static str {
        match self {
            Tab::Tables => "Tables",
            Tab::Chains => "Chains",
            Tab::Rules => "Rules",
            Tab::Rulesets => "Rulesets",
        }
    }
}

pub async fn run_tui(
    nft_mgr: NftablesManager,
    ruleset_mgr: RulesetManager,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = FwApp::new(nft_mgr, ruleset_mgr);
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

struct FwApp {
    nft_mgr: NftablesManager,
    ruleset_mgr: RulesetManager,
    
    current_tab: Tab,
    tables: Vec<crate::nftables_mgr::NftTable>,
    table_state: ListState,
    selected_table: Option<usize>,
    chains: Vec<crate::nftables_mgr::NftChain>,
    chain_state: ListState,
    selected_chain: Option<usize>,
    rules: Vec<crate::nftables_mgr::NftRule>,
    rulesets: Vec<String>,
    show_details: bool,
    last_refresh: std::time::Instant,
}

impl FwApp {
    fn new(nft_mgr: NftablesManager, ruleset_mgr: RulesetManager) -> Self {
        let mut table_state = ListState::default();
        table_state.select(Some(0));
        let mut chain_state = ListState::default();
        chain_state.select(Some(0));
        
        Self {
            nft_mgr,
            ruleset_mgr,
            current_tab: Tab::Tables,
            tables: Vec::new(),
            table_state,
            selected_table: Some(0),
            chains: Vec::new(),
            chain_state,
            selected_chain: Some(0),
            rules: Vec::new(),
            rulesets: Vec::new(),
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
                                self.load_details();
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
            Tab::Tables => Tab::Chains,
            Tab::Chains => Tab::Rules,
            Tab::Rules => Tab::Rulesets,
            Tab::Rulesets => Tab::Tables,
        };
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Tables => Tab::Rulesets,
            Tab::Chains => Tab::Tables,
            Tab::Rules => Tab::Chains,
            Tab::Rulesets => Tab::Rules,
        };
    }

    fn next_item(&mut self) {
        match self.current_tab {
            Tab::Tables => {
                let items = &self.tables;
                if items.is_empty() { return; }
                let i = self.selected_table.unwrap_or(0);
                self.selected_table = Some((i + 1) % items.len());
                self.table_state.select(self.selected_table);
            }
            Tab::Chains => {
                let items = &self.chains;
                if items.is_empty() { return; }
                let i = self.selected_chain.unwrap_or(0);
                self.selected_chain = Some((i + 1) % items.len());
                self.chain_state.select(self.selected_chain);
            }
            _ => {}
        }
    }

    fn previous_item(&mut self) {
        match self.current_tab {
            Tab::Tables => {
                let items = &self.tables;
                if items.is_empty() { return; }
                let i = self.selected_table.unwrap_or(0);
                self.selected_table = Some(if i == 0 { items.len() - 1 } else { i - 1 });
                self.table_state.select(self.selected_table);
            }
            Tab::Chains => {
                let items = &self.chains;
                if items.is_empty() { return; }
                let i = self.selected_chain.unwrap_or(0);
                self.selected_chain = Some(if i == 0 { items.len() - 1 } else { i - 1 });
                self.chain_state.select(self.selected_chain);
            }
            _ => {}
        }
    }

    fn refresh_all(&mut self) {
        if let Ok(tables) = self.nft_mgr.list_tables() {
            self.tables = tables;
            if self.selected_table.is_none() && !self.tables.is_empty() {
                self.selected_table = Some(0);
                self.table_state.select(Some(0));
            }
        }
        
        if let Ok(rulesets) = self.ruleset_mgr.list_rulesets() {
            self.rulesets = rulesets;
        }
    }

    fn load_details(&mut self) {
        match self.current_tab {
            Tab::Tables => {
                if let Some(idx) = self.selected_table {
                    if let Some(table) = self.tables.get(idx) {
                        if let Ok(chains) = self.nft_mgr.list_chains(&table.family, &table.name) {
                            self.chains = chains;
                            self.selected_chain = Some(0);
                            self.chain_state.select(Some(0));
                        }
                    }
                }
            }
            Tab::Chains => {
                if let Some(idx) = self.selected_chain {
                    if let Some(chain) = self.chains.get(idx) {
                        if let Ok(rules) = self.nft_mgr.list_rules(&chain.family, &chain.table, &chain.name) {
                            self.rules = rules;
                        }
                    }
                }
            }
            _ => {}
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
        .block(Block::default().borders(Borders::ALL).title(" Firewall Manager "))
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .select(self.current_tab as usize);
        f.render_widget(tabs, chunks[0]);

        // Content
        match self.current_tab {
            Tab::Tables => self.render_tables(f, chunks[1]),
            Tab::Chains => self.render_chains(f, chunks[1]),
            Tab::Rules => self.render_rules(f, chunks[1]),
            Tab::Rulesets => self.render_rulesets(f, chunks[1]),
        }
    }

    fn render_tables(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        // Tables list
        let items: Vec<ListItem> = self.tables.iter().enumerate().map(|(i, table)| {
            let style = if self.selected_table == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(format!("{} {}", table.family, table.name), style),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Tables "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.table_state);

        // Chains for selected table
        if let Some(idx) = self.selected_table {
            if let Some(table) = self.tables.get(idx) {
                let items: Vec<ListItem> = self.chains.iter().enumerate().map(|(i, chain)| {
                    let style = if self.selected_chain == Some(i) {
                        Style::default().bg(Color::Blue).fg(Color::White)
                    } else {
                        Style::default()
                    };

                    let content = Line::from(vec![
                        Span::styled(&chain.name, style),
                        Span::styled(format!(" ({}) ", chain.type_), style.fg(Color::Gray)),
                        Span::styled(&chain.policy, style.fg(Color::Green)),
                    ]);
                    
                    ListItem::new(content)
                }).collect();

                let list = List::new(items)
                    .block(Block::default().borders(Borders::ALL).title(format!(" Chains in {} {} ", table.family, table.name)))
                    .highlight_style(Style::default().add_modifier(Modifier::BOLD))
                    .highlight_symbol("► ");

                f.render_stateful_widget(list, chunks[1], &mut self.chain_state);
            }
        }
    }

    fn render_chains(&self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        // Chains list
        let items: Vec<ListItem> = self.chains.iter().enumerate().map(|(i, chain)| {
            let style = if self.selected_chain == Some(i) {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };

            let content = Line::from(vec![
                Span::styled(&chain.name, style),
                Span::styled(format!(" ({}) ", chain.type_), style.fg(Color::Gray)),
                Span::styled(format!("hook:{} ", chain.hook.as_deref().unwrap_or("-")), style.fg(Color::Cyan)),
                Span::styled(&chain.policy, style.fg(Color::Green)),
            ]);
            
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Chains "))
            .highlight_style(Style::default().add_modifier(Modifier::BOLD))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[0], &mut self.chain_state);

        // Rules for selected chain
        if let Some(idx) = self.selected_chain {
            if let Some(chain) = self.chains.get(idx) {
                let items: Vec<ListItem> = self.rules.iter().map(|rule| {
                    let content = Line::from(vec![
                        Span::styled(format!("handle {} ", rule.handle), Style::default().fg(Color::Gray)),
                        Span::styled(&rule.expression, Style::default()),
                    ]);
                    ListItem::new(content)
                }).collect();

                let list = List::new(items)
                    .block(Block::default().borders(Borders::ALL).title(format!(" Rules in {} ", chain.name)))
                    .highlight_style(Style::default().add_modifier(Modifier::BOLD));
                
                let mut state = ListState::default();
                f.render_stateful_widget(list, chunks[1], &mut state);
            }
        }
    }

    fn render_rules(&self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self.rules.iter().map(|rule| {
            let content = Line::from(vec![
                Span::styled(format!("handle {} ", rule.handle), Style::default().fg(Color::Gray)),
                Span::styled(&rule.expression, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Rules "));
        f.render_widget(list, area);
    }

    fn render_rulesets(&self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self.rulesets.iter().map(|rs| {
            let content = Line::from(vec![
                Span::styled(rs, Style::default()),
            ]);
            ListItem::new(content)
        }).collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Saved Rulesets "));
        f.render_widget(list, area);
    }
}

impl Tab {
    fn all() -> [Tab; 4] {
        [Tab::Tables, Tab::Chains, Tab::Rules, Tab::Rulesets]
    }
}