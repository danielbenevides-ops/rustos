//! RTL (Right-to-Left) language support for rustOS i18n

use crate::types::{LanguageId, TextDirection};
use crate::error::{I18nError, Result};
use std::collections::HashMap;
use unicode_bidi::{BidiClass, BidiInfo, Paragraph};

/// RTL language manager
pub struct RtlManager {
    rtl_languages: HashMap<String, RtlConfig>,
    default_config: RtlConfig,
}

/// RTL configuration for a language
#[derive(Debug, Clone)]
pub struct RtlConfig {
    pub language: String,
    pub direction: TextDirection,
    pub mirror_ui: bool,
    pub mirror_icons: bool,
    pub text_align: TextAlign,
    pub flex_direction: FlexDirection,
}

/// Text alignment for RTL
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
}

/// Flex direction for RTL
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

impl RtlManager {
    /// Create a new RTL manager
    pub fn new() -> Self {
        let mut manager = Self {
            rtl_languages: HashMap::new(),
            default_config: RtlConfig {
                language: "en".to_string(),
                direction: TextDirection::LTR,
                mirror_ui: false,
                mirror_icons: false,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::Row,
            },
        };

        manager.init_rtl_languages();
        manager
    }

    /// Initialize RTL language configurations
    fn init_rtl_languages(&mut self) {
        // Arabic variants
        for lang in &["ar", "ar_SA", "ar_AE", "ar_EG", "ar_DZ", "ar_MA", "ar_TN", "ar_LY", "ar_JO", "ar_LB", "ar_SY", "ar_IQ", "ar_KW", "ar_QA", "ar_BH", "ar_OM", "ar_YE", "ar_PS"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Hebrew
        for lang in &["he", "he_IL"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Persian/Farsi
        for lang in &["fa", "fa_IR", "fa_AF"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Urdu
        for lang in &["ur", "ur_PK", "ur_IN"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Pashto
        for lang in &["ps", "ps_AF", "ps_PK"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Sindhi
        for lang in &["sd", "sd_PK", "sd_IN"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Kurdish (Arabic script)
        for lang in &["ku", "ku_IQ", "ku_IR", "ku_SY", "ku_TR"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Uyghur
        for lang in &["ug", "ug_CN"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Yiddish
        for lang in &["yi", "yi_IL", "yi_US"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Divehi
        for lang in &["dv", "dv_MV"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Hausa (Ajami script)
        for lang in &["ha", "ha_NG", "ha_NE", "ha_GH"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Algerian Arabic
        for lang in &["arq", "arq_DZ"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // South Azerbaijani (Arabic script)
        for lang in &["azb", "azb_IR"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }

        // Central Kurdish (Sorani)
        for lang in &["ckb", "ckb_IQ", "ckb_IR"] {
            self.rtl_languages.insert(lang.to_string(), RtlConfig {
                language: lang.to_string(),
                direction: TextDirection::RTL,
                mirror_ui: true,
                mirror_icons: true,
                text_align: TextAlign::Start,
                flex_direction: FlexDirection::RowReverse,
            });
        }
    }

    /// Check if a language is RTL
    pub fn is_rtl(&self, lang: &LanguageId) -> bool {
        let lang_str = lang.language();
        self.rtl_languages.contains_key(lang_str)
    }

    /// Get RTL config for a language
    pub fn get_config(&self, lang: &LanguageId) -> &RtlConfig {
        let lang_str = lang.language();
        self.rtl_languages.get(lang_str).unwrap_or(&self.default_config)
    }

    /// Get text direction for a language
    pub fn get_direction(&self, lang: &LanguageId) -> TextDirection {
        self.get_config(lang).direction
    }

    /// Get CSS direction value
    pub fn css_direction(&self, lang: &LanguageId) -> &'static str {
        match self.get_direction(lang) {
            TextDirection::RTL => "rtl",
            TextDirection::LTR => "ltr",
            TextDirection::TTB => "vertical-rl",
        }
    }

    /// Get CSS text-align value
    pub fn css_text_align(&self, lang: &LanguageId) -> &'static str {
        match self.get_config(lang).text_align {
            TextAlign::Start => "start",
            TextAlign::End => "end",
            TextAlign::Left => "left",
            TextAlign::Right => "right",
            TextAlign::Center => "center",
            TextAlign::Justify => "justify",
        }
    }

    /// Get CSS flex-direction value
    pub fn css_flex_direction(&self, lang: &LanguageId) -> &'static str {
        match self.get_config(lang).flex_direction {
            FlexDirection::Row => "row",
            FlexDirection::RowReverse => "row-reverse",
            FlexDirection::Column => "column",
            FlexDirection::ColumnReverse => "column-reverse",
        }
    }

    /// Get CSS writing-mode value
    pub fn css_writing_mode(&self, lang: &LanguageId) -> &'static str {
        match self.get_direction(lang) {
            TextDirection::TTB => "vertical-rl",
            _ => "horizontal-tb",
        }
    }

    /// Generate CSS for RTL support
    pub fn generate_css(&self, lang: &LanguageId) -> String {
        let config = self.get_config(lang);
        let dir = self.css_direction(lang);
        
        format!(
            r#"/* RTL support for {} */
:root {{
    --direction: {};
    --text-align: {};
    --flex-direction: {};
    --writing-mode: {};
}}

[dir="rtl"] {{
    direction: rtl;
    text-align: right;
}}

[dir="ltr"] {{
    direction: ltr;
    text-align: left;
}}

/* Mirror UI elements for RTL */
.rtl-mirror {{
    transform: scaleX(-1);
}}

/* Don't mirror these elements */
.no-rtl-mirror img,
.no-rtl-mirror video,
.no-rtl-mirror canvas,
.no-rtl-mirror .icon {{
    transform: scaleX(1);
}}

/* Logical properties for RTL-aware layouts */
.rtl-aware {{
    margin-inline-start: var(--margin-start, 0);
    margin-inline-end: var(--margin-end, 0);
    padding-inline-start: var(--padding-start, 0);
    padding-inline-end: var(--padding-end, 0);
    border-inline-start: var(--border-start, none);
    border-inline-end: var(--border-end, none);
    text-align: var(--text-align, start);
}}

/* Flexbox RTL */
.flex-rtl {{
    flex-direction: var(--flex-direction, row);
}}

/* Grid RTL */
.grid-rtl {{
    direction: var(--direction, ltr);
}}

/* Form elements RTL */
input[dir="rtl"],
textarea[dir="rtl"],
select[dir="rtl"] {{
    text-align: right;
    direction: rtl;
}}

/* Table RTL */
table[dir="rtl"] {{
    direction: rtl;
}}

/* Dialog RTL */
.dialog-rtl {{
    --margin-start: 1rem;
    --margin-end: 0;
    --padding-start: 1rem;
    --padding-end: 0;
}}"#,
            lang, dir, self.css_text_align(lang), self.css_flex_direction(lang), self.css_writing_mode(lang)
        )
    }

    /// Apply RTL to a string using Unicode BiDi algorithm
    pub fn apply_bidi(&self, text: &str, lang: &LanguageId) -> String {
        if !self.is_rtl(lang) {
            return text.to_string();
        }

        // Use unicode-bidi for proper BiDi handling
        let paragraph = Paragraph::new(text, None);
        let visual_runs = paragraph.visual_runs();
        
        let mut result = String::new();
        for run in visual_runs {
            let slice = &text[run.byte_range()];
            result.push_str(slice);
        }
        
        result
    }

    /// Get mirror status for UI elements
    pub fn should_mirror_ui(&self, lang: &LanguageId) -> bool {
        self.get_config(lang).mirror_ui
    }

    /// Get mirror status for icons
    pub fn should_mirror_icons(&self, lang: &LanguageId) -> bool {
        self.get_config(lang).mirror_icons
    }

    /// Get all RTL languages
    pub fn rtl_languages(&self) -> Vec<String> {
        self.rtl_languages.keys().cloned().collect()
    }
}

impl Default for RtlManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Bidi text utilities
pub mod bidi {
    use unicode_bidi::BidiClass;

    /// Get the Bidi class of a character
    pub fn char_class(c: char) -> BidiClass {
        unicode_bidi::BidiClass::of(c)
    }

    /// Check if a string contains RTL characters
    pub fn has_rtl_chars(text: &str) -> bool {
        text.chars().any(|c| {
            matches!(
                BidiClass::of(c),
                BidiClass::RightToLeft
                    | BidiClass::RightToLeftArabic
                    | BidiClass::RightToLeftIsolate
                    | BidiClass::RightToLeftOverride
            )
        })
    }

    /// Check if a string contains LTR characters
    pub fn has_ltr_chars(text: &str) -> bool {
        text.chars().any(|c| {
            matches!(
                BidiClass::of(c),
                BidiClass::LeftToRight
                    | BidiClass::LeftToRightIsolate
                    | BidiClass::LeftToRightOverride
            )
        })
    }

    /// Get the dominant direction of a string
    pub fn dominant_direction(text: &str) -> Option<super::TextDirection> {
        let rtl_count = text.chars().filter(|c| {
            matches!(
                BidiClass::of(*c),
                BidiClass::RightToLeft
                    | BidiClass::RightToLeftArabic
            )
        }).count();
        
        let ltr_count = text.chars().filter(|c| {
            matches!(
                BidiClass::of(*c),
                BidiClass::LeftToRight
            )
        }).count();

        if rtl_count > ltr_count {
            Some(super::TextDirection::RTL)
        } else if ltr_count > rtl_count {
            Some(super::TextDirection::LTR)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::LanguageId;

    #[test]
    fn test_rtl_detection() {
        let manager = RtlManager::new();
        
        let ar: LanguageId = "ar-SA".parse().unwrap();
        let he: LanguageId = "he-IL".parse().unwrap();
        let fa: LanguageId = "fa-IR".parse().unwrap();
        let en: LanguageId = "en-US".parse().unwrap();
        let zh: LanguageId = "zh-CN".parse().unwrap();
        
        assert!(manager.is_rtl(&ar));
        assert!(manager.is_rtl(&he));
        assert!(manager.is_rtl(&fa));
        assert!(!manager.is_rtl(&en));
        assert!(!manager.is_rtl(&zh));
    }

    #[test]
    fn test_rtl_config() {
        let manager = RtlManager::new();
        
        let ar: LanguageId = "ar-SA".parse().unwrap();
        let config = manager.get_config(&ar);
        
        assert_eq!(config.direction, TextDirection::RTL);
        assert!(config.mirror_ui);
        assert!(config.mirror_icons);
    }

    #[test]
    fn test_css_generation() {
        let manager = RtlManager::new();
        
        let ar: LanguageId = "ar-SA".parse().unwrap();
        let css = manager.generate_css(&ar);
        
        assert!(css.contains("direction: rtl"));
        assert!(css.contains("--direction: rtl"));
    }

    #[test]
    fn test_bidi() {
        use bidi::*;
        
        assert!(has_rtl_chars("مرحبا"));
        assert!(has_rtl_chars("שלום"));
        assert!(!has_rtl_chars("Hello"));
        assert!(!has_rtl_chars("你好"));
        
        assert!(has_ltr_chars("Hello"));
        assert!(!has_ltr_chars("مرحبا"));
        
        assert_eq!(dominant_direction("مرحبا"), Some(TextDirection::RTL));
        assert_eq!(dominant_direction("Hello"), Some(TextDirection::LTR));
    }
}