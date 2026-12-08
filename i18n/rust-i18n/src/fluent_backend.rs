//! Fluent backend for rustOS i18n

#[cfg(feature = "fluent")]
use {
    fluent::{FluentBundle, FluentResource},
    fluent_bundle::FluentArgs,
    fluent_locale::Locale,
    unic_langid::LanguageIdentifier,
    std::collections::HashMap,
    std::sync::Arc,
};

use crate::types::{LanguageId, TranslationKey, PluralCategory};
use crate::translation_loader::TranslationLoader;
use crate::error::{I18nError, Result};

#[cfg(feature = "fluent")]
/// Fluent localization backend
pub struct FluentBackend {
    bundles: Arc<parking_lot::RwLock<HashMap<LanguageId, FluentBundle<FluentResource>>>>,
    loader: Arc<TranslationLoader>,
    default_language: LanguageId,
}

#[cfg(feature = "fluent")]
impl FluentBackend {
    /// Create a new Fluent backend
    pub fn new(config: crate::I18nConfig) -> Result<Self> {
        let loader = Arc::new(TranslationLoader::new(config.clone().into())?);
        let bundles = Arc::new(parking_lot::RwLock::new(HashMap::new()));
        let default_language = config.default_language.clone();

        let backend = Self {
            bundles,
            loader,
            default_language,
        };

        // Preload default language
        backend.load_language(default_language.clone())?;

        Ok(backend)
    }

    /// Load a language into the backend
    pub fn load_language(&self, lang: LanguageId) -> Result<()> {
        let mut bundles = self.bundles.write();
        
        if bundles.contains_key(&lang) {
            return Ok(());
        }

        // Get translations from loader
        let translations = self.loader.get_all_translations(&lang);
        
        if translations.is_empty() {
            // Try to load from files
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(
                    self.loader.load_language(lang.clone())
                )
            })?;
        }

        // Create Fluent bundle
        let locale: Locale = lang.0.clone().into();
        let mut bundle = FluentBundle::new(vec![locale]);
        
        // Add translations as Fluent resources
        for (key, value) in translations {
            let ftl_entry = format!("{} = {}", key, value);
            if let Ok(resource) = FluentResource::try_new(ftl_entry.into()) {
                let _ = bundle.add_resource(resource);
            }
        }

        bundles.insert(lang, bundle);
        Ok(())
    }

    /// Translate a key
    pub fn translate(
        &self,
        key: &TranslationKey,
        args: &[(&str, &dyn std::fmt::Display)],
        lang: LanguageId,
    ) -> Option<String> {
        let bundles = self.bundles.read();
        
        let bundle = bundles.get(&lang)
            .or_else(|| bundles.get(&self.default_language))?;

        let fluent_args = self.convert_args(args);
        
        let message = bundle.get_message(key.as_str())?;
        let pattern = message.value()?;
        
        let mut errors = vec![];
        let result = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors);
        
        if errors.is_empty() {
            Some(result.into_owned())
        } else {
            None
        }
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
        let category = PluralCategory::for_language(lang.clone(), count);
        let plural_key_str = match category {
            PluralCategory::Zero => format!("{}_zero", plural_key.as_str()),
            PluralCategory::One => plural_key.as_str().to_string(),
            PluralCategory::Two => format!("{}_two", plural_key.as_str()),
            PluralCategory::Few => format!("{}_few", plural_key.as_str()),
            PluralCategory::Many => format!("{}_many", plural_key.as_str()),
            PluralCategory::Other => format!("{}_other", plural_key.as_str()),
        };

        let plural_key = TranslationKey::new(&plural_key_str);
        self.translate(&plural_key, args, lang)
    }

    /// Convert args to FluentArgs
    fn convert_args(&self, args: &[(&str, &dyn std::fmt::Display)]) -> FluentArgs {
        let mut fluent_args = FluentArgs::new();
        for (key, value) in args {
            fluent_args.set(key, &value.to_string());
        }
        fluent_args
    }

    /// Check if language is loaded
    pub fn is_loaded(&self, lang: &LanguageId) -> bool {
        self.bundles.read().contains_key(lang)
    }

    /// Get loaded languages
    pub fn loaded_languages(&self) -> Vec<LanguageId> {
        self.bundles.read().keys().cloned().collect()
    }

    /// Remove a language from cache
    pub fn unload_language(&self, lang: &LanguageId) {
        self.bundles.write().remove(lang);
    }

    /// Clear all bundles
    pub fn clear(&self) {
        self.bundles.write().clear();
    }
}

#[cfg(not(feature = "fluent"))]
/// Fluent backend stub when feature is disabled
pub struct FluentBackend;

#[cfg(not(feature = "fluent"))]
impl FluentBackend {
    pub fn new(_config: crate::I18nConfig) -> Result<Self> {
        Err(I18nError::backend_error("fluent", "Fluent feature not enabled"))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "fluent")]
    use super::*;
    #[cfg(feature = "fluent")]
    use crate::I18nConfig;

    #[cfg(feature = "fluent")]
    #[test]
    fn test_fluent_backend() {
        let config = I18nConfig::default();
        let backend = FluentBackend::new(config).unwrap();
        
        // Should have default language loaded
        assert!(backend.is_loaded(&"en-US".parse().unwrap()));
    }
}