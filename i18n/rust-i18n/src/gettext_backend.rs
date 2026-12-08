//! Gettext backend for rustOS i18n

#[cfg(feature = "gettext")]
use {
    gettext::{Catalog, CatalogParser},
    std::collections::HashMap,
    std::path::PathBuf,
    std::sync::Arc,
};

use crate::types::{LanguageId, TranslationKey, PluralCategory};
use crate::translation_loader::TranslationLoader;
use crate::error::{I18nError, Result};

#[cfg(feature = "gettext")]
/// Gettext localization backend
pub struct GettextBackend {
    catalogs: Arc<parking_lot::RwLock<HashMap<LanguageId, Catalog>>>,
    loader: Arc<TranslationLoader>,
    domain: String,
    localedir: PathBuf,
    default_language: LanguageId,
}

#[cfg(feature = "gettext")]
impl GettextBackend {
    /// Create a new Gettext backend
    pub fn new(config: crate::I18nConfig) -> Result<Self> {
        let loader = Arc::new(TranslationLoader::new(config.clone().into())?);
        let catalogs = Arc::new(parking_lot::RwLock::new(HashMap::new()));
        let domain = "rustos".to_string();
        let localedir = config.resources_path.join("locale");
        let default_language = config.default_language.clone();

        let backend = Self {
            catalogs,
            loader,
            domain,
            localedir,
            default_language,
        };

        // Preload default language
        backend.load_language(default_language.clone())?;

        Ok(backend)
    }

    /// Load a language catalog
    pub fn load_language(&self, lang: LanguageId) -> Result<()> {
        let mut catalogs = self.catalogs.write();
        
        if catalogs.contains_key(&lang) {
            return Ok(());
        }

        // Try to load from .mo file
        let mo_path = self.localedir
            .join(lang.to_string())
            .join("LC_MESSAGES")
            .join(format!("{}.mo", self.domain));

        if mo_path.exists() {
            let catalog = CatalogParser::new()
                .parse_file(&mo_path)
                .map_err(|e| I18nError::backend_error("gettext", &e.to_string()))?;
            catalogs.insert(lang, catalog);
            return Ok(());
        }

        // Try to load from .po file and compile
        let po_path = self.localedir
            .join(lang.to_string())
            .join("LC_MESSAGES")
            .join(format!("{}.po", self.domain));

        if po_path.exists() {
            let catalog = CatalogParser::new()
                .parse_file(&po_path)
                .map_err(|e| I18nError::backend_error("gettext", &e.to_string()))?;
            catalogs.insert(lang, catalog);
            return Ok(());
        }

        // Fallback: use translations from loader
        let translations = self.loader.get_all_translations(&lang);
        if !translations.is_empty() {
            let mut catalog = Catalog::new();
            for (msgid, msgstr) in translations {
                catalog.add(msgid, msgstr, None);
            }
            catalogs.insert(lang, catalog);
            return Ok(());
        }

        Err(I18nError::translation_not_found(&self.domain, &lang.to_string()))
    }

    /// Translate a key
    pub fn translate(
        &self,
        key: &TranslationKey,
        args: &[(&str, &dyn std::fmt::Display)],
        lang: LanguageId,
    ) -> Option<String> {
        let catalogs = self.catalogs.read();
        
        let catalog = catalogs.get(&lang)
            .or_else(|| catalogs.get(&self.default_language))?;

        let mut msg = catalog.get(key.as_str());
        
        // Apply arguments
        for (arg_key, arg_value) in args {
            msg = msg.replace(&format!("{{{}}}", arg_key), &arg_value.to_string());
        }
        
        Some(msg)
    }

    /// Translate with plural support
    pub fn translate_plural(
        &self,
        key: &TranslationKey,
        plural_key: &TranslationKey,
        count: usize,
        args: &[(&str, &dyn std::fmt::Display)],
        lang: LanguageId,
    ) -> Option<String> {
        let catalogs = self.catalogs.read();
        
        let catalog = catalogs.get(&lang)
            .or_else(|| catalogs.get(&self.default_language))?;

        let category = PluralCategory::for_language(lang.clone(), count);
        let plural_key_str = match category {
            PluralCategory::Zero => format!("{}_zero", plural_key.as_str()),
            PluralCategory::One => plural_key.as_str().to_string(),
            PluralCategory::Two => format!("{}_two", plural_key.as_str()),
            PluralCategory::Few => format!("{}_few", plural_key.as_str()),
            PluralCategory::Many => format!("{}_many", plural_key.as_str()),
            PluralCategory::Other => format!("{}_other", plural_key.as_str()),
        };

        // Gettext uses ngettext for plurals
        let msg = catalog.get_plural(key.as_str(), &plural_key_str, count);
        
        // Apply arguments
        let mut result = msg;
        for (arg_key, arg_value) in args {
            result = result.replace(&format!("{{{}}}", arg_key), &arg_value.to_string());
        }
        
        Some(result)
    }

    /// Check if language is loaded
    pub fn is_loaded(&self, lang: &LanguageId) -> bool {
        self.catalogs.read().contains_key(lang)
    }

    /// Get loaded languages
    pub fn loaded_languages(&self) -> Vec<LanguageId> {
        self.catalogs.read().keys().cloned().collect()
    }

    /// Remove a language from cache
    pub fn unload_language(&self, lang: &LanguageId) {
        self.catalogs.write().remove(lang);
    }

    /// Clear all catalogs
    pub fn clear(&self) {
        self.catalogs.write().clear();
    }

    /// Set domain
    pub fn set_domain(&mut self, domain: String) {
        self.domain = domain;
    }

    /// Set locale directory
    pub fn set_localedir(&mut self, path: PathBuf) {
        self.localedir = path;
    }
}

#[cfg(not(feature = "gettext"))]
/// Gettext backend stub when feature is disabled
pub struct GettextBackend;

#[cfg(not(feature = "gettext"))]
impl GettextBackend {
    pub fn new(_config: crate::I18nConfig) -> Result<Self> {
        Err(I18nError::backend_error("gettext", "Gettext feature not enabled"))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "gettext")]
    use super::*;
    #[cfg(feature = "gettext")]
    use crate::I18nConfig;

    #[cfg(feature = "gettext")]
    #[test]
    fn test_gettext_backend() {
        let config = I18nConfig::default();
        let backend = GettextBackend::new(config).unwrap();
        
        // Should have default language loaded
        assert!(backend.is_loaded(&"en-US".parse().unwrap()));
    }
}