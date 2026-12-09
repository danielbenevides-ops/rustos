//! Simon compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::SimonConfig;
use crate::command_processor::CommandProcessor;
use crate::types::{VoiceCommand, CommandAction};
use tracing::{info, warn};

/// Simon compatibility layer
pub struct SimonCompat {
    config: Arc<RwLock<SimonConfig>>,
    command_processor: Arc<CommandProcessor>,
    simon_config_dir: Option<PathBuf>,
    scenarios: Arc<RwLock<std::collections::HashMap<String, SimonScenario>>>,
}

/// Simon scenario
#[derive(Debug, Clone)]
pub struct SimonScenario {
    pub name: String,
    pub commands: Vec<SimonCommand>,
    pub active: bool,
}

/// Simon command
#[derive(Debug, Clone)]
pub struct SimonCommand {
    pub phrase: String,
    pub action: String,
    pub context: Option<String>,
}

impl SimonCompat {
    /// Create a new Simon compatibility layer
    pub async fn new(
        config: SimonConfig,
        command_processor: Arc<CommandProcessor>,
    ) -> Result<Self> {
        let simon_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("simon")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("simon")));

        let mut compat = Self {
            config: Arc::new(RwLock::new(config)),
            command_processor,
            simon_config_dir,
            scenarios: Arc::new(RwLock::new(std::collections::HashMap::new())),
        };

        compat.load_scenarios().await;
        Ok(compat)
    }

    /// Load Simon scenarios
    async fn load_scenarios(&self) {
        let config = self.config.read().await;
        if !config.enabled {
            return;
        }

        if let Some(dir) = &self.simon_config_dir {
            if dir.exists() {
                info!("Loading Simon scenarios from {:?}", dir);
                self.scan_simon_files(dir).await;
            }
        }
    }

    async fn scan_simon_files(&self, dir: &PathBuf) {
        // Simon uses XML files for scenarios
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |ext| ext == "xml" || ext == "scenario") {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        if let Ok(scenario) = self.parse_simon_scenario(&content) {
                            self.scenarios.write().await.insert(scenario.name.clone(), scenario);
                        }
                    }
                }
            }
        }
    }

    /// Parse Simon scenario XML
    fn parse_simon_scenario(&self, content: &str) -> Result<SimonScenario> {
        // Simple XML parsing for Simon scenarios
        // In reality, would use a proper XML parser
        let mut scenario = SimonScenario {
            name: "unknown".to_string(),
            commands: vec![],
            active: true,
        };

        // Extract scenario name
        if let Some(name_start) = content.find("<name>") {
            if let Some(name_end) = content[name_start..].find("</name>") {
                scenario.name = content[name_start+6..name_start+name_end].to_string();
            }
        }

        // Extract commands
        let mut pos = 0;
        while let Some(cmd_start) = content[pos..].find("<command>") {
            let cmd_start = pos + cmd_start;
            if let Some(cmd_end) = content[cmd_start..].find("</command>") {
                let cmd_content = &content[cmd_start+9..cmd_start+cmd_end];
                
                let mut phrase = String::new();
                let mut action = String::new();
                let mut context = None;

                if let Some(p_start) = cmd_content.find("<phrase>") {
                    if let Some(p_end) = cmd_content[p_start..].find("</phrase>") {
                        phrase = cmd_content[p_start+8..p_start+p_end].to_string();
                    }
                }

                if let Some(a_start) = cmd_content.find("<action>") {
                    if let Some(a_end) = cmd_content[a_start..].find("</action>") {
                        action = cmd_content[a_start+8..a_start+a_end].to_string();
                    }
                }

                if let Some(c_start) = cmd_content.find("<context>") {
                    if let Some(c_end) = cmd_content[c_start..].find("</context>") {
                        context = Some(cmd_content[c_start+9..c_start+c_end].to_string());
                    }
                }

                scenario.commands.push(SimonCommand {
                    phrase,
                    action,
                    context,
                });

                pos = cmd_start + cmd_end + 10;
            } else {
                break;
            }
        }

        Ok(scenario)
    }

    /// Start the compatibility layer
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        
        if config.enabled {
            if let Some(dir) = &self.simon_config_dir {
                if dir.exists() {
                    info!("Found Simon config directory: {:?}", dir);
                    if config.migrate_settings {
                        self.migrate_settings(dir).await?;
                    }
                    if config.use_simon_commands {
                        self.convert_commands().await?;
                    }
                } else {
                    warn!("Simon config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Simon
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        // Simon uses XML config files
        let config_file = dir.join("simon.xml");
        if config_file.exists() {
            info!("Migrating settings from {:?}", config_file);
            // Parse and migrate settings
        }
        Ok(())
    }

    /// Convert Simon commands to our format
    async fn convert_commands(&self) -> Result<()> {
        let scenarios = self.scenarios.read().await;
        
        for scenario in scenarios.values() {
            if !scenario.active {
                continue;
            }
            
            for simon_cmd in &scenario.commands {
                let command = self.convert_simon_command(&simon_cmd)?;
                self.command_processor.add_command(command).await?;
            }
        }
        
        Ok(())
    }

    /// Convert Simon command to our format
    fn convert_simon_command(&self, simon_cmd: &SimonCommand) -> Result<VoiceCommand> {
        let action = self.parse_simon_action(&simon_cmd.action)?;
        
        Ok(VoiceCommand {
            id: format!("simon_{}", uuid::Uuid::new_v4().to_string()[..8].to_string()),
            name: simon_cmd.phrase.clone(),
            description: format!("Simon command: {}", simon_cmd.phrase),
            phrases: vec![simon_cmd.phrase.clone()],
            action,
            enabled: true,
            context: simon_cmd.context.clone(),
        })
    }

    /// Parse Simon action
    fn parse_simon_action(&self, action: &str) -> Result<CommandAction> {
        // Simon actions are typically key combinations or application commands
        if action.starts_with("key:") {
            let key = action[4..].to_string();
            Ok(CommandAction::PressKey { key, modifiers: vec![] })
        } else if action.starts_with("text:") {
            let text = action[5..].to_string();
            Ok(CommandAction::TypeText { text })
        } else if action.starts_with("click:") {
            let button = action[6..].to_string();
            Ok(CommandAction::Click { button })
        } else if action.starts_with("scroll:") {
            let parts: Vec<&str> = action[7..].split(',').collect();
            if parts.len() >= 2 {
                let direction = parts[0].to_string();
                let amount = parts[1].parse().unwrap_or(3);
                Ok(CommandAction::Scroll { direction, amount })
            } else {
                Ok(CommandAction::Custom { action: action.to_string(), params: std::collections::HashMap::new() })
            }
        } else {
            Ok(CommandAction::Custom { action: action.to_string(), params: std::collections::HashMap::new() })
        }
    }
}