//! Core types for rustOS i18n

use std::fmt;
use std::str::FromStr;
use unic_langid::LanguageIdentifier;
use serde::{Deserialize, Serialize};

/// Language identifier wrapper
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LanguageId(pub LanguageIdentifier);

impl LanguageId {
    /// Create a new LanguageId from a string
    pub fn new(lang: &str) -> Result<Self, unic_langid::parser::LanguageIdentifierParserError> {
        lang.parse().map(Self)
    }

    /// Get the language subtag
    pub fn language(&self) -> &str {
        self.0.language.as_str()
    }

    /// Get the script subtag if present
    pub fn script(&self) -> Option<&str> {
        self.0.script.map(|s| s.as_str())
    }

    /// Get the region subtag if present
    pub fn region(&self) -> Option<&str> {
        self.0.region.map(|r| r.as_str())
    }

    /// Get the variants
    pub fn variants(&self) -> Vec<&str> {
        self.0.variants.iter().map(|v| v.as_str()).collect()
    }

    /// Get the base language (without region/script)
    pub fn base_language(&self) -> String {
        self.0.language.to_string()
    }

    /// Check if this language matches another (ignoring region/script)
    pub fn matches(&self, other: &LanguageId) -> bool {
        self.0.language == other.0.language
    }

    /// Get the string representation
    pub fn as_str(&self) -> String {
        self.0.to_string()
    }
}

impl FromStr for LanguageId {
    type Err = unic_langid::parser::LanguageIdentifierParserError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(Self)
    }
}

impl fmt::Display for LanguageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<LanguageIdentifier> for LanguageId {
    fn from(id: LanguageIdentifier) -> Self {
        Self(id)
    }
}

impl From<LanguageId> for LanguageIdentifier {
    fn from(id: LanguageId) -> Self {
        id.0
    }
}

/// Locale configuration
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locale {
    pub language: LanguageId,
    pub scripts: Vec<String>,
    pub territory: Option<String>,
    pub variants: Vec<String>,
    pub extensions: Vec<String>,
}

impl Locale {
    /// Create a new locale from language ID
    pub fn new(language: LanguageId) -> Self {
        Self {
            language,
            scripts: Vec::new(),
            territory: None,
            variants: Vec::new(),
            extensions: Vec::new(),
        }
    }

    /// Create from BCP47 string
    pub fn from_bcp47(bcp47: &str) -> Result<Self, unic_langid::parser::LanguageIdentifierParserError> {
        let lang: LanguageId = bcp47.parse()?;
        Ok(Self::new(lang))
    }

    /// Get BCP47 representation
    pub fn to_bcp47(&self) -> String {
        let mut result = self.language.to_string();
        
        for script in &self.scripts {
            result.push('-');
            result.push_str(script);
        }
        
        if let Some(territory) = &self.territory {
            result.push('-');
            result.push_str(territory);
        }
        
        for variant in &self.variants {
            result.push('-');
            result.push_str(variant);
        }
        
        for ext in &self.extensions {
            result.push('-');
            result.push_str(ext);
        }
        
        result
    }
}

/// Translation key
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TranslationKey {
    key: String,
    context: Option<String>,
    args: Vec<(String, String)>,
}

impl TranslationKey {
    /// Create a new translation key
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_string(),
            context: None,
            args: Vec::new(),
        }
    }

    /// Create with context
    pub fn with_context(key: &str, context: &str) -> Self {
        Self {
            key: key.to_string(),
            context: Some(context.to_string()),
            args: Vec::new(),
        }
    }

    /// Create with arguments
    pub fn new_with_args(key: &str, args: &[(&str, &dyn fmt::Display)]) -> Self {
        Self {
            key: key.to_string(),
            context: None,
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    /// Create plural key
    pub fn plural(singular: &str, plural: &str, count: usize) -> Self {
        let category = PluralCategory::for_language(count, "en-US".parse().unwrap());
        let key = match category {
            PluralCategory::One => singular,
            _ => plural,
        };
        Self::new(key)
    }

    /// Create plural key with args
    pub fn plural_with_args(
        singular: &str,
        plural: &str,
        count: usize,
        args: &[(&str, &dyn fmt::Display)],
    ) -> Self {
        let mut key = Self::plural(singular, plural, count);
        key.args = args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        key
    }

    /// Get the key string
    pub fn as_str(&self) -> &str {
        &self.key
    }

    /// Get the context
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// Get arguments
    pub fn args(&self) -> &[(String, String)] {
        &self.args
    }

    /// Set context
    pub fn set_context(&mut self, context: &str) {
        self.context = Some(context.to_string());
    }

    /// Add argument
    pub fn add_arg(&mut self, key: &str, value: &dyn fmt::Display) {
        self.args.push((key.to_string(), value.to_string()));
    }
}

impl fmt::Display for TranslationKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.key)
    }
}

