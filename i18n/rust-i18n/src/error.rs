//! Error types for rustOS i18n

use std::fmt;
use thiserror::Error;

/// Result type for i18n operations
pub type Result<T> = std::result::Result<T, I18nError>;

/// Main error type for i18n operations
#[derive(Error, Debug)]
pub enum I18nError {
    #[error("Language not supported: {0}")]
    UnsupportedLanguage(String),

    #[error("Translation not found: {key} for language {language}")]
    TranslationNotFound { key: String, language: String },

    #[error("Failed to load translation file: {path} - {source}")]
    LoadError {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to parse translation file: {path} - {message}")]
    ParseError {
        path: std::path::PathBuf,
        message: String,
    },

    #[error("Invalid language identifier: {0}")]
    InvalidLanguageId(#[from] unic_langid::parser::LanguageIdentifierParserError),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Backend error: {backend} - {message}")]
    BackendError { backend: String, message: String },

    #[error("Plural rule error: {0}")]
    PluralError(String),

    #[error("Font configuration error: {0}")]
    FontError(String),

    #[error("Input method error: {0}")]
    InputMethodError(String),

    #[error("Locale generation error: {0}")]
    LocaleError(String),

    #[error("Timezone error: {0}")]
    TimezoneError(String),

    #[error("Keyboard layout error: {0}")]
    KeyboardError(String),

    #[error("RTL support error: {0}")]
    RtlError(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("TOML parse error: {0}")]
    TomlError(#[from] toml::de::Error),

    #[error("Walkdir error: {0}")]
    WalkdirError(#[from] walkdir::Error),

    #[error("Glob error: {0}")]
    GlobError(#[from] glob::GlobError),

    #[error("UTF-8 error: {0}")]
    Utf8Error(#[from] std::str::Utf8Error),

    #[error("String conversion error: {0}")]
    StringError(#[from] std::string::FromUtf8Error),

    #[error("Notify error: {0}")]
    NotifyError(#[from] notify::Error),

    #[error("Other error: {0}")]
    Other(#[from] anyhow::Error),
}

impl I18nError {
    /// Create a new unsupported language error
    pub fn unsupported_language(lang: &str) -> Self {
        Self::UnsupportedLanguage(lang.to_string())
    }

    /// Create a new translation not found error
    pub fn translation_not_found(key: &str, language: &str) -> Self {
        Self::TranslationNotFound {
            key: key.to_string(),
            language: language.to_string(),
        }
    }

    /// Create a new load error
    pub fn load_error(path: impl Into<std::path::PathBuf>, source: std::io::Error) -> Self {
        Self::LoadError {
            path: path.into(),
            source,
        }
    }

    /// Create a new parse error
    pub fn parse_error(path: impl Into<std::path::PathBuf>, message: &str) -> Self {
        Self::ParseError {
            path: path.into(),
            message: message.to_string(),
        }
    }

    /// Create a new config error
    pub fn config_error(msg: &str) -> Self {
        Self::ConfigError(msg.to_string())
    }

    /// Create a new backend error
    pub fn backend_error(backend: &str, msg: &str) -> Self {
        Self::BackendError {
            backend: backend.to_string(),
            message: msg.to_string(),
        }
    }
}

/// Error codes for programmatic handling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    UnsupportedLanguage,
    TranslationNotFound,
    LoadError,
    ParseError,
    InvalidLanguageId,
    ConfigError,
    BackendError,
    PluralError,
    FontError,
    InputMethodError,
    LocaleError,
    TimezoneError,
    KeyboardError,
    RtlError,
    ValidationError,
    IoError,
    SerializationError,
    TomlError,
    WalkdirError,
    GlobError,
    Utf8Error,
    StringError,
    NotifyError,
    Other,
}

impl I18nError {
    /// Get the error code
    pub fn code(&self) -> ErrorCode {
        match self {
            I18nError::UnsupportedLanguage(_) => ErrorCode::UnsupportedLanguage,
            I18nError::TranslationNotFound { .. } => ErrorCode::TranslationNotFound,
            I18nError::LoadError { .. } => ErrorCode::LoadError,
            I18nError::ParseError { .. } => ErrorCode::ParseError,
            I18nError::InvalidLanguageId(_) => ErrorCode::InvalidLanguageId,
            I18nError::ConfigError(_) => ErrorCode::ConfigError,
            I18nError::BackendError { .. } => ErrorCode::BackendError,
            I18nError::PluralError(_) => ErrorCode::PluralError,
            I18nError::FontError(_) => ErrorCode::FontError,
            I18nError::InputMethodError(_) => ErrorCode::InputMethodError,
            I18nError::LocaleError(_) => ErrorCode::LocaleError,
            I18nError::TimezoneError(_) => ErrorCode::TimezoneError,
            I18nError::KeyboardError(_) => ErrorCode::KeyboardError,
            I18nError::RtlError(_) => ErrorCode::RtlError,
            I18nError::ValidationError(_) => ErrorCode::ValidationError,
            I18nError::IoError(_) => ErrorCode::IoError,
            I18nError::SerializationError(_) => ErrorCode::SerializationError,
            I18nError::TomlError(_) => ErrorCode::TomlError,
            I18nError::WalkdirError(_) => ErrorCode::WalkdirError,
            I18nError::GlobError(_) => ErrorCode::GlobError,
            I18nError::Utf8Error(_) => ErrorCode::Utf8Error,
            I18nError::StringError(_) => ErrorCode::StringError,
            I18nError::NotifyError(_) => ErrorCode::NotifyError,
            I18nError::Other(_) => ErrorCode::Other,
        }
    }

    /// Check if error is recoverable
    pub fn is_recoverable(&self) -> bool {
        matches!(
            self.code(),
            ErrorCode::TranslationNotFound
                | ErrorCode::LoadError
                | ErrorCode::ParseError
                | ErrorCode::BackendError
        )
    }

    /// Check if error is a configuration issue
    pub fn is_config_error(&self) -> bool {
        matches!(
            self.code(),
            ErrorCode::ConfigError
                | ErrorCode::InvalidLanguageId
                | ErrorCode::UnsupportedLanguage
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes() {
        let err = I18nError::unsupported_language("xx-YY");
        assert_eq!(err.code(), ErrorCode::UnsupportedLanguage);
        assert!(!err.is_recoverable());
        assert!(err.is_config_error());
    }

    #[test]
    fn test_translation_not_found() {
        let err = I18nError::translation_not_found("hello", "fr-FR");
        assert_eq!(err.code(), ErrorCode::TranslationNotFound);
        assert!(err.is_recoverable());
        assert!(!err.is_config_error());
    }

    #[test]
    fn test_error_display() {
        let err = I18nError::config_error("invalid path");
        assert_eq!(err.to_string(), "Configuration error: invalid path");
    }
}