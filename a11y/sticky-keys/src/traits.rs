//! Sticky keys traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{StickyKeysEvent, StickyKeysServiceStatus, StickyKeysKeybinding, KeyCombination, KeyEvent, ModifierStatus};

/// Sticky keys manager trait
#[async_trait]
pub trait StickyKeysManager: Send + Sync {
    /// Start the manager
    async fn start(&self) -> Result<()>;

    /// Stop the manager
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> StickyKeysServiceStatus;

    /// Process key event
    async fn process_key(&self, event: KeyEvent) -> Result<Option<KeyEvent>>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(StickyKeysEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Key filter trait
#[async_trait]
pub trait KeyFilter: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::FilterConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Process key event
    async fn process(&self, event: KeyEvent) -> Result<Option<KeyEvent>>;

    /// Add modifier to track
    async fn track_modifier(&self, modifier: &str) -> Result<()>;

    /// Remove modifier from tracking
    async fn untrack_modifier(&self, modifier: &str) -> Result<()>;

    /// Get modifier status
    async fn modifier_status(&self, modifier: &str) -> ModifierStatus;

    /// Set modifier status
    async fn set_modifier_status(&self, modifier: &str, status: ModifierStatus) -> Result<()>;
}

/// Sticky keys trait
#[async_trait]
pub trait StickyKeys: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::StickyKeysFeatureConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Process key event
    async fn process(&self, event: KeyEvent, filter: &dyn KeyFilter) -> Result<Option<KeyEvent>>;

    /// Lock modifier
    async fn lock_modifier(&self, modifier: &str) -> Result<()>;

    /// Unlock modifier
    async fn unlock_modifier(&self, modifier: &str) -> Result<()>;

    /// Unlock all modifiers
    async fn unlock_all(&self) -> Result<()>;

    /// Get modifier status
    async fn modifier_status(&self, modifier: &str) -> ModifierStatus;
}

/// Slow keys trait
#[async_trait]
pub trait SlowKeys: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::SlowKeysFeatureConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Process key event
    async fn process(&self, event: KeyEvent, filter: &dyn KeyFilter) -> Result<Option<KeyEvent>>;

    /// Set delay
    async fn set_delay(&self, delay: u32) -> Result<()>;

    /// Get delay
    async fn delay(&self) -> u32;
}

/// Bounce keys trait
#[async_trait]
pub trait BounceKeys: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::BounceKeysFeatureConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Process key event
    async fn process(&self, event: KeyEvent, filter: &dyn KeyFilter) -> Result<Option<KeyEvent>>;

    /// Set delay
    async fn set_delay(&self, delay: u32) -> Result<()>;

    /// Get delay
    async fn delay(&self) -> u32;
}