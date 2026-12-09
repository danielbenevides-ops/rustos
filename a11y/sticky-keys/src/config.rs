//! Sticky keys configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{WaylandConfig, KeybindingConfig};

/// Sticky keys configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysConfig {
    /// Filter configuration
    pub filter: FilterConfig,
    /// Sticky keys configuration
    pub sticky_keys: StickyKeysFeatureConfig,
    /// Slow keys configuration
    pub slow_keys: SlowKeysFeatureConfig,
    /// Bounce keys configuration
    pub bounce_keys: BounceKeysFeatureConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Filter configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterConfig {
    /// Enable key filter
    pub enabled: bool,
    /// Keys to monitor
    pub monitored_keys: Vec<String>,
    /// Ignore keys
    pub ignored_keys: Vec<String>,
    /// Passthrough mode
    pub passthrough: bool,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            monitored_keys: vec![
                "Shift".to_string(),
                "Ctrl".to_string(),
                "Alt".to_string(),
                "Super".to_string(),
                "CapsLock".to_string(),
                "NumLock".to_string(),
            ],
            ignored_keys: vec![],
            passthrough: false,
        }
    }
}

/// Sticky keys feature configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysFeatureConfig {
    /// Enable sticky keys
    pub enabled: bool,
    /// Press modifier twice to lock
    pub lock_on_double_press: bool,
    /// Beep when modifier pressed
    pub beep_on_press: bool,
    /// Beep when modifier locked
    pub beep_on_lock: bool,
    /// Show notification
    pub show_notification: bool,
    /// Modifier keys to make sticky
    pub modifiers: Vec<String>,
    /// Timeout for sticky key (ms, 0 = no timeout)
    pub timeout: u32,
}

impl Default for StickyKeysFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            lock_on_double_press: true,
            beep_on_press: true,
            beep_on_lock: true,
            show_notification: true,
            modifiers: vec![
                "Shift".to_string(),
                "Ctrl".to_string(),
                "Alt".to_string(),
                "Super".to_string(),
            ],
            timeout: 0,
        }
    }
}

/// Slow keys feature configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlowKeysFeatureConfig {
    /// Enable slow keys
    pub enabled: bool,
    /// Acceptance delay (ms)
    pub delay: u32,
    /// Beep when key pressed
    pub beep_on_press: bool,
    /// Beep when key accepted
    pub beep_on_accept: bool,
    /// Beep when key rejected
    pub beep_on_reject: bool,
    /// Show notification
    pub show_notification: bool,
    /// Keys to apply slow keys to
    pub keys: Vec<String>,
}

impl Default for SlowKeysFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            delay: 500,
            beep_on_press: true,
            beep_on_accept: true,
            beep_on_reject: true,
            show_notification: true,
            keys: vec!["*".to_string()], // All keys
        }
    }
}

/// Bounce keys feature configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BounceKeysFeatureConfig {
    /// Enable bounce keys
    pub enabled: bool,
    /// Debounce delay (ms)
    pub delay: u32,
    /// Beep when bounce detected
    pub beep_on_bounce: bool,
    /// Show notification
    pub show_notification: bool,
    /// Keys to apply bounce keys to
    pub keys: Vec<String>,
}

impl Default for BounceKeysFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            delay: 100,
            beep_on_bounce: true,
            show_notification: true,
            keys: vec!["*".to_string()], // All keys
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable on startup
    pub enabled: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            autostart: true,
            debug: false,
            config_path: None,
        }
    }
}

impl Default for StickyKeysConfig {
    fn default() -> Self {
        Self {
            filter: FilterConfig::default(),
            sticky_keys: StickyKeysFeatureConfig::default(),
            slow_keys: SlowKeysFeatureConfig::default(),
            bounce_keys: BounceKeysFeatureConfig::default(),
            wayland: WaylandConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}