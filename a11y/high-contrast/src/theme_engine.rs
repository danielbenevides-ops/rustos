//! Theme engine for high contrast

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{HighContrastTheme, ThemeVariant, ColorPalette, Color, HighContrastEvent};
use crate::config::EngineConfig;
use crate::traits::ThemeEngine;
use tracing::{debug, info};

/// Theme engine implementation
pub struct ThemeEngineImpl {
    config: Arc<RwLock<EngineConfig>>,
    themes: Arc<RwLock<HashMap<String, HighContrastTheme>>>,
    current_theme: Arc<RwLock<String>>,
    current_variant: Arc<RwLock<ThemeVariant>>,
    enabled: Arc<RwLock<bool>>,
    subscribers: Arc<RwLock<Vec<Box<dyn Fn(HighContrastEvent) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
}

impl ThemeEngineImpl {
    /// Create a new theme engine
    pub fn new() -> Self {
        let mut engine = Self {
            config: Arc::new(RwLock::new(EngineConfig::default())),
            themes: Arc::new(RwLock::new(HashMap::new())),
            current_theme: Arc::new(RwLock::new("high-contrast".to_string())),
            current_variant: Arc::new(RwLock::new(ThemeVariant::Standard)),
            enabled: Arc::new(RwLock::new(false)),
            subscribers: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
        };
        
        engine.load_builtin_themes();
        engine
    }

    /// Load built-in high contrast themes
    fn load_builtin_themes(&mut self) {
        let mut themes = self.themes.blocking_write();
        
        // Standard high contrast (black on white)
        themes.insert("high-contrast".to_string(), HighContrastTheme {
            name: "high-contrast".to_string(),
            variant: ThemeVariant::Standard,
            palette: ColorPalette {
                background: Color::Hex("#ffffff".to_string()),
                foreground: Color::Hex("#000000".to_string()),
                primary: Color::Hex("#0000ff".to_string()),
                secondary: Color::Hex("#008000".to_string()),
                success: Color::Hex("#008000".to_string()),
                warning: Color::Hex("#ff8000".to_string()),
                error: Color::Hex("#ff0000".to_string()),
                border: Color::Hex("#000000".to_string()),
                focus: Color::Hex("#ffff00".to_string()),
                selection: Color::Hex("#0000ff".to_string()),
                disabled: Color::Hex("#808080".to_string()),
                link: Color::Hex("#0000ff".to_string()),
                visited_link: Color::Hex("#800080".to_string()),
            },
            css_variables: HashMap::new(),
            gtk: None,
            qt: None,
            wayland: None,
        });
        
        // Inverse high contrast (white on black)
        themes.insert("high-contrast-inverse".to_string(), HighContrastTheme {
            name: "high-contrast-inverse".to_string(),
            variant: ThemeVariant::Inverse,
            palette: ColorPalette {
                background: Color::Hex("#000000".to_string()),
                foreground: Color::Hex("#ffffff".to_string()),
                primary: Color::Hex("#00ffff".to_string()),
                secondary: Color::Hex("#ffff00".to_string()),
                success: Color::Hex("#00ff00".to_string()),
                warning: Color::Hex("#ff8000".to_string()),
                error: Color::Hex("#ff0000".to_string()),
                border: Color::Hex("#ffffff".to_string()),
                focus: Color::Hex("#ffff00".to_string()),
                selection: Color::Hex("#00ffff".to_string()),
                disabled: Color::Hex("#808080".to_string()),
                link: Color::Hex("#00ffff".to_string()),
                visited_link: Color::Hex("#ff00ff".to_string()),
            },
            css_variables: HashMap::new(),
            gtk: None,
            qt: None,
            wayland: None,
        });
        
        // Large print high contrast
        themes.insert("high-contrast-large-print".to_string(), HighContrastTheme {
            name: "high-contrast-large-print".to_string(),
            variant: ThemeVariant::LargePrint,
            palette: ColorPalette {
                background: Color::Hex("#ffffff".to_string()),
                foreground: Color::Hex("#000000".to_string()),
                primary: Color::Hex("#0000ff".to_string()),
                secondary: Color::Hex("#008000".to_string()),
                success: Color::Hex("#008000".to_string()),
                warning: Color::Hex("#ff8000".to_string()),
                error: Color::Hex("#ff0000".to_string()),
                border: Color::Hex("#000000".to_string()),
                focus: Color::Hex("#ffff00".to_string()),
                selection: Color::Hex("#0000ff".to_string()),
                disabled: Color::Hex("#808080".to_string()),
                link: Color::Hex("#0000ff".to_string()),
                visited_link: Color::Hex("#800080".to_string()),
            },
            css_variables: HashMap::new(),
            gtk: None,
            qt: None,
            wayland: None,
        });
    }

