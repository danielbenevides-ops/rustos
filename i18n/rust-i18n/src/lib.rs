//! rustOS Internationalization Library
//! 
//! Provides unified i18n support with both Fluent and Gettext backends.
//! Supports locale negotiation, pluralization, RTL languages, and more.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]

pub mod fluent_backend;
pub mod gettext_backend;
pub mod locale_manager;
pub mod translation_loader;
pub mod types;
pub mod error;
pub mod rtl;

pub use error::{I18nError, Result};
pub use locale_manager::{LocaleManager, LocaleConfig};
pub use translation_loader::{TranslationLoader, LoadConfig};
pub use types::{LanguageId, Locale, TranslationKey, PluralCategory};
pub use rtl::{RtlManager, RtlConfig, TextAlign, FlexDirection, bidi};

#[cfg(feature = "fluent")]
pub use fluent_backend::FluentBackend;

#[cfg(feature = "gettext")]
pub use gettext_backend::GettextBackend;

use std::sync::Arc;
use unic_langid::LanguageIdentifier;

/// Main i18n context for rustOS
pub struct I18nContext {
    locale_manager: Arc<LocaleManager>,
    translation_loader: Arc<TranslationLoader>,
    #[cfg(feature = "fluent")]
    fluent_backend: Option<Arc<FluentBackend>>,
    #[cfg(feature = "gettext")]
    gettext_backend: Option<Arc<GettextBackend>>,
    config: I18nConfig,
}

/// Configuration for the i18n system
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct I18nConfig {
    /// Default language if none matched
    pub default_language: LanguageId,
    /// Supported languages
    pub supported_languages: Vec<LanguageId>,
    /// Fallback chain for languages
    pub fallback_chain: Vec<LanguageId>,
    /// Path to translation resources
    pub resources_path: std::path::PathBuf,
    /// Enable RTL support
    pub rtl_support: bool,
    /// Enable plural rules
    pub plural_rules: bool,
    /// Cache compiled translations
    pub cache_translations: bool,
    /// Backend preference order
    pub backend_order: Vec<BackendType>,
}

/// Backend type preference
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BackendType {
    Fluent,
    Gettext,
    ICU,
}

impl Default for I18nConfig {
    fn default() -> Self {
        Self {
            default_language: "en-US".parse().unwrap(),
            supported_languages: vec![
                "en-US".parse().unwrap(),
                "ar-SA".parse().unwrap(),
                "zh-CN".parse().unwrap(),
                "zh-TW".parse().unwrap(),
                "cs-CZ".parse().unwrap(),
                "da-DK".parse().unwrap(),
                "nl-NL".parse().unwrap(),
                "en-GB".parse().unwrap(),
                "fi-FI".parse().unwrap(),
                "fr-FR".parse().unwrap(),
                "de-DE".parse().unwrap(),
                "el-GR".parse().unwrap(),
                "he-IL".parse().unwrap(),
                "hi-IN".parse().unwrap(),
                "hu-HU".parse().unwrap(),
                "id-ID".parse().unwrap(),
                "it-IT".parse().unwrap(),
                "ja-JP".parse().unwrap(),
                "ko-KR".parse().unwrap(),
                "nb-NO".parse().unwrap(),
                "pl-PL".parse().unwrap(),
                "pt-PT".parse().unwrap(),
                "pt-BR".parse().unwrap(),
                "ro-RO".parse().unwrap(),
                "ru-RU".parse().unwrap(),
                "sk-SK".parse().unwrap(),
                "sl-SI".parse().unwrap(),
                "es-ES".parse().unwrap(),
                "sv-SE".parse().unwrap(),
                "th-TH".parse().unwrap(),
                "tr-TR".parse().unwrap(),
                "uk-UA".parse().unwrap(),
                "vi-VN".parse().unwrap(),
            ],
            fallback_chain: vec!["en-US".parse().unwrap()],
            resources_path: "/usr/share/rustos/i18n".into(),
            rtl_support: true,
            plural_rules: true,
            cache_translations: true,
            backend_order: vec![BackendType::Fluent, BackendType::Gettext],
        }
    }
}

impl I18nContext {
    /// Create a new i18n context with default configuration
    pub fn new() -> Result<Self> {
        Self::with_config(I18nConfig::default())
    }

    /// Create a new i18n context with custom configuration
    pub fn with_config(config: I18nConfig) -> Result<Self> {
        let locale_manager = Arc::new(LocaleManager::new(config.clone())?);
        let translation_loader = Arc::new(TranslationLoader::new(config.clone())?);

        #[cfg(feature = "fluent")]
        let fluent_backend = Some(Arc::new(FluentBackend::new(config.clone())?));

        #[cfg(feature = "gettext")]
        let gettext_backend = Some(Arc::new(GettextBackend::new(config.clone())?));

        Ok(Self {
            locale_manager,
            translation_loader,
            #[cfg(feature = "fluent")]
            fluent_backend,
            #[cfg(feature = "gettext")]
            gettext_backend,
            config,
        })
    }

    /// Get the locale manager
    pub fn locale_manager(&self) -> &LocaleManager {
        &self.locale_manager
    }

    /// Get the translation loader
    pub fn translation_loader(&self) -> &TranslationLoader {
        &self.translation_loader
    }

    #[cfg(feature = "fluent")]
    pub fn fluent_backend(&self) -> Option<&FluentBackend> {
        self.fluent_backend.as_deref()
    }

    #[cfg(feature = "gettext")]
    pub fn gettext_backend(&self) -> Option<&GettextBackend> {
        self.gettext_backend.as_deref()
    }

