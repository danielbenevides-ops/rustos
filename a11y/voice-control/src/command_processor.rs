//! Command processor for voice control

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{VoiceCommand, CommandAction, VoiceControlEvent};
use crate::config::CommandsConfig;
use crate::traits::CommandProcessor;
use tracing::{debug, info};

/// Command processor implementation
pub struct CommandProcessorImpl {
    config: Arc<RwLock<CommandsConfig>>,
    commands: Arc<RwLock<HashMap<String, VoiceCommand>>>,
    prefix: Arc<RwLock<Option<String>>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(VoiceControlEvent) + Send + Sync>>>>,
}

impl CommandProcessorImpl {
    /// Create a new command processor
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(CommandsConfig::default())),
            commands: Arc::new(RwLock::new(HashMap::new())),
            prefix: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Notify event
    async fn notify(&self, event: VoiceControlEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }

    /// Check if text matches command
    fn matches_command(&self, text: &str, command: &VoiceCommand) -> bool {
        let text_lower = text.to_lowercase();
        for phrase in &command.phrases {
            if text_lower.contains(&phrase.to_lowercase()) {
                return true;
            }
        }
        false
    }

    /// Extract command from text with prefix
    fn extract_command(&self, text: &str) -> Option<(String, String)> {
        let prefix = self.prefix.blocking_read().clone();
        let text_lower = text.to_lowercase();
        
        if let Some(prefix) = prefix {
            let prefix_lower = prefix.to_lowercase();
            if text_lower.starts_with(&prefix_lower) {
                let command_text = text_lower[prefix_lower.len()..].trim().to_string();
                return Some((prefix, command_text));
            }
        }
        
        // No prefix required
        Some(("".to_string(), text_lower))
    }
}

#[async_trait::async_trait]
impl CommandProcessor for CommandProcessorImpl {
    async fn initialize(&self, config: &CommandsConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        *self.prefix.write().await = config.prefix.clone();
        
        // Load commands
        let mut commands = self.commands.write().await;
        for (id, cmd) in &config.commands {
            commands.insert(id.clone(), VoiceCommand {
                id: id.clone(),
                name: cmd.name.clone(),
                description: cmd.description.clone(),
                phrases: cmd.phrases.clone(),
                action: cmd.action.clone(),
                enabled: true,
                context: None,
            });
        }
        
        info!("Command processor initialized with {} commands", commands.len());
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Command processor started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Command processor stopped");
        Ok(())
    }

    async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    async fn process_text(&self, text: &str) -> Result<Option<CommandAction>> {
        if !*self.running.read().await {
            return Ok(None);
        }

        let (prefix, command_text) = match self.extract_command(text) {
            Some(p) => p,
            None => return Ok(None),
        };

        if command_text.is_empty() {
            return Ok(None);
        }

        let commands = self.commands.read().await;
        for (id, command) in commands.iter() {
            if !command.enabled {
                continue;
            }

            if self.matches_command(&command_text, command) {
                self.notify(VoiceControlEvent::CommandRecognized { 
                    command: id.clone(), 
                    args: HashMap::new() 
                }).await;
                
                return Ok(Some(command.action.clone()));
            }
        }

        Ok(None)
    }

    async fn add_command(&self, command: VoiceCommand) -> Result<()> {
        self.commands.write().await.insert(command.id.clone(), command);
        Ok(())
    }

    async fn remove_command(&self, id: &str) -> Result<()> {
        self.commands.write().await.remove(id);
        Ok(())
    }

    async fn commands(&self) -> Vec<VoiceCommand> {
        self.commands.read().await.values().cloned().collect()
    }

    async fn execute_action(&self, action: CommandAction) -> Result<bool> {
        debug!("Executing action: {:?}", action);
        
        match action {
            CommandAction::Click { button } => {
                // Would click mouse
                debug!("Click: {}", button);
            }
            CommandAction::DoubleClick => {
                debug!("Double click");
            }
            CommandAction::Scroll { direction, amount } => {
                debug!("Scroll: {} {}", direction, amount);
            }
            CommandAction::PressKey { key, modifiers } => {
                debug!("Press key: {} {:?}", key, modifiers);
            }
            CommandAction::TypeText { text } => {
                debug!("Type text: {}", text);
            }
            CommandAction::SwitchWindow { direction } => {
                debug!("Switch window: {}", direction);
            }
            CommandAction::MinimizeWindow => {
                debug!("Minimize window");
            }
            CommandAction::MaximizeWindow => {
                debug!("Maximize window");
            }
            CommandAction::CloseWindow => {
                debug!("Close window");
            }
            CommandAction::RunScript { script } => {
                debug!("Run script: {}", script);
            }
            CommandAction::Custom { action, params } => {
                debug!("Custom action: {} {:?}", action, params);
            }
        }
        
        Ok(true)
    }
}

impl Default for CommandProcessorImpl {
    fn default() -> Self {
        Self::new()
    }
}