    /// Notify subscribers
    async fn notify(&self, event: HighContrastEvent) {
        let subscribers = self.subscribers.read().await;
        for callback in subscribers.iter() {
            callback(event.clone());
        }
    }

    /// Generate CSS for a theme
    fn generate_css_internal(&self, theme: &HighContrastTheme) -> String {
        let palette = &theme.palette;
        let bg = palette.background.to_hex();
        let fg = palette.foreground.to_hex();
        let primary = palette.primary.to_hex();
        let secondary = palette.secondary.to_hex();
        let success = palette.success.to_hex();
        let warning = palette.warning.to_hex();
        let error = palette.error.to_hex();
        let border = palette.border.to_hex();
        let focus = palette.focus.to_hex();
        let selection = palette.selection.to_hex();
        let disabled = palette.disabled.to_hex();
        let link = palette.link.to_hex();
        let visited_link = palette.visited_link.to_hex();

        format!(r#"
/* High Contrast Theme: {} */
:root {{
    --hc-bg: {};
    --hc-fg: {};
    --hc-primary: {};
    --hc-secondary: {};
    --hc-success: {};
    --hc-warning: {};
    --hc-error: {};
    --hc-border: {};
    --hc-focus: {};
    --hc-selection: {};
    --hc-disabled: {};
    --hc-link: {};
    --hc-visited-link: {};
}}

* {{
    background-color: var(--hc-bg) !important;
    color: var(--hc-fg) !important;
    border-color: var(--hc-border) !important;
}}

a {{
    color: var(--hc-link) !important;
}}
a:visited {{
    color: var(--hc-visited-link) !important;
}}
a:focus, button:focus, input:focus, select:focus, textarea:focus {{
    outline: 3px solid var(--hc-focus) !important;
    outline-offset: 2px !important;
}}
::selection {{
    background-color: var(--hc-selection) !important;
    color: var(--hc-bg) !important;
}}
button, input[type="button"], input[type="submit"], input[type="reset"] {{
    background-color: var(--hc-primary) !important;
    color: var(--hc-bg) !important;
    border: 2px solid var(--hc-border) !important;
}}
button:hover, input[type="button"]:hover {{
    background-color: var(--hc-secondary) !important;
}}
button:disabled, input:disabled, select:disabled, textarea:disabled {{
    color: var(--hc-disabled) !important;
    border-color: var(--hc-disabled) !important;
}}
input, select, textarea {{
    background-color: var(--hc-bg) !important;
    color: var(--hc-fg) !important;
    border: 2px solid var(--hc-border) !important;
}}
.high-contrast-warning {{
    color: var(--hc-warning) !important;
}}
.high-contrast-error {{
    color: var(--hc-error) !important;
}}
.high-contrast-success {{
    color: var(--hc-success) !important;
}}
"#, theme.name, bg, fg, primary, secondary, success, warning, error, border, focus, selection, disabled, link, visited_link)
    }
}

#[async_trait::async_trait]
impl ThemeEngine for ThemeEngineImpl {
    async fn initialize(&self, config: &EngineConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        if config.auto_apply {
            *self.enabled.write().await = true;
            *self.current_theme.write().await = config.default_theme.clone();
        }
        
        info!("Theme engine initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        if *self.enabled.read().await {
            let theme = self.current_theme.read().await.clone();
            let _ = self.apply_theme_internal(&theme).await;
        }
        
        info!("Theme engine started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Theme engine stopped");
        Ok(())
    }

