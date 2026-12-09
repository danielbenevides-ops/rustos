//! Cursor manager implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{CursorTheme, CursorThemeEvent, CursorThemeStatus, CursorShape};
use crate::config::ManagerConfig;
use crate::cursor_loader::CursorLoaderImpl;
use crate::traits::CursorThemeManager;
use tracing::{debug, info};

/// Cursor manager implementation
pub struct CursorManager {
    config: Arc<RwLock<ManagerConfig>>,
    themes: Arc<RwLock<HashMap<String, CursorTheme>>>,
    current_theme: Arc<RwLock<String>>,
    current_size: Arc<RwLock<u32>>,
    loader: Arc<CursorLoaderImpl>,
    subscribers: Arc<RwLock<Vec<Box<dyn Fn(CursorThemeEvent) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
}

impl CursorManager {
    /// Create a new cursor manager
    pub fn new() -> Self {
        let mut manager = Self {
            config: Arc::new(RwLock::new(ManagerConfig::default())),
            themes: Arc::new(RwLock::new(HashMap::new())),
            current_theme: Arc::new(RwLock::new("DMZ-White".to_string())),
            current_size: Arc::new(RwLock::new(24)),
            loader: Arc::new(CursorLoaderImpl::new()),
            subscribers: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
        };
        
        manager.load_default_themes();
        manager
    }

    /// Load default themes
    fn load_default_themes(&mut self) {
        // Create built-in themes
        let themes = self.themes.blocking_write();
        // In reality, these would be loaded from disk
    }

    /// Notify subscribers
    async fn notify(&self, event: CursorThemeEvent) {
        let subscribers = self.subscribers.read().await;
        for callback in subscribers.iter() {
            callback(event.clone());
        }
    }
}

#[async_trait::async_trait]
impl CursorThemeManager for CursorManager {
    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Load system themes if enabled
        let config = self.config.read().await;
        if config.auto_load_system {
            let themes = self.loader.load_system_themes(&config.theme_dirs).await?;
            let mut theme_map = self.themes.write().await;
            for theme in themes {
                theme_map.insert(theme.name.clone(), theme);
            }
        }
        
        // Apply default theme
        self.apply_current_theme().await?;
        
        info!("Cursor manager started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Cursor manager stopped");
        Ok(())
    }

    async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    async fn status(&self) -> CursorThemeStatus {
        let themes = self.themes.read().await;
        CursorThemeStatus {
            theme: self.current_theme.read().await.clone(),
            size: *self.current_size.read().await,
            available_themes: themes.keys().cloned().collect(),
            available_sizes: themes.values().flat_map(|t| t.sizes.clone()).collect::<std::collections::HashSet<_>>().into_iter().collect(),
            gtk_applied: false, // Would track actual state
            wayland_applied: false,
        }
    }

    async fn set_theme(&self, theme: &str, size: u32) -> Result<()> {
        let themes = self.themes.read().await;
        if !themes.contains_key(theme) {
            // Try to load theme
            drop(themes);
            let loaded = self.loader.load_theme(theme).await?;
            let sizes = loaded.sizes.clone();
            self.themes.write().await.insert(theme.to_string(), loaded);
        }
        
        let old_theme = self.current_theme.read().await.clone();
        let old_size = *self.current_size.read().await;
        
        *self.current_theme.write().await = theme.to_string();
        *self.current_size.write().await = size;
        
        self.apply_current_theme().await?;
        
        if old_theme != theme {
            self.notify(CursorThemeEvent::ThemeChanged { old: old_theme, new: theme.to_string() }).await;
        }
        if old_size != size {
            self.notify(CursorThemeEvent::SizeChanged { old: old_size, new: size }).await;
        }
        
        Ok(())
    }

    async fn current_theme(&self) -> String {
        self.current_theme.read().await.clone()
    }

    async fn current_size(&self) -> u32 {
        *self.current_size.read().await
    }

    async fn set_size(&self, size: u32) -> Result<()> {
        let config = self.config.read().await;
        let size = size.clamp(config.min_size, config.max_size);
        
        let old_size = *self.current_size.read().await;
        if old_size != size {
            *self.current_size.write().await = size;
            self.apply_current_theme().await?;
            self.notify(CursorThemeEvent::SizeChanged { old: old_size, new: size }).await;
        }
        Ok(())
    }

    async fn available_themes(&self) -> Vec<String> {
        self.themes.read().await.keys().cloned().collect()
    }

    async fn available_sizes(&self, theme: &str) -> Vec<u32> {
        self.themes.read().await
            .get(theme)
            .map(|t| t.sizes.clone())
            .unwrap_or_default()
    }

    async fn load_theme(&self, name: &str) -> Result<CursorTheme> {
        self.loader.load_theme(name).await
    }

    async fn on_event(&self, listener: Box<dyn Fn(CursorThemeEvent) + Send + Sync>) {
        self.subscribers.write().await.push(listener);
    }

    async fn trigger_action(&self, action_id: &str) -> Result<()> {
        // Would handle keybinding actions
        Ok(())
    }
}

impl CursorManager {
    async fn apply_current_theme(&self) -> Result<()> {
        let theme = self.current_theme.read().await.clone();
        let size = *self.current_size.read().await;
        debug!("Applying cursor theme: {} size: {}", theme, size);
        // Actual application would happen in GTK/Wayland modules
        Ok(())
    }
}

impl Default for CursorManager {
    fn default() -> Self {
        Self::new()
    }
}