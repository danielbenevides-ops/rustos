//! Text to sign language translation

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{Sign, SignLanguage};
use crate::config::TextToSignConfig;
use crate::sign_dictionary::SignDictionary;
use crate::traits::TextToSign;
use tracing::{debug, info};

/// Text to sign translator
pub struct TextToSignImpl {
    config: Arc<RwLock<TextToSignConfig>>,
    dictionary: Arc<SignDictionaryImpl>,
    running: Arc<RwLock<bool>>,
}

impl TextToSignImpl {
    /// Create a new text-to-sign translator
    pub fn new(dictionary: Arc<SignDictionaryImpl>) -> Self {
        Self {
            config: Arc::new(RwLock::new(TextToSignConfig::default())),
            dictionary,
            running: Arc::new(RwLock::new(false)),
        }
    }
}

#[async_trait::async_trait]
impl TextToSign for TextToSignImpl {
    async fn initialize(&self, config: &TextToSignConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Text-to-sign initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Text-to-sign started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Text-to-sign stopped");
        Ok(())
    }

    async fn translate(&self, text: &str) -> Result<Vec<Sign>> {
        if !*self.running.read().await {
            return Ok(vec![]);
        }

        let config = self.config.read().await;
        let sign_language = config.sign_language;
        let fingerspell_unknown = config.fingerspell_unknown;
        let speed = config.speed;
        drop(config);

        let mut signs = Vec::new();
        let words: Vec<&str> = text.split_whitespace().collect();
        
        for word in words {
            // Clean word
            let clean_word = word.trim_matches(|c: char| !c.is_alphanumeric());
            if clean_word.is_empty() {
                continue;
            }

            // Look up in dictionary
            if let Ok(Some(sign)) = self.dictionary.lookup(clean_word).await {
                signs.push(sign);
            } else if fingerspell_unknown {
                // Fingerspell unknown word
                let fingerspelled = self.fingerspell(clean_word).await?;
                signs.extend(fingerspelled);
            }
            
            // Add transition delay based on speed
            if !signs.is_empty() {
                let delay = (60000 / speed as u32) as u64; // ms per word
                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
            }
        }

        Ok(signs)
    }

    async fn set_sign_language(&self, language: SignLanguage) -> Result<()> {
        self.config.write().await.sign_language = language;
        Ok(())
    }

    async fn sign_language(&self) -> SignLanguage {
        self.config.read().await.sign_language
    }

    async fn set_fingerspell(&self, enabled: bool) -> Result<()> {
        self.config.write().await.fingerspell_unknown = enabled;
        Ok(())
    }

    async fn set_speed(&self, wpm: u32) -> Result<()> {
        self.config.write().await.speed = wpm;
        Ok(())
    }
}

impl TextToSignImpl {
    /// Fingerspell a word
    async fn fingerspell(&self, word: &str) -> Result<Vec<Sign>> {
        let mut signs = Vec::new();
        
        for ch in word.chars() {
            if ch.is_alphabetic() {
                let letter = ch.to_uppercase().to_string();
                if let Ok(Some(sign)) = self.dictionary.lookup(&letter).await {
                    signs.push(sign);
                }
            }
        }
        
        Ok(signs)
    }
}