    async fn toggle(&self) -> Result<bool> {
        let enabled = !*self.enabled.read().await;
        *self.enabled.write().await = enabled;
        
        if enabled {
            let theme = self.current_theme.read().await.clone();
            self.apply_theme_internal(&theme).await?;
        } else {
            self.reset_theme().await?;
        }
        
        self.notify(HighContrastEvent::Toggled { enabled }).await;
        Ok(enabled)
    }

    async fn enable(&self) -> Result<()> {
        if !*self.enabled.read().await {
            *self.enabled.write().await = true;
            let theme = self.current_theme.read().await.clone();
            self.apply_theme_internal(&theme).await?;
            self.notify(HighContrastEvent::Toggled { enabled: true }).await;
        }
        Ok(())
    }

    async fn disable(&self) -> Result<()> {
        if *self.enabled.read().await {
            *self.enabled.write().await = false;
            self.reset_theme().await?;
            self.notify(HighContrastEvent::Toggled { enabled: false }).await;
        }
        Ok(())
    }

    async fn set_theme(&self, theme: &str) -> Result<()> {
        let themes = self.themes.read().await;
        if !themes.contains_key(theme) {
            return Err(a11y_core::A11yError::NotFound(format!("Theme not found: {}", theme)));
        }
        
        let old = self.current_theme.read().await.clone();
        *self.current_theme.write().await = theme.to_string();
        
        if *self.enabled.read().await {
            self.apply_theme_internal(theme).await?;
        }
        
        self.notify(HighContrastEvent::ThemeChanged { old, new: theme.to_string() }).await;
        Ok(())
    }

    async fn current_theme(&self) -> String {
        self.current_theme.read().await.clone()
    }

    async fn available_themes(&self) -> Vec<String> {
        self.themes.read().await.keys().cloned().collect()
    }

    async fn add_theme(&self, theme: HighContrastTheme) -> Result<()> {
        let name = theme.name.clone();
        self.themes.write().await.insert(name.clone(), theme);
        self.notify(HighContrastEvent::ThemeAdded { name }).await;
        Ok(())
    }

    async fn remove_theme(&self, name: &str) -> Result<()> {
        let current = self.current_theme.read().await.clone();
        if current == name {
            return Err(a11y_core::A11yError::InvalidInput("Cannot remove current theme".to_string()));
        }
        
        self.themes.write().await.remove(name);
        self.notify(HighContrastEvent::ThemeRemoved { name: name.to_string() }).await;
        Ok(())
    }

    async fn generate_css(&self, theme: &str) -> Result<String> {
        let themes = self.themes.read().await;
        if let Some(t) = themes.get(theme) {
            Ok(self.generate_css_internal(t))
        } else {
            Err(a11y_core::A11yError::NotFound(format!("Theme not found: {}", theme)))
        }
    }

    async fn apply_gtk(&self, theme: &str) -> Result<()> {
        let css = self.generate_css(theme).await?;
        // Would apply CSS via GTK settings
        debug!("Applying GTK theme: {}", theme);
        Ok(())
    }

    async fn apply_qt(&self, theme: &str) -> Result<()> {
        // Would apply stylesheet via Qt
        debug!("Applying Qt theme: {}", theme);
        Ok(())
    }

    async fn apply_wayland(&self, theme: &str) -> Result<()> {
        // Would apply CSS to compositor
        debug!("Applying Wayland theme: {}", theme);
        Ok(())
    }
}

impl ThemeEngineImpl {
    async fn apply_theme_internal(&self, theme: &str) -> Result<()> {
        self.apply_gtk(theme).await?;
        self.apply_qt(theme).await?;
        self.apply_wayland(theme).await?;
        Ok(())
    }

    async fn reset_theme(&self) -> Result<()> {
        // Reset to system defaults
        debug!("Resetting theme to system defaults");
        Ok(())
    }
}

impl Default for ThemeEngineImpl {
    fn default() -> Self {
        Self::new()
    }
}