    /// Get the current active language
    pub fn current_language(&self) -> LanguageId {
        self.locale_manager.current_language()
    }

    /// Set the current language
    pub fn set_language(&self, lang: LanguageId) -> Result<()> {
        self.locale_manager.set_language(lang)
    }

    /// Negotiate language from a list of preferences
    pub fn negotiate_language(&self, preferences: &[LanguageId]) -> LanguageId {
        self.locale_manager.negotiate(preferences)
    }

    /// Translate a key with the current language
    pub fn translate(&self, key: &TranslationKey, args: &[(&str, &dyn std::fmt::Display)]) -> String {
        self.translate_with_language(key, args, self.current_language())
    }

    /// Translate a key with a specific language
    pub fn translate_with_language(
        &self,
        key: &TranslationKey,
        args: &[(&str, &dyn std::fmt::Display)],
        lang: LanguageId,
    ) -> String {
        // Try backends in order
        for backend_type in &self.config.backend_order {
            match backend_type {
                #[cfg(feature = "fluent")]
                BackendType::Fluent => {
                    if let Some(backend) = &self.fluent_backend {
                        if let Some(result) = backend.translate(key, args, lang) {
                            return result;
                        }
                    }
                }
                #[cfg(feature = "gettext")]
                BackendType::Gettext => {
                    if let Some(backend) = &self.gettext_backend {
                        if let Some(result) = backend.translate(key, args, lang) {
                            return result;
                        }
                    }
                }
                BackendType::ICU => {
                    // ICU backend would go here
                }
            }
        }

        // Fallback to key itself
        key.as_str().to_string()
    }

    /// Translate with plural support
    pub fn translate_plural(
        &self,
        key: &TranslationKey,
        plural_key: &TranslationKey,
        count: usize,
        args: &[(&str, &dyn std::fmt::Display)],
    ) -> String {
        self.translate_plural_with_language(key, plural_key, count, args, self.current_language())
    }

    /// Translate with plural support for specific language
    pub fn translate_plural_with_language(
        &self,
        key: &TranslationKey,
        plural_key: &TranslationKey,
        count: usize,
        args: &[(&str, &dyn std::fmt::Display)],
        lang: LanguageId,
    ) -> String {
        let category = if self.config.plural_rules {
            PluralCategory::for_language(lang, count)
        } else {
            PluralCategory::Other
        };

        let plural_key = match category {
            PluralCategory::Zero => format!("{}_zero", plural_key),
            PluralCategory::One => plural_key.clone(),
            PluralCategory::Two => format!("{}_two", plural_key),
            PluralCategory::Few => format!("{}_few", plural_key),
            PluralCategory::Many => format!("{}_many", plural_key),
            PluralCategory::Other => plural_key.clone(),
        };

        self.translate_with_language(&plural_key, args, lang)
    }

    /// Check if a language is RTL
    pub fn is_rtl(&self, lang: LanguageId) -> bool {
        self.locale_manager.is_rtl(lang)
    }

    /// Get text direction for a language
    pub fn text_direction(&self, lang: LanguageId) -> TextDirection {
        if self.is_rtl(lang) {
            TextDirection::RTL
        } else {
            TextDirection::LTR
        }
    }

    /// Get locale info for a language
    pub fn locale_info(&self, lang: LanguageId) -> Option<LocaleInfo> {
        self.locale_manager.locale_info(lang)
    }

    /// Load translations for a language
    pub async fn load_language(&self, lang: LanguageId) -> Result<()> {
        self.translation_loader.load_language(lang).await
    }

    /// Reload all translations
    pub async fn reload_all(&self) -> Result<()> {
        self.translation_loader.reload_all().await
    }
}

impl Default for I18nContext {
    fn default() -> Self {
        Self::new().expect("Failed to create default I18nContext")
    }
}

/// Text direction for RTL/LTR support
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum TextDirection {
    LTR,
    RTL,
}

/// Locale information
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct LocaleInfo {
    pub language: LanguageId,
    pub display_name: String,
    pub native_name: String,
    pub text_direction: TextDirection,
    pub plural_categories: Vec<PluralCategory>,
    pub scripts: Vec<String>,
    pub territories: Vec<String>,
    pub variants: Vec<String>,
}

/// Macro for creating translation keys
#[macro_export]
macro_rules! t {
    ($key:expr) => {
        $crate::TranslationKey::new($key)
    };
    ($key:expr, $($arg:expr),*) => {
        $crate::TranslationKey::new_with_args($key, &[$($arg),*])
    };
}

/// Macro for plural translation
#[macro_export]
macro_rules! tp {
    ($key:expr, $plural_key:expr, $count:expr) => {
        $crate::TranslationKey::plural($key, $plural_key, $count)
    };
    ($key:expr, $plural_key:expr, $count:expr, $($arg:expr),*) => {
        $crate::TranslationKey::plural_with_args($key, $plural_key, $count, &[$($arg),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = I18nConfig::default();
        assert_eq!(config.default_language.as_str(), "en-US");
        assert!(!config.supported_languages.is_empty());
        assert!(config.rtl_support);
    }

    #[test]
    fn test_context_creation() {
        let ctx = I18nContext::new();
        assert!(ctx.is_ok());
    }

    #[test]
    fn test_language_negotiation() {
        let ctx = I18nContext::new().unwrap();
        let prefs = vec!["fr-FR".parse().unwrap(), "de-DE".parse().unwrap()];
        let negotiated = ctx.negotiate_language(&prefs);
        assert!(ctx.config.supported_languages.contains(&negotiated));
    }
}