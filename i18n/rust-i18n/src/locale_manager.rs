//! Locale management for rustOS i18n

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use unic_langid::LanguageIdentifier;
use serde::{Deserialize, Serialize};

use crate::types::{LanguageId, Locale, LocaleInfo, TextDirection, PluralCategory};
use crate::error::{I18nError, Result};

/// Configuration for locale manager
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocaleConfig {
    /// Default language
    pub default_language: LanguageId,
    /// Supported languages
    pub supported_languages: Vec<LanguageId>,
    /// Fallback chain
    pub fallback_chain: Vec<LanguageId>,
    /// Enable RTL support
    pub rtl_support: bool,
    /// Enable plural rules
    pub plural_rules: bool,
}

impl Default for LocaleConfig {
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
            rtl_support: true,
            plural_rules: true,
        }
    }
}

/// Locale manager handles language negotiation and locale information
pub struct LocaleManager {
    config: LocaleConfig,
    current_language: RwLock<LanguageId>,
    locale_cache: RwLock<HashMap<LanguageId, LocaleInfo>>,
}

impl LocaleManager {
    /// Create a new locale manager
    pub fn new(config: LocaleConfig) -> Result<Self> {
        // Validate default language is supported
        if !config.supported_languages.contains(&config.default_language) {
            return Err(I18nError::config_error(
                "Default language not in supported languages"
            ));
        }

        let manager = Self {
            config,
            current_language: RwLock::new(LanguageId::from("en-US".parse::<LanguageIdentifier>().unwrap())),
            locale_cache: RwLock::new(HashMap::new()),
        };

        // Pre-populate locale cache
        manager.populate_cache();

        Ok(manager)
    }

    /// Populate locale info cache
    fn populate_cache(&self) {
        let mut cache = self.locale_cache.write().unwrap();
        
        for lang in &self.config.supported_languages {
            let info = self.build_locale_info(lang);
            cache.insert(lang.clone(), info);
        }
    }

    /// Build locale info for a language
    fn build_locale_info(&self, lang: &LanguageId) -> LocaleInfo {
        let text_direction = if self.config.rtl_support {
            TextDirection::for_language(lang.clone())
        } else {
            TextDirection::LTR
        };

        let plural_categories = if self.config.plural_rules {
            PluralCategory::categories_for_language(lang.clone())
        } else {
            vec![PluralCategory::Other]
        };

        // Get display names from locale data
        let (display_name, native_name) = self.get_language_names(lang);

        LocaleInfo {
            language: lang.clone(),
            display_name,
            native_name,
            text_direction,
            plural_categories,
            scripts: self.get_scripts(lang),
            territories: self.get_territories(lang),
            variants: self.get_variants(lang),
        }
    }

    /// Get language display names
    fn get_language_names(&self, lang: &LanguageId) -> (String, String) {
        let lang_code = lang.language();
        let region = lang.region().unwrap_or("");

        let display_names: HashMap<&str, (&str, &str)> = [
            ("en", ("English", "English")),
            ("ar", ("Arabic", "العربية")),
            ("zh", ("Chinese", "中文")),
            ("cs", ("Czech", "Čeština")),
            ("da", ("Danish", "Dansk")),
            ("nl", ("Dutch", "Nederlands")),
            ("fi", ("Finnish", "Suomi")),
            ("fr", ("French", "Français")),
            ("de", ("German", "Deutsch")),
            ("el", ("Greek", "Ελληνικά")),
            ("he", ("Hebrew", "עברית")),
            ("hi", ("Hindi", "हिन्दी")),
            ("hu", ("Hungarian", "Magyar")),
            ("id", ("Indonesian", "Bahasa Indonesia")),
            ("it", ("Italian", "Italiano")),
            ("ja", ("Japanese", "日本語")),
            ("ko", ("Korean", "한국어")),
            ("nb", ("Norwegian Bokmål", "Norsk bokmål")),
            ("pl", ("Polish", "Polski")),
            ("pt", ("Portuguese", "Português")),
            ("ro", ("Romanian", "Română")),
            ("ru", ("Russian", "Русский")),
            ("sk", ("Slovak", "Slovenčina")),
            ("sl", ("Slovenian", "Slovenščina")),
            ("es", ("Spanish", "Español")),
            ("sv", ("Swedish", "Svenska")),
            ("th", ("Thai", "ไทย")),
            ("tr", ("Turkish", "Türkçe")),
            ("uk", ("Ukrainian", "Українська")),
            ("vi", ("Vietnamese", "Tiếng Việt")),
        ].into_iter().collect();

        if let Some((display, native)) = display_names.get(lang_code) {
            let display_name = if !region.is_empty() {
                format!("{} ({})", display, region)
            } else {
                display.to_string()
            };
            (display_name, native.to_string())
        } else {
            (lang_code.to_string(), lang_code.to_string())
        }
    }

    /// Get scripts for a language
    fn get_scripts(&self, lang: &LanguageId) -> Vec<String> {
        let script_map: HashMap<&str, Vec<&str>> = [
            ("ar", vec!["Arab"]),
            ("he", vec!["Hebr"]),
            ("zh", vec!["Hans", "Hant"]),
            ("ja", vec!["Jpan"]),
            ("ko", vec!["Kore"]),
            ("hi", vec!["Deva"]),
            ("th", vec!["Thai"]),
            ("el", vec!["Grek"]),
            ("ru", vec!["Cyrl"]),
            ("uk", vec!["Cyrl"]),
            ("sr", vec!["Cyrl", "Latn"]),
        ].into_iter().collect();

        if let Some(scripts) = script_map.get(lang.language()) {
            scripts.iter().map(|s| s.to_string()).collect()
        } else if let Some(script) = lang.script() {
            vec![script.to_string()]
        } else {
            vec!["Latn".to_string()]
        }
    }

