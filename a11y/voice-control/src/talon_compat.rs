//! Talon compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::TalonConfig;
use crate::command_processor::CommandProcessor;
use crate::types::{VoiceCommand, CommandAction};
use tracing::{info, warn};

/// Talon compatibility layer
pub struct TalonCompat {
    config: Arc<RwLock<TalonConfig>>,
    command_processor: Arc<CommandProcessor>,
    talon_config_dir: Option<PathBuf>,
    user_files: Arc<RwLock<std::collections::HashMap<String, TalonUserFile>>>,
}

/// Talon user file
#[derive(Debug, Clone)]
pub struct TalonUserFile {
    pub path: PathBuf,
    pub content: String,
    pub last_modified: std::time::SystemTime,
}

impl TalonCompat {
    /// Create a new Talon compatibility layer
    pub async fn new(
        config: TalonConfig,
        command_processor: Arc<CommandProcessor>,
    ) -> Result<Self> {
        let talon_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("talon")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".talon")));

        let mut compat = Self {
            config: Arc::new(RwLock::new(config)),
            command_processor,
            talon_config_dir,
            user_files: Arc::new(RwLock::new(std::collections::HashMap::new())),
        };

        compat.load_user_files().await;
        Ok(compat)
    }

    /// Load Talon user files (.talon files)
    async fn load_user_files(&self) {
        let config = self.config.read().await;
        if !config.enabled {
            return;
        }

        if let Some(dir) = &self.talon_config_dir {
            if dir.exists() {
                info!("Loading Talon user files from {:?}", dir);
                self.scan_talon_files(dir).await;
            }
        }
    }

    async fn scan_talon_files(&self, dir: &PathBuf) {
        // Scan for .talon files
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |ext| ext == "talon") {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        let file = TalonUserFile {
                            path: path.clone(),
                            content,
                            last_modified: std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::now()),
                        };
                        self.user_files.write().await.insert(path.to_string_lossy().to_string(), file);
                    }
                }
            }
        }
    }

    /// Start the compatibility layer
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        
        if config.enabled {
            if let Some(dir) = &self.talon_config_dir {
                if dir.exists() {
                    info!("Found Talon config directory: {:?}", dir);
                    if config.migrate_settings {
                        self.migrate_settings(dir).await?;
                    }
                    if config.use_talon_commands {
                        self.convert_commands().await?;
                    }
                } else {
                    warn!("Talon config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Talon
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        // Talon uses .talon files and settings.toml
        let settings_file = dir.join("settings.toml");
        if settings_file.exists() {
            info!("Migrating settings from {:?}", settings_file);
            // Parse and migrate settings
        }
        Ok(())
    }

    /// Convert Talon commands to our format
    async fn convert_commands(&self) -> Result<()> {
        let user_files = self.user_files.read().await;
        
        for (path, file) in user_files.iter() {
            self.parse_talon_file(&file.content).await?;
        }
        
        Ok(())
    }

    /// Parse Talon file content
    async fn parse_talon_file(&self, content: &str) -> Result<()> {
        // Talon file format:
        // - Context matches
        // - Commands with voice phrases
        // - Actions (key presses, mouse clicks, etc.)
        
        let lines: Vec<&str> = content.lines().collect();
        let mut in_command = false;
        let mut current_phrase = String::new();
        let mut current_action = String::new();
        
        for line in lines {
            let line = line.trim();
            
            if line.starts_with("- ") && line.contains(":") {
                // Command definition: "- phrase: action"
                let parts: Vec<&str> = line[2..].splitn(2, ':').collect();
                if parts.len() == 2 {
                    let phrase = parts[0].trim();
                    let action = parts[1].trim();
                    
                    let command = self.convert_talon_command(phrase, action)?;
                    self.command_processor.add_command(command).await?;
                }
            }
        }
        
        Ok(())
    }

    /// Convert Talon command to our format
    fn convert_talon_command(&self, phrase: &str, action: &str) -> Result<VoiceCommand> {
        let action_type = self.parse_talon_action(action)?;
        
        Ok(VoiceCommand {
            id: format!("talon_{}", uuid::Uuid::new_v4().to_string()[..8].to_string()),
            name: phrase.to_string(),
            description: format!("Talon command: {}", phrase),
            phrases: vec![phrase.to_string()],
            action: action_type,
            enabled: true,
            context: None,
        })
    }

    /// Parse Talon action
    fn parse_talon_action(&self, action: &str) -> Result<CommandAction> {
        // Talon actions can be:
        // - key(key)
        // - mouse_click(button)
        // - insert(text)
        // - user.function()
        // etc.
        
        if action.starts_with("key(") && action.ends_with(")") {
            let key = action[4..action.len()-1].to_string();
            Ok(CommandAction::PressKey { key, modifiers: vec![] })
        } else if action.starts_with("mouse_click(") && action.ends_with(")") {
            let button = action[12..action.len()-1].to_string();
            Ok(CommandAction::Click { button })
        } else if action.starts_with("insert(") && action.ends_with(")") {
            let text = action[7..action.len()-1].to_string();
            Ok(CommandAction::TypeText { text })
        } else {
            Ok(CommandAction::Custom { action: action.to_string(), params: std::collections::HashMap::new() })
        }
    }
}