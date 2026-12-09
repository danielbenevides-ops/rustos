//! Sign language traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{SignLanguageEvent, SignLanguageStatus, SignLanguageKeybinding, KeyCombination, Sign, SignLanguage};

/// Sign language avatar trait
#[async_trait]
pub trait SignLanguageAvatar: Send + Sync {
    /// Start the avatar
    async fn start(&self) -> Result<()>;

    /// Stop the avatar
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> SignLanguageStatus;

    /// Translate text to signs
    async fn translate(&self, text: &str) -> Result<Vec<Sign>>;

    /// Queue signs for animation
    async fn queue_signs(&self, signs: Vec<Sign>) -> Result<()>;

    /// Clear queue
    async fn clear_queue(&self) -> Result<()>;

    /// Set animation speed
    async fn set_speed(&self, speed: f32) -> Result<()>;

    /// Set model
    async fn set_model(&self, model: &str) -> Result<()>;

    /// Set position
    async fn set_position(&self, position: &str) -> Result<()>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(SignLanguageEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Avatar renderer trait
#[async_trait]
pub trait AvatarRenderer: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::AvatarConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Render sign
    async fn render_sign(&self, sign: &Sign) -> Result<()>;

    /// Set model
    async fn set_model(&self, model: &str) -> Result<()>;

    /// Set position
    async fn set_position(&self, position: &crate::config::AvatarPosition) -> Result<()>;

    /// Set scale
    async fn set_scale(&self, scale: f32) -> Result<()>;

    /// Set skin tone
    async fn set_skin_tone(&self, tone: &crate::config::SkinTone) -> Result<()>;
}

/// Sign dictionary trait
#[async_trait]
pub trait SignDictionary: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::DictionaryConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Look up sign
    async fn lookup(&self, gloss: &str) -> Result<Option<Sign>>;

    /// Add sign
    async fn add_sign(&self, sign: Sign) -> Result<()>;

    /// Remove sign
    async fn remove_sign(&self, gloss: &str) -> Result<()>;

    /// Get all signs
    async fn all_signs(&self) -> Vec<Sign>;

    /// Search signs
    async fn search(&self, query: &str) -> Vec<Sign>;
}

/// Text-to-sign trait
#[async_trait]
pub trait TextToSign: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::TextToSignConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Translate text to signs
    async fn translate(&self, text: &str) -> Result<Vec<Sign>>;

    /// Set sign language
    async fn set_sign_language(&self, language: SignLanguage) -> Result<()>;

    /// Get sign language
    async fn sign_language(&self) -> SignLanguage;

    /// Set fingerspelling
    async fn set_fingerspell(&self, enabled: bool) -> Result<()>;

    /// Set speed
    async fn set_speed(&self, wpm: u32) -> Result<()>;
}