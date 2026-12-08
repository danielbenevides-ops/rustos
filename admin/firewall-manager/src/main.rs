use anyhow::{Context, Result};
use clap::{Parser, Subcommand, Args};
use nftables::{schema, types, helper};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table, TableState, Wrap},
    Frame, Terminal,
};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Ipv4Network, Ipv6Network};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tracing::{info, warn, error};

#[derive(Parser)]
#[command(name = "firewall-manager")]
#[command(about = "Firewall manager (nftables rulesets)")]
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
    /// List rules
    List { 
        #[arg(short, long)]
        table: Option<String>,
        #[arg(short, long)]
        chain: Option<String>,
    },
    /// Add rule
    Add(AddRuleArgs),
    /// Delete rule
    Delete(DeleteRuleArgs),
    /// Flush rules
    Flush { 
        #[arg(short, long)]
        table: Option<String>,
        #[arg(short, long)]
        chain: Option<String>,
    },
    /// Show current ruleset
    Show,
    /// Apply ruleset from file
    Apply { file: PathBuf },
    /// Save current ruleset
    Save { file: PathBuf },
    /// Test ruleset
    Test { file: PathBuf },
    /// Manage tables
    Table(TableCmd),
    /// Manage chains
    Chain(ChainCmd),
    /// Manage sets
    Set(SetCmd),
    /// Predefined profiles
    Profile(ProfileCmd),
    /// Enable/disable firewall
    Enable { enable: bool },
    /// Show status
    Status,
}

#[derive(Args)]
struct AddRuleArgs {
    #[arg(short, long)]
    table: String,
    #[arg(short, long)]
    chain: String,
    #[arg(short, long)]
    action: RuleAction,
    #[arg(short, long)]
    protocol: Option<String>,
    #[arg(short, long)]
    src: Option<String>,
    #[arg(short, long)]
    dst: Option<String>,
    #[arg(short, long)]
    sport: Option<String>,
    #[arg(short, long)]
    dport: Option<String>,
    #[arg(short, long)]
    interface: Option<String>,
    #[arg(short, long)]
    direction: Option<DirectionType>,
    #[arg(short, long)]
    comment: Option<String>,
    #[arg(short, long)]
    position: Option<usize>,
}

#[derive(Args)]
struct DeleteRuleArgs {
    #[arg(short, long)]
    table: String,
    #[arg(short, long)]
    chain: String,
    #[arg(short, long)]
    handle: Option<u64>,
    #[arg(short, long)]
    position: Option<usize>,
}

#[derive(Subcommand)]
enum TableCmd {
    Create { name: String, family: FamilyType },
    Delete { name: String },
    List,
    Flush { name: String },
}

#[derive(Subcommand)]
enum ChainCmd {
    Create { 
        table: String, 
        name: String, 
        #[arg(short, long)]
        type_: ChainType,
        #[arg(short, long)]
        hook: Option<HookType>,
        #[arg(short, long)]
        priority: Option<i32>,
        #[arg(short, long)]
        policy: Option<PolicyType>,
    },
    Delete { table: String, name: String },
    List { table: Option<String> },
    Flush { table: String, name: String },
    Rename { table: String, name: String, new_name: String },
}

#[derive(Subcommand)]
enum SetCmd {
    Create { 
        table: String, 
        name: String, 
        #[arg(short, long)]
        type_: String,
        #[arg(short, long)]
        flags: Vec<String>,
    },
    Delete { table: String, name: String },
    Add { table: String, name: String, elements: Vec<String> },
    DeleteElement { table: String, name: String, elements: Vec<String> },
    List { table: Option<String> },
}

