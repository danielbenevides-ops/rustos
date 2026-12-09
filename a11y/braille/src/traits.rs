//! Braille traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{BrailleEvent, BrailleDisplayStatus, BrailleKeybinding, KeyCombination, BrailleCell, BrailleTable, BrailleKey};

/// Braille display trait
#[async_trait]
pub trait BrailleDisplay: Send + Sync {
    /// Start the display
    async fn start(&self) -> Result<()>;

    /// Stop the display
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> BrailleDisplayStatus;

    /// Write cells
    async fn write_cells(&self, cells: &[BrailleCell]) -> Result<()>;

    /// Set cursor position
    async fn set_cursor(&self, position: u32, visible: bool) -> Result<()>;

    /// Set translation table
    async fn set_table(&self, table: &str) -> Result<()>;

    /// Get current table
    async fn current_table(&self) -> String;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(BrailleEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Display driver trait
#[async_trait]
pub trait DisplayDriver: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::DriverConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Detect devices
    async fn detect_devices(&self) -> Result<Vec<crate::config::BrailleDevice>>;

    /// Open device
    async fn open_device(&self, path: &str) -> Result<Box<dyn BrailleDevice>>;

    /// Get current device
    async fn current_device(&self) -> Option<crate::config::BrailleDevice>;
}

/// Braille device trait
#[async_trait]
pub trait BrailleDevice: Send + Sync {
    /// Write cells
    async fn write_cells(&self, cells: &[BrailleCell]) -> Result<()>;

    /// Set cursor
    async fn set_cursor(&self, position: u32, visible: bool) -> Result<()>;

    /// Read keys
    async fn read_keys(&self) -> Result<Vec<crate::types::BrailleKey>>;

    /// Get device info
    async fn info(&self) -> crate::config::BrailleDevice;
}

/// BRLTTY client trait
#[async_trait]
pub trait BrlttyClient: Send + Sync {
    /// Connect to BRLTTY
    async fn connect(&self) -> Result<()>;

    /// Disconnect
    async fn disconnect(&self) -> Result<()>;

    /// Check if connected
    async fn is_connected(&self) -> bool;

    /// Write text
    async fn write_text(&self, text: &str) -> Result<()>;

    /// Set table
    async fn set_table(&self, table: &str) -> Result<()>;

    /// Get status
    async fn status(&self) -> BrailleDisplayStatus;
}

/// Translation trait
#[async_trait]
pub trait BrailleTranslation: Send + Sync {
    /// Translate text to braille
    async fn translate(&self, text: &str, table: &BrailleTable) -> Result<Vec<BrailleCell>>;

    /// Back-translate braille to text
    async fn back_translate(&self, cells: &[BrailleCell], table: &BrailleTable) -> Result<String>;

    /// Load table
    async fn load_table(&self, path: &str) -> Result<BrailleTable>;

    /// Get available tables
    async fn available_tables(&self) -> Vec<String>;
}