    /// Get territories for a language
    fn get_territories(&self, lang: &LanguageId) -> Vec<String> {
        if let Some(region) = lang.region() {
            vec![region.to_string()]
        } else {
            let territory_map: HashMap<&str, Vec<&str>> = [
                ("en", vec!["US", "GB", "CA", "AU", "NZ", "IE", "ZA", "IN", "SG", "HK"]),
                ("ar", vec!["SA", "AE", "EG", "DZ", "MA", "TN", "LY", "JO", "LB", "SY", "IQ", "KW", "QA", "BH", "OM", "YE", "PS"]),
                ("zh", vec!["CN", "TW", "HK", "MO", "SG", "MY"]),
                ("fr", vec!["FR", "CA", "BE", "CH", "LU", "MC"]),
                ("de", vec!["DE", "AT", "CH", "BE", "LU", "LI"]),
                ("es", vec!["ES", "MX", "AR", "CO", "PE", "VE", "CL", "EC", "GT", "CU", "BO", "DO", "HN", "PY", "SV", "NI", "CR", "PA", "UY", "PR", "US"]),
                ("pt", vec!["PT", "BR", "AO", "MZ", "CV", "GW", "ST", "TL"]),
            ].into_iter().collect();

            territory_map.get(lang.language())
                .map(|t| t.iter().map(|s| s.to_string()).collect())
                .unwrap_or_default()
        }
    }

    /// Get variants for a language
    fn get_variants(&self, lang: &LanguageId) -> Vec<String> {
        lang.variants().iter().map(|v| v.to_string()).collect()
    }

    /// Get current language
    pub fn current_language(&self) -> LanguageId {
        self.current_language.read().unwrap().clone()
    }

    /// Set current language
    pub fn set_language(&self, lang: LanguageId) -> Result<()> {
        if !self.config.supported_languages.contains(&lang) {
            // Check if base language is supported
            let base_match = self.config.supported_languages.iter().any(|l| l.matches(&lang));
            if !base_match {
                return Err(I18nError::unsupported_language(&lang.to_string()));
            }
        }
        *self.current_language.write().unwrap() = lang;
        Ok(())
    }

    /// Negotiate language from preferences
    pub fn negotiate(&self, preferences: &[LanguageId]) -> LanguageId {
        for pref in preferences {
            // Exact match
            if self.config.supported_languages.contains(pref) {
                return pref.clone();
            }
            // Base language match
            for supported in &self.config.supported_languages {
                if supported.matches(pref) {
                    return supported.clone();
                }
            }
        }
        // Fallback chain
        for fallback in &self.config.fallback_chain {
            if self.config.supported_languages.contains(fallback) {
                return fallback.clone();
            }
        }
        // Default
        self.config.default_language.clone()
    }

    /// Check if language is RTL
    pub fn is_rtl(&self, lang: LanguageId) -> bool {
        if !self.config.rtl_support {
            return false;
        }
        matches!(TextDirection::for_language(lang), TextDirection::RTL)
    }

    /// Get locale info for a language
    pub fn locale_info(&self, lang: LanguageId) -> Option<LocaleInfo> {
        let cache = self.locale_cache.read().unwrap();
        cache.get(&lang).cloned()
    }

    /// Get all supported languages
    pub fn supported_languages(&self) -> &[LanguageId] {
        &self.config.supported_languages
    }

    /// Get default language
    pub fn default_language(&self) -> &LanguageId {
        &self.config.default_language
    }

    /// Get fallback chain
    pub fn fallback_chain(&self) -> &[LanguageId] {
        &self.config.fallback_chain
    }

    /// Check if language is supported
    pub fn is_supported(&self, lang: &LanguageId) -> bool {
        self.config.supported_languages.contains(lang) ||
        self.config.supported_languages.iter().any(|l| l.matches(lang))
    }

    /// Get locale for a language
    pub fn get_locale(&self, lang: LanguageId) -> Locale {
        Locale::new(lang)
    }

    /// Get plural categories for a language
    pub fn plural_categories(&self, lang: LanguageId) -> Vec<PluralCategory> {
        if self.config.plural_rules {
            PluralCategory::categories_for_language(lang)
        } else {
            vec![PluralCategory::Other]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locale_manager() {
        let config = LocaleConfig::default();
        let manager = LocaleManager::new(config).unwrap();
        
        assert_eq!(manager.current_language().as_str(), "en-US");
        assert!(manager.is_supported(&"fr-FR".parse().unwrap()));
        assert!(!manager.is_supported(&"xx-YY".parse().unwrap()));
    }

    #[test]
    fn test_language_negotiation() {
        let config = LocaleConfig::default();
        let manager = LocaleManager::new(config).unwrap();
        
        let prefs = vec!["fr-FR".parse().unwrap(), "de-DE".parse().unwrap()];
        let negotiated = manager.negotiate(&prefs);
        assert_eq!(negotiated.as_str(), "fr-FR");
    }

    #[test]
    fn test_rtl_detection() {
        let config = LocaleConfig::default();
        let manager = LocaleManager::new(config).unwrap();
        
        assert!(manager.is_rtl("ar-SA".parse().unwrap()));
        assert!(manager.is_rtl("he-IL".parse().unwrap()));
        assert!(!manager.is_rtl("en-US".parse().unwrap()));
    }

    #[test]
    fn test_locale_info() {
        let config = LocaleConfig::default();
        let manager = LocaleManager::new(config).unwrap();
        
        let info = manager.locale_info("ar-SA".parse().unwrap()).unwrap();
        assert_eq!(info.text_direction, TextDirection::RTL);
        assert!(!info.plural_categories.is_empty());
    }
}