impl From<&str> for TranslationKey {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for TranslationKey {
    fn from(s: String) -> Self {
        Self::new(&s)
    }
}

/// Plural categories per CLDR
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    /// Get plural category for a language and count
    pub fn for_language(lang: LanguageId, count: usize) -> Self {
        let lang_str = lang.language();
        
        // Simplified plural rules - in production use icu_plurals
        match lang_str {
            // One form only
            "zh" | "ja" | "ko" | "th" | "vi" | "id" | "ms" => PluralCategory::Other,
            
            // Two forms (singular/plural)
            "en" | "de" | "nl" | "sv" | "da" | "no" | "nn" | "nb" | "fa" | "hi" | "hu" | "tr" | "fi" | "et" | "eu" => {
                if count == 1 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            
            // Three forms
            "fr" | "pt" | "es" | "it" | "ca" | "oc" | "an" | "gl" | "eu" => {
                if count == 0 || count == 1 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            
            // Polish: one, few, many, other
            "pl" => {
                if count == 1 {
                    PluralCategory::One
                } else if (2..=4).contains(&(count % 10)) && !(12..=14).contains(&(count % 100)) {
                    PluralCategory::Few
                } else if (0..=1).contains(&(count % 10)) || (5..=9).contains(&(count % 10)) || (12..=14).contains(&(count % 100)) {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            
            // Russian, Ukrainian, Serbian, etc.
            "ru" | "uk" | "sr" | "hr" | "bs" | "sh" => {
                let mod10 = count % 10;
                let mod100 = count % 100;
                if mod10 == 1 && mod100 != 11 {
                    PluralCategory::One
                } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
                    PluralCategory::Few
                } else if mod10 == 0 || (5..=9).contains(&mod10) || (11..=14).contains(&mod100) {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            
            // Czech, Slovak
            "cs" | "sk" => {
                if count == 1 {
                    PluralCategory::One
                } else if (2..=4).contains(&count) {
                    PluralCategory::Few
                } else {
                    PluralCategory::Many
                }
            }
            
            // Slovenian
            "sl" => {
                let mod100 = count % 100;
                if mod100 == 1 {
                    PluralCategory::One
                } else if mod100 == 2 {
                    PluralCategory::Two
                } else if (3..=4).contains(&mod100) {
                    PluralCategory::Few
                } else {
                    PluralCategory::Other
                }
            }
            
            // Arabic
            "ar" => {
                let mod100 = count % 100;
                if count == 0 {
                    PluralCategory::Zero
                } else if count == 1 {
                    PluralCategory::One
                } else if count == 2 {
                    PluralCategory::Two
                } else if (3..=10).contains(&mod100) {
                    PluralCategory::Few
                } else if (11..=99).contains(&mod100) {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            
            // Hebrew
            "he" => {
                if count == 1 {
                    PluralCategory::One
                } else if count == 2 {
                    PluralCategory::Two
                } else {
                    PluralCategory::Other
                }
            }
            
            // Lithuanian
            "lt" => {
                let mod10 = count % 10;
                let mod100 = count % 100;
                if mod10 == 1 && mod100 != 11 {
                    PluralCategory::One
                } else if (2..=9).contains(&mod10) && !(12..=19).contains(&mod100) {
                    PluralCategory::Few
                } else {
                    PluralCategory::Other
                }
            }
            
            // Default: two forms
            _ => {
                if count == 1 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
        }
    }

    /// Get all categories for a language
    pub fn categories_for_language(lang: LanguageId) -> Vec<PluralCategory> {
        let lang_str = lang.language();
        
        match lang_str {
            "zh" | "ja" | "ko" | "th" | "vi" | "id" | "ms" => vec![PluralCategory::Other],
            "en" | "de" | "nl" | "sv" | "da" | "no" | "nn" | "nb" | "fa" | "hi" | "hu" | "tr" | "fi" | "et" => {
                vec![PluralCategory::One, PluralCategory::Other]
            }
            "fr" | "pt" | "es" | "it" | "ca" | "oc" | "an" | "gl" => {
                vec![PluralCategory::One, PluralCategory::Other]
            }
            "pl" => vec![PluralCategory::One, PluralCategory::Few, PluralCategory::Many, PluralCategory::Other],
            "ru" | "uk" | "sr" | "hr" | "bs" | "sh" => vec![PluralCategory::One, PluralCategory::Few, PluralCategory::Many, PluralCategory::Other],
            "cs" | "sk" => vec![PluralCategory::One, PluralCategory::Few, PluralCategory::Many],
            "sl" => vec![PluralCategory::One, PluralCategory::Two, PluralCategory::Few, PluralCategory::Other],
            "ar" => vec![PluralCategory::Zero, PluralCategory::One, PluralCategory::Two, PluralCategory::Few, PluralCategory::Many, PluralCategory::Other],
            "he" => vec![PluralCategory::One, PluralCategory::Two, PluralCategory::Other],
            "lt" => vec![PluralCategory::One, PluralCategory::Few, PluralCategory::Other],
            _ => vec![PluralCategory::One, PluralCategory::Other],
        }
    }
}

impl fmt::Display for PluralCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluralCategory::Zero => write!(f, "zero"),
            PluralCategory::One => write!(f, "one"),
            PluralCategory::Two => write!(f, "two"),
            PluralCategory::Few => write!(f, "few"),
            PluralCategory::Many => write!(f, "many"),
            PluralCategory::Other => write!(f, "other"),
        }
    }
}

/// Text direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextDirection {
    LTR,
    RTL,
    TTB,  // Top-to-bottom (for Mongolian, etc.)
}

impl TextDirection {
    /// Get direction for a language
    pub fn for_language(lang: LanguageId) -> Self {
        let rtl_languages = [
            "ar", "he", "fa", "ur", "ps", "sd", "ku", "yi", "dv", "ha", "arq", "azb", "ckb",
        ];
        
        if rtl_languages.contains(&lang.language()) {
            TextDirection::RTL
        } else {
            TextDirection::LTR
        }
    }
}

impl Default for TextDirection {
    fn default() -> Self {
        TextDirection::LTR
    }
}

impl fmt::Display for TextDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextDirection::LTR => write!(f, "ltr"),
            TextDirection::RTL => write!(f, "rtl"),
            TextDirection::TTB => write!(f, "ttb"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_id() {
        let lang: LanguageId = "en-US".parse().unwrap();
        assert_eq!(lang.language(), "en");
        assert_eq!(lang.region(), Some("US"));
    }

    #[test]
    fn test_plural_categories() {
        let en: LanguageId = "en-US".parse().unwrap();
        assert_eq!(PluralCategory::for_language(en, 1), PluralCategory::One);
        assert_eq!(PluralCategory::for_language(en, 2), PluralCategory::Other);
        
        let ar: LanguageId = "ar-SA".parse().unwrap();
        assert_eq!(PluralCategory::for_language(ar, 0), PluralCategory::Zero);
        assert_eq!(PluralCategory::for_language(ar, 1), PluralCategory::One);
        assert_eq!(PluralCategory::for_language(ar, 2), PluralCategory::Two);
        assert_eq!(PluralCategory::for_language(ar, 3), PluralCategory::Few);
        assert_eq!(PluralCategory::for_language(ar, 11), PluralCategory::Many);
        assert_eq!(PluralCategory::for_language(ar, 100), PluralCategory::Other);
    }

    #[test]
    fn test_text_direction() {
        let en: LanguageId = "en-US".parse().unwrap();
        let ar: LanguageId = "ar-SA".parse().unwrap();
        let he: LanguageId = "he-IL".parse().unwrap();
        
        assert_eq!(TextDirection::for_language(en), TextDirection::LTR);
        assert_eq!(TextDirection::for_language(ar), TextDirection::RTL);
        assert_eq!(TextDirection::for_language(he), TextDirection::RTL);
    }

    #[test]
    fn test_translation_key() {
        let key = TranslationKey::new("hello");
        assert_eq!(key.as_str(), "hello");
        
        let key_with_ctx = TranslationKey::with_context("hello", "greeting");
        assert_eq!(key_with_ctx.context(), Some("greeting"));
    }
}