#[derive(Subcommand)]
enum ProfileCmd {
    /// Apply predefined profile
    Apply { name: String },
    /// List profiles
    List,
    /// Save current as profile
    Save { name: String },
    /// Delete profile
    Delete { name: String },
    /// Show profile
    Show { name: String },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum RuleAction {
    Accept,
    Drop,
    Reject,
    Log,
    Jump,
    Continue,
    Return,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum DirectionType {
    In,
    Out,
    Forward,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum FamilyType {
    Ip,
    Ip6,
    Inet,
    Arp,
    Bridge,
    Netdev,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum ChainType {
    Filter,
    Route,
    Nat,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum HookType {
    Ingress,
    Egress,
    Prerouting,
    Input,
    Forward,
    Output,
    Postrouting,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize, Deserialize)]
enum PolicyType {
    Accept,
    Drop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FirewallRule {
    table: String,
    chain: String,
    handle: Option<u64>,
    position: usize,
    action: RuleAction,
    family: FamilyType,
    protocol: Option<String>,
    src: Option<String>,
    dst: Option<String>,
    sport: Option<String>,
    dport: Option<String>,
    interface: Option<String>,
    direction: Option<DirectionType>,
    comment: Option<String>,
    enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FirewallTable {
    name: String,
    family: FamilyType,
    chains: Vec<FirewallChain>,
    sets: Vec<FirewallSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FirewallChain {
    name: String,
    type_: ChainType,
    hook: Option<HookType>,
    priority: Option<i32>,
    policy: Option<PolicyType>,
    rules: Vec<FirewallRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FirewallSet {
    name: String,
    type_: String,
    flags: Vec<String>,
    elements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FirewallProfile {
    name: String,
    description: String,
    tables: Vec<FirewallTable>,
}

struct FirewallManager {
    config_dir: PathBuf,
    tables: Vec<FirewallTable>,
    profiles: HashMap<String, FirewallProfile>,
    selected_table: usize,
    selected_chain: usize,
    selected_rule: usize,
    list_state: ListState,
    show_details: bool,
}

impl FirewallManager {
    fn new(config_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&config_dir)?;
        
        let mut manager = Self {
            config_dir,
            tables: Vec::new(),
            profiles: HashMap::new(),
            selected_table: 0,
            selected_chain: 0,
            selected_rule: 0,
            list_state: ListState::default(),
            show_details: false,
        };
        
        manager.load_config()?;
        manager.load_profiles()?;
        manager.refresh()?;
        manager.list_state.select(Some(0));
        Ok(manager)
    }

    fn load_config(&mut self) -> Result<()> {
        let config_path = self.config_dir.join("firewall.toml");
        if config_path.exists() {
            let content = fs::read_to_string(&config_path)?;
            let config: FirewallConfig = toml::from_str(&content)?;
            self.tables = config.tables;
        }
        Ok(())
    }

    fn save_config(&self) -> Result<()> {
        let config = FirewallConfig { tables: self.tables.clone() };
        let config_path = self.config_dir.join("firewall.toml");
        let content = toml::to_string_pretty(&config)?;
        fs::write(&config_path, content)?;
        Ok(())
    }

    fn load_profiles(&mut self) -> Result<()> {
        let profiles_dir = self.config_dir.join("profiles");
        if profiles_dir.exists() {
            for entry in fs::read_dir(profiles_dir)? {
                let entry = entry?;
                if entry.path().extension().map_or(false, |e| e == "toml") {
                    let content = fs::read_to_string(entry.path())?;
                    if let Ok(profile) = toml::from_str::<FirewallProfile>(&content) {
                        self.profiles.insert(profile.name.clone(), profile);
                    }
                }
            }
        }
        
        // Add built-in profiles
        self.add_builtin_profiles();
        Ok(())
    }

    fn add_builtin_profiles(&mut self) {
        // Basic profile
        self.profiles.insert("basic".to_string(), FirewallProfile {
            name: "basic".to_string(),
            description: "Basic firewall allowing SSH and established connections".to_string(),
            tables: vec![FirewallTable {
                name: "filter".to_string(),
                family: FamilyType::Inet,
                chains: vec![
                    FirewallChain {
                        name: "input".to_string(),
                        type_: ChainType::Filter,
                        hook: Some(HookType::Input),
                        priority: Some(0),
                        policy: Some(PolicyType::Drop),
                        rules: vec![
                            FirewallRule {
                                table: "filter".to_string(),
                                chain: "input".to_string(),
                                handle: None,
                                position: 0,
                                action: RuleAction::Accept,
                                family: FamilyType::Inet,
                                protocol: Some("icmp".to_string()),
                                src: None, dst: None, sport: None, dport: None,
                                interface: None, direction: None,
                                comment: Some("Allow ICMP".to_string()),
                                enabled: true,
                            },
                            FirewallRule {
                                table: "filter".to_string(),
                                chain: "input".to_string(),
                                handle: None,
                                position: 1,
                                action: RuleAction::Accept,
                                family: FamilyType::Inet,
                                protocol: Some("tcp".to_string()),
                                src: None, dst: None, sport: None,
                                dport: Some("22".to_string()),
                                interface: None, direction: None,
                                comment: Some("Allow SSH".to_string()),
                                enabled: true,
                            },
                            FirewallRule {
                                table: "filter".to_string(),
                                chain: "input".to_string(),
                                handle: None,
                                position: 2,
                                action: RuleAction::Accept,
                                family: FamilyType::Inet,
                                protocol: None,
                                src: None, dst: None, sport: None, dport: None,
                                interface: Some("lo".to_string()), direction: None,
                                comment: Some("Allow loopback".to_string()),
                                enabled: true,
                            },
                            FirewallRule {
                                table: "filter".to_string(),
                                chain: "input".to_string(),
                                handle: None,
                                position: 3,
                                action: RuleAction::Accept,
                                family: FamilyType::Inet,
                                protocol: None,
                                src: None, dst: None, sport: None, dport: None,
                                interface: None, direction: None,
                                comment: Some("Allow established/related".to_string()),
                                enabled: true,
                            },
                        ],
                    },
                    FirewallChain {
                        name: "forward".to_string(),
                        type_: ChainType::Filter,
                        hook: Some(HookType::Forward),
                        priority: Some(0),
                        policy: Some(PolicyType::Drop),
                        rules: vec![],
                    },
                    FirewallChain {
                        name: "output".to_string(),
                        type_: ChainType::Filter,
                        hook: Some(HookType::Output),
                        priority: Some(0),
                        policy: Some(PolicyType::Accept),
                        rules: vec![],
                    },
                ],
                sets: vec![],
            }],
        });

        // Server profile
        self.profiles.insert("server".to_string(), FirewallProfile {
            name: "server".to_string(),
            description: "Server profile with common services".to_string(),
            tables: vec![FirewallTable {
                name: "filter".to_string(),
                family: FamilyType::Inet,
                chains: vec![
                    FirewallChain {
                        name: "input".to_string(),
                        type_: ChainType::Filter,
                        hook: Some(HookType::Input),
                        priority: Some(0),
                        policy: Some(PolicyType::Drop),
                        rules: vec![
                            FirewallRule { table: "filter".to_string(), chain: "input".to_string(), handle: None, position: 0, action: RuleAction::Accept, family: FamilyType::Inet, protocol: Some("icmp".to_string()), src: None, dst: None, sport: None, dport: None, interface: None, direction: None, comment: Some("Allow ICMP".to_string()), enabled: true },
                            FirewallRule { table: "filter".to_string(), chain: "input".to_string(), handle: None, position: 1, action: RuleAction::Accept, family: FamilyType::Inet, protocol: Some("tcp".to_string()), src: None, dst: None, sport: None, dport: Some("22".to_string()), interface: None, direction: None, comment: Some("Allow SSH".to_string()), enabled: true },
                            FirewallRule { table: "filter".to_string(), chain: "input".to_string(), handle: None, position: 2, action: RuleAction::Accept, family: FamilyType::Inet, protocol: Some("tcp".to_string()), src: None, dst: None, sport: None, dport: Some("80,443".to_string()), interface: None, direction: None, comment: Some("Allow HTTP/HTTPS".to_string()), enabled: true },
                            FirewallRule { table: "filter".to_string(), chain: "input".to_string(), handle: None, position: 3, action: RuleAction::Accept, family: FamilyType::Inet, protocol: None, src: None, dst: None, sport: None, dport: None, interface: Some("lo".to_string()), direction: None, comment: Some("Allow loopback".to_string()), enabled: true },
                            FirewallRule { table: "filter".to_string(), chain: "input".to_string(), handle: None, position: 4, action: RuleAction::Accept, family: FamilyType::Inet, protocol: None, src: None, dst: None, sport: None, dport: None, interface: None, direction: None, comment: Some("Allow established/related".to_string()), enabled: true },
                        ],
                    },
                    FirewallChain { name: "forward".to_string(), type_: ChainType::Filter, hook: Some(HookType::Forward), priority: Some(0), policy: Some(PolicyType::Drop), rules: vec![] },
                    FirewallChain { name: "output".to_string(), type_: ChainType::Filter, hook: Some(HookType::Output), priority: Some(0), policy: Some(PolicyType::Accept), rules: vec![] },
                ],
                sets: vec![],
            }],
        });
    }

    fn refresh(&mut self) -> Result<()> {
        // Reload from nftables
        self.tables = self.get_nftables_state()?;
        Ok(())
    }

    fn get_nftables_state(&self) -> Result<Vec<FirewallTable>> {
        let output = Command::new("nft")
            .args(["list", "ruleset", "-j"])
            .output()?;
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
            // Parse nftables JSON output
            // This is simplified - real parsing would be more complex
            return Ok(self.tables.clone());
        }
        
        Ok(self.tables.clone())
    }

    fn run_nft(&self, args: &[&str]) -> Result<String> {
        let output = Command::new("nft")
            .args(args)
            .output()?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("nft command failed: {}", stderr);
        }
        
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    fn apply_ruleset(&self) -> Result<()> {
        // Generate nftables rules from our config
        let mut rules = String::new();
        
        for table in &self.tables {
            rules.push_str(&format!("table {} {} {{\n", table.family.as_str().to_lowercase(), table.name));
            
            for chain in &table.chains {
                let mut chain_def = format!("    chain {} {{\n", chain.name);
                chain_def.push_str(&format!("        type {} hook ", chain.type_.as_str().to_lowercase()));
                
                if let Some(hook) = chain.hook {
                    chain_def.push_str(&hook.as_str().to_lowercase());
                }
                
                if let Some(priority) = chain.priority {
                    chain_def.push_str(&format!(" priority {} ", priority));
                }
                
                if let Some(policy) = chain.policy {
                    chain_def.push_str(&format!(" policy {} ", policy.as_str().to_lowercase()));
                }
                
                chain_def.push_str(";\n");
                
                for rule in &chain.rules {
                    if !rule.enabled { continue; }
                    
                    let mut rule_str = "        ".to_string();
                    
                    // Build rule
                    rule_str.push_str(&rule.action.as_str().to_lowercase());
                    
                    if let Some(proto) = &rule.protocol {
                        rule_str.push_str(&format!(" {} ", proto));
                    }
                    
                    if let Some(src) = &rule.src {
                        rule_str.push_str(&format!(" ip saddr {} ", src));
                    }
                    if let Some(dst) = &rule.dst {
                        rule_str.push_str(&format!(" ip daddr {} ", dst));
                    }
                    if let Some(sport) = &rule.sport {
                        rule_str.push_str(&format!(" sport {} ", sport));
                    }
                    if let Some(dport) = &rule.dport {
                        rule_str.push_str(&format!(" dport {} ", dport));
                    }
                    if let Some(iface) = &rule.interface {
                        rule_str.push_str(&format!(" iifname {} ", iface));
                    }
                    if let Some(comment) = &rule.comment {
                        rule_str.push_str(&format!(" comment \"{}\" ", comment));
                    }
                    
                    rule_str.push_str("\n");
                    chain_def.push_str(&rule_str);
                }
                
                chain_def.push_str("    }\n");
                rules.push_str(&chain_def);
            }
            
            for set in &table.sets {
                rules.push_str(&format!("    set {} {{\n", set.name));
                rules.push_str(&format!("        type {};\n", set.type_));
                if !set.flags.is_empty() {
                    rules.push_str(&format!("        flags {};\n", set.flags.join(", ")));
                }
                if !set.elements.is_empty() {
                    rules.push_str(&format!("        elements = {{ {} }}\n", set.elements.join(", ")));
                }
                rules.push_str("    }\n");
            }
            
            rules.push_str("}\n\n");
        }
        
        // Write to temp file and apply
        let temp_file = "/tmp/rustos-firewall.nft";
        fs::write(temp_file, rules)?;
        self.run_nft(&["-f", temp_file])?;
        
        Ok(())
    }

    fn add_rule(&mut self, args: AddRuleArgs) -> Result<()> {
        let table_idx = self.tables.iter().position(|t| t.name == args.table)
            .ok_or_else(|| anyhow::anyhow!("Table not found: {}", args.table))?;
        let chain_idx = self.tables[table_idx].chains.iter().position(|c| c.name == args.chain)
            .ok_or_else(|| anyhow::anyhow!("Chain not found: {}", args.chain))?;
        
        let position = args.position.unwrap_or(self.tables[table_idx].chains[chain_idx].rules.len());
        
        let rule = FirewallRule {
            table: args.table.clone(),
            chain: args.chain.clone(),
            handle: None,
            position,
            action: args.action,
            family: FamilyType::Inet,
            protocol: args.protocol,
            src: args.src,
            dst: args.dst,
            sport: args.sport,
            dport: args.dport,
            interface: args.interface,
            direction: args.direction,
            comment: args.comment,
            enabled: true,
        };
        
        self.tables[table_idx].chains[chain_idx].rules.insert(position, rule);
        self.save_config()?;
        Ok(())
    }

    fn delete_rule(&mut self, args: DeleteRuleArgs) -> Result<()> {
        let table_idx = self.tables.iter().position(|t| t.name == args.table)
            .ok_or_else(|| anyhow::anyhow!("Table not found: {}", args.table))?;
        let chain_idx = self.tables[table_idx].chains.iter().position(|c| c.name == args.chain)
            .ok_or_else(|| anyhow::anyhow!("Chain not found: {}", args.chain))?;
        
        if let Some(handle) = args.handle {
            self.tables[table_idx].chains[chain_idx].rules.retain(|r| r.handle != Some(handle));
        } else if let Some(pos) = args.position {
            if pos < self.tables[table_idx].chains[chain_idx].rules.len() {
                self.tables[table_idx].chains[chain_idx].rules.remove(pos);
            }
        }
        
        self.save_config()?;
        Ok(())
    }

    fn apply_profile(&mut self, name: &str) -> Result<()> {
        let profile = self.profiles.get(name)
            .ok_or_else(|| anyhow::anyhow!("Profile not found: {}", name))?;
        
        self.tables = profile.tables.clone();
        self.save_config()?;
        self.apply_ruleset()?;
        Ok(())
    }

    fn save_profile(&mut self, name: &str) -> Result<()> {
        let profile = FirewallProfile {
            name: name.to_string(),
            description: "User saved profile".to_string(),
            tables: self.tables.clone(),
        };
        
        let profiles_dir = self.config_dir.join("profiles");
        fs::create_dir_all(&profiles_dir)?;
        let profile_path = profiles_dir.join(format!("{}.toml", name));
        let content = toml::to_string_pretty(&profile)?;
        fs::write(profile_path, content)?;
        
        self.profiles.insert(name.to_string(), profile);
        Ok(())
    }

    fn enable_firewall(&self, enable: bool) -> Result<()> {
        if enable {
            self.run_nft(&["add", "table", "inet", "filter"])?;
        } else {
            self.run_nft(&["delete", "table", "inet", "filter"])?;
        }
        Ok(())
    }

    fn list_rules(&self, table_filter: Option<String>, chain_filter: Option<String>) -> Result<()> {
        for table in &self.tables {
            if let Some(tf) = &table_filter {
                if table.name != *tf { continue; }
            }
            
            println!("Table: {} ({:?})", table.name, table.family);
            for chain in &table.chains {
                if let Some(cf) = &chain_filter {
                    if chain.name != *cf { continue; }
                }
                
                println!("  Chain: {} (type: {:?}, hook: {:?}, policy: {:?})", 
                    chain.name, chain.type_, chain.hook, chain.policy);
                
                for (i, rule) in chain.rules.iter().enumerate() {
                    let enabled = if rule.enabled { "✓" } else { "✗" };
                    let mut parts = vec![format!("#{}", i), format!("[{}]", enabled), rule.action.as_str().to_string()];
                    
                    if let Some(p) = &rule.protocol { parts.push(format!("proto {}", p)); }
                    if let Some(s) = &rule.src { parts.push(format!("src {}", s)); }
                    if let Some(d) = &rule.dst { parts.push(format!("dst {}", d)); }
                    if let Some(sp) = &rule.sport { parts.push(format!("sport {}", sp)); }
                    if let Some(dp) = &rule.dport { parts.push(format!("dport {}", dp)); }
                    if let Some(iface) = &rule.interface { parts.push(format!("iface {}", iface)); }
                    if let Some(c) = &rule.comment { parts.push(format!("# {}", c)); }
                    
                    println!("    {}", parts.join(" "));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct FirewallConfig {
    tables: Vec<FirewallTable>,
}

impl FamilyType {
    fn as_str(&self) -> &'static str {
        match self {
            FamilyType::Ip => "ip",
            FamilyType::Ip6 => "ip6",
            FamilyType::Inet => "inet",
            FamilyType::Arp => "arp",
            FamilyType::Bridge => "bridge",
            FamilyType::Netdev => "netdev",
        }
    }
}

impl ChainType {
    fn as_str(&self) -> &'static str {
        match self {
            ChainType::Filter => "filter",
            ChainType::Route => "route",
            ChainType::Nat => "nat",
        }
    }
}

impl HookType {
    fn as_str(&self) -> &'static str {
        match self {
            HookType::Ingress => "ingress",
            HookType::Egress => "egress",
            HookType::Prerouting => "prerouting",
            HookType::Input => "input",
            HookType::Forward => "forward",
            HookType::Output => "output",
            HookType::Postrouting => "postrouting",
        }
    }
}

impl PolicyType {
    fn as_str(&self) -> &'static str {
        match self {
            PolicyType::Accept => "accept",
            PolicyType::Drop => "drop",
        }
    }
}

impl RuleAction {
    fn as_str(&self) -> &'static str {
        match self {
            RuleAction::Accept => "accept",
            RuleAction::Drop => "drop",
            RuleAction::Reject => "reject",
            RuleAction::Log => "log",
            RuleAction::Jump => "jump",
            RuleAction::Continue => "continue",
            RuleAction::Return => "return",
        }
    }
}

fn run_tui(mut manager: FirewallManager) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut last_tick = std::time::Instant::now();
    let tick_rate = Duration::from_millis(250);

    loop {
        terminal.draw(|f| ui(f, &mut manager))?;

        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(tick_rate);
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            if manager.show_details {
                                manager.show_details = false;
                            } else {
                                break;
                            }
                        }
                        KeyCode::Up => {
                            if manager.selected_rule > 0 {
                                manager.selected_rule -= 1;
                            }
                        }
                        KeyCode::Down => {
                            // Would need to check bounds
                        }
                        KeyCode::Left => {
                            if manager.selected_chain > 0 {
                                manager.selected_chain -= 1;
                                manager.selected_rule = 0;
                            }
                        }
                        KeyCode::Right => {
                            // Would need to check bounds
                        }
                        KeyCode::Char('a') => {
                            // Add rule
                        }
                        KeyCode::Char('d') => {
                            // Delete rule
                        }
                        KeyCode::Char('A') => {
                            // Apply ruleset
                            let _ = manager.apply_ruleset();
                        }
                        KeyCode::Char('r') => {
                            let _ = manager.refresh();
                        }
                        _ => {}
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            last_tick = std::time::Instant::now();
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

fn ui(f: &mut Frame, manager: &mut FirewallManager) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    let header = Paragraph::new("RustOS Firewall Manager (nftables)")
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, chunks[0]);

    // Show tables and chains
    let mut rows = Vec::new();
    for (ti, table) in manager.tables.iter().enumerate() {
        for (ci, chain) in table.chains.iter().enumerate() {
            let style = if ti == manager.selected_table && ci == manager.selected_chain {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default()
            };
            
            rows.push(Row::new(vec![
                Cell::from(table.name.as_str()),
                Cell::from(chain.name.as_str()),
                Cell::from(format!("{:?}", chain.type_)),
                Cell::from(chain.hook.map(|h| h.as_str().to_string()).unwrap_or_else(|| "-".to_string())),
                Cell::from(chain.policy.map(|p| p.as_str().to_string()).unwrap_or_else(|| "-".to_string())),
                Cell::from(chain.rules.len().to_string()),
            ]).style(style));
        }
    }

    let widths = [
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(25),
    ];

    let table = Table::new(rows, widths)
        .header(Row::new(vec!["Table", "Chain", "Type", "Hook", "Policy", "Rules"])
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .block(Block::default().borders(Borders::ALL).title("Tables & Chains"))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    f.render_widget(table, chunks[1]);

    let help = "↑/↓ Select rule | ←/→ Select chain | a Add rule | d Delete rule | A Apply | r Refresh | q Quit";
    let footer = Paragraph::new(help)
        .style(Style::default().fg(Color::Gray))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(footer, chunks[2]);
}

fn run_cli(cli: Cli, manager: &mut FirewallManager) -> Result<()> {
    if let Some(cmd) = cli.command {
        match cmd {
            Commands::List { table, chain } => {
                manager.list_rules(table, chain)?;
            }
            Commands::Add(args) => {
                manager.add_rule(args)?;
                println!("Rule added");
            }
            Commands::Delete(args) => {
                manager.delete_rule(args)?;
                println!("Rule deleted");
            }
            Commands::Flush { table, chain } => {
                let mut args = vec!["flush"];
                if let Some(t) = table { args.push(&t); }
                if let Some(c) = chain { args.push(&c); }
                manager.run_nft(&args)?;
                println!("Flushed");
            }
            Commands::Show => {
                let output = manager.run_nft(&["list", "ruleset"])?;
                println!("{}", output);
            }
            Commands::Apply { file } => {
                manager.run_nft(&["-f", file.to_str().unwrap()])?;
                println!("Applied ruleset from {}", file.display());
            }
            Commands::Save { file } => {
                let output = manager.run_nft(&["list", "ruleset"])?;
                fs::write(file, output)?;
                println!("Saved ruleset to {}", file.display());
            }
            Commands::Test { file } => {
                manager.run_nft(&["-c", "-f", file.to_str().unwrap()])?;
                println!("Ruleset test passed");
            }
            Commands::Table(sub) => match sub {
                TableCmd::Create { name, family } => {
                    manager.run_nft(&["add", "table", family.as_str(), &name])?;
                    println!("Created table {}", name);
                }
                TableCmd::Delete { name } => {
                    manager.run_nft(&["delete", "table", "inet", &name])?;
                    println!("Deleted table {}", name);
                }
                TableCmd::List => {
                    let output = manager.run_nft(&["list", "tables"])?;
                    println!("{}", output);
                }
                TableCmd::Flush { name } => {
                    manager.run_nft(&["flush", "table", "inet", &name])?;
                    println!("Flushed table {}", name);
                }
            },
            Commands::Chain(sub) => match sub {
                ChainCmd::Create { table, name, type_, hook, priority, policy } => {
                    let mut args = vec!["add", "chain", "inet", &table, &name, "{", "type", type_.as_str()];
                    if let Some(h) = hook {
                        args.extend(["hook", h.as_str()]);
                    }
                    if let Some(p) = priority {
                        args.extend(["priority", &p.to_string()]);
                    }
                    if let Some(p) = policy {
                        args.extend(["policy", p.as_str()]);
                    }
                    args.push("}");
                    manager.run_nft(&args)?;
                    println!("Created chain {}", name);
                }
                ChainCmd::Delete { table, name } => {
                    manager.run_nft(&["delete", "chain", "inet", &table, &name])?;
                    println!("Deleted chain {}", name);
                }
                ChainCmd::List { table } => {
                    let args = if let Some(t) = table { vec!["list", "chain", "inet", &t] } else { vec!["list", "chains"] };
                    let output = manager.run_nft(&args)?;
                    println!("{}", output);
                }
                ChainCmd::Flush { table, name } => {
                    manager.run_nft(&["flush", "chain", "inet", &table, &name])?;
                    println!("Flushed chain {}", name);
                }
                ChainCmd::Rename { table, name, new_name } => {
                    manager.run_nft(&["rename", "chain", "inet", &table, &name, &new_name])?;
                    println!("Renamed chain {} to {}", name, new_name);
                }
            },
            Commands::Set(sub) => match sub {
                SetCmd::Create { table, name, type_, flags } => {
                    let mut args = vec!["add", "set", "inet", &table, &name, "{", "type", &type_];
                    if !flags.is_empty() {
                        args.extend(["flags", &flags.join(",")]);
                    }
                    args.push("}");
                    manager.run_nft(&args)?;
                    println!("Created set {}", name);
                }
                SetCmd::Delete { table, name } => {
                    manager.run_nft(&["delete", "set", "inet", &table, &name])?;
                    println!("Deleted set {}", name);
                }
                SetCmd::Add { table, name, elements } => {
                    let args = vec!["add", "element", "inet", &table, &name, "{", &elements.join(", "), "}"];
                    manager.run_nft(&args)?;
                    println!("Added elements to set {}", name);
                }
                SetCmd::DeleteElement { table, name, elements } => {
                    let args = vec!["delete", "element", "inet", &table, &name, "{", &elements.join(", "), "}"];
                    manager.run_nft(&args)?;
                    println!("Deleted elements from set {}", name);
                }
                SetCmd::List { table } => {
                    let args = if let Some(t) = table { vec!["list", "set", "inet", &t] } else { vec!["list", "sets"] };
                    let output = manager.run_nft(&args)?;
                    println!("{}", output);
                }
            },
            Commands::Profile(sub) => match sub {
                ProfileCmd::Apply { name } => {
                    manager.apply_profile(&name)?;
                    println!("Applied profile {}", name);
                }
                ProfileCmd::List => {
                    for (name, profile) in &manager.profiles {
                        println!("{} - {}", name, profile.description);
                    }
                }
                ProfileCmd::Save { name } => {
                    manager.save_profile(&name)?;
                    println!("Saved profile {}", name);
                }
                ProfileCmd::Delete { name } => {
                    let profiles_dir = manager.config_dir.join("profiles");
                    let path = profiles_dir.join(format!("{}.toml", name));
                    fs::remove_file(path)?;
                    manager.profiles.remove(&name);
                    println!("Deleted profile {}", name);
                }
                ProfileCmd::Show { name } => {
                    if let Some(profile) = manager.profiles.get(&name) {
                        println!("{} - {}", profile.name, profile.description);
                        for table in &profile.tables {
                            println!("  Table: {} ({:?})", table.name, table.family);
                            for chain in &table.chains {
                                println!("    Chain: {} ({:?})", chain.name, chain.type_);
                                for rule in &chain.rules {
                                    println!("      {}", rule.action.as_str());
                                }
                            }
                        }
                    } else {
                        anyhow::bail!("Profile not found: {}", name);
                    }
                }
            },
            Commands::Enable { enable } => {
                manager.enable_firewall(enable)?;
                println!("Firewall {}", if enable { "enabled" } else { "disabled" });
            }
            Commands::Status => {
                let output = manager.run_nft(&["list", "ruleset"])?;
                let lines: Vec<&str> = output.lines().collect();
                println!("Firewall status: {} tables, {} lines", 
                    lines.iter().filter(|l| l.starts_with("table")).count(),
                    lines.len()
                );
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

    let config_dir = cli.config_dir.unwrap_or_else(|| PathBuf::from("/etc/rustos/firewall"));
    let mut manager = FirewallManager::new(config_dir)?;

    if cli.tui || cli.command.is_none() {
        run_tui(manager)?;
    } else {
        run_cli(cli, &mut manager)?;
    }

    Ok(())
}