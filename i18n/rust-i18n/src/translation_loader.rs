//! Translation loading and management for rustOS i18n

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use walkdir::WalkDir;

use crate::types::{LanguageId, TranslationKey};
use crate::error::{I18nError, Result};
use crate::LocaleConfig;

/// Configuration for translation loader
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct LoadConfig {
    /// Path to translation resources
    pub resources_path: PathBuf,
    /// File extensions to load
    pub extensions: Vec<String>,
    /// Enable file watching for hot reload
    pub watch_files: bool,
    /// Cache compiled translations
    pub cache_translations: bool,
    /// Maximum cache size (number of languages)
    pub max_cache_size: usize,
}

impl Default for LoadConfig {
    fn default() -> Self {
        Self {
            resources_path: "/usr/share/rustos/i18n".into(),
            extensions: vec!["ftl".to_string(), "po".to_string(), "mo".to_string(), "json".to_string()],
            watch_files: true,
            cache_translations: true,
            max_cache_size: 50,
        }
    }
}

/// Translation resource
#[derive(Debug, Clone)]
pub struct TranslationResource {
    pub language: LanguageId,
    pub source: TranslationSource,
    pub entries: HashMap<String, String>,
    pub metadata: ResourceMetadata,
    pub loaded_at: Instant,
}

/// Translation source type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationSource {
    Fluent,
    GettextPO,
    GettextMO,
    JSON,
}

/// Resource metadata
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ResourceMetadata {
    pub domain: Option<String>,
    pub version: Option<String>,
    pub source_language: Option<LanguageId>,
    pub plural_forms: Option<String>,
    pub translator_notes: Option<String>,
}

/// Translation loader
pub struct TranslationLoader {
    config: LoadConfig,
    resources: RwLock<HashMap<LanguageId, TranslationResource>>,
    #[cfg(feature = "async")]
    watcher: Option<RecommendedWatcher>,
}

impl TranslationLoader {
    /// Create a new translation loader
    pub fn new(config: LoadConfig) -> Result<Self> {
        let loader = Self {
            config,
            resources: RwLock::new(HashMap::new()),
            #[cfg(feature = "async")]
            watcher: None,
        };

        // Initial load
        loader.load_all_languages()?;

        #[cfg(feature = "async")]
        if loader.config.watch_files {
            loader.start_watcher()?;
        }

        Ok(loader)
    }

    /// Load all available languages
    pub fn load_all_languages(&self) -> Result<()> {
        let resources_path = &self.config.resources_path;
        
        if !resources_path.exists() {
            return Err(I18nError::load_error(resources_path, std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Resources path does not exist"
            )));
        }

        for entry in WalkDir::new(resources_path).max_depth(3) {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if self.config.extensions.contains(&ext.to_string()) {
                        self.load_file(path)?;
                    }
                }
            }
        }

        Ok(())
    }

    /// Load a specific language
    pub async fn load_language(&self, lang: LanguageId) -> Result<()> {
        // Try to find and load files for this language
        let lang_dir = self.config.resources_path.join(lang.to_string());
        
        if !lang_dir.exists() {
            return Err(I18nError::translation_not_found("", &lang.to_string()));
        }

        for entry in WalkDir::new(&lang_dir) {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if self.config.extensions.contains(&ext.to_string()) {
                        self.load_file(path)?;
                    }
                }
            }
        }

        Ok(())
    }

    /// Load a single translation file
    fn load_file(&self, path: &Path) -> Result<()> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        
        match ext {
            "ftl" => self.load_fluent_file(path),
            "po" => self.load_po_file(path),
            "mo" => self.load_mo_file(path),
            "json" => self.load_json_file(path),
            _ => Ok(()),
        }
    }

    /// Load Fluent (.ftl) file
    fn load_fluent_file(&self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let lang = self.extract_language_from_path(path)?;
        
        let mut entries = HashMap::new();
        
        // Simple FTL parsing - in production use fluent-syntax
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("##") {
                continue;
            }
            
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim().to_string();
                let value = line[eq_pos + 1..].trim().trim_matches('"').to_string();
                entries.insert(key, value);
            }
        }

        let resource = TranslationResource {
            language: lang,
            source: TranslationSource::Fluent,
            entries,
            metadata: ResourceMetadata {
                domain: Some("rustos".to_string()),
                version: None,
                source_language: Some("en-US".parse().unwrap()),
                plural_forms: None,
                translator_notes: None,
            },
            loaded_at: Instant::now(),
        };

        self.cache_resource(resource);
        Ok(())
    }

    /// Load Gettext PO file
    fn load_po_file(&self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let lang = self.extract_language_from_path(path)?;
        
        let mut entries = HashMap::new();
        let mut metadata = ResourceMetadata::default();
        let mut current_msgid = String::new();
        let mut current_msgstr = String::new();
        let mut in_msgid = false;
        let mut in_msgstr = false;

        for line in content.lines() {
            let line = line.trim();
            
            if line.starts_with("msgid") {
                if in_msgstr && !current_msgid.is_empty() {
                    entries.insert(current_msgid.clone(), current_msgstr.clone());
                }
                current_msgid = line[6..].trim().trim_matches('"').to_string();
                in_msgid = true;
                in_msgstr = false;
            } else if line.starts_with("msgstr") {
                current_msgstr = line[7..].trim().trim_matches('"').to_string();
                in_msgid = false;
                in_msgstr = true;
            } else if line.starts_with('"') && in_msgid {
                current_msgid.push_str(line.trim_matches('"'));
            } else if line.starts_with('"') && in_msgstr {
                current_msgstr.push_str(line.trim_matches('"'));
            } else if line.starts_with("\"Plural-Forms:") {
                metadata.plural_forms = Some(line[14..].trim().trim_matches('"').to_string());
            } else if line.starts_with("\"Language:") {
                // Language already extracted from path
            }
        }
        
        // Don't forget the last entry
        if !current_msgid.is_empty() {
            entries.insert(current_msgid, current_msgstr);
        }

        let resource = TranslationResource {
            language: lang,
            source: TranslationSource::GettextPO,
            entries,
            metadata,
            loaded_at: Instant::now(),
        };

        self.cache_resource(resource);
        Ok(())
    }

    /// Load Gettext MO file (binary)
    fn load_mo_file(&self, path: &Path) -> Result<()> {
        // MO file parsing is complex - use gettext crate in production
        // This is a placeholder
        let lang = self.extract_language_from_path(path)?;
        
        let resource = TranslationResource {
            language: lang,
            source: TranslationSource::GettextMO,
            entries: HashMap::new(),
            metadata: ResourceMetadata::default(),
            loaded_at: Instant::now(),
        };

        self.cache_resource(resource);
        Ok(())
    }

    /// Load JSON translation file
    fn load_json_file(&self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let lang = self.extract_language_from_path(path)?;
        
        let entries: HashMap<String, String> = serde_json::from_str(&content)
            .map_err(|e| I18nError::parse_error(path, &e.to_string()))?;

        let resource = TranslationResource {
            language: lang,
            source: TranslationSource::JSON,
            entries,
            metadata: ResourceMetadata::default(),
            loaded_at: Instant::now(),
        };

        self.cache_resource(resource);
        Ok(())
    }

    /// Extract language from file path
    fn extract_language_from_path(&self, path: &Path) -> Result<LanguageId> {
        // Expected structure: resources_path/{lang}/LC_MESSAGES/{domain}.po
        // or resources_path/{lang}/{domain}.ftl
        let relative = path.strip_prefix(&self.config.resources_path)
            .map_err(|_| I18nError::parse_error(path, "Path not under resources"))?;
        
        let first_component = relative.components().next()
            .ok_or_else(|| I18nError::parse_error(path, "Invalid path structure"))?;
        
        let lang_str = first_component.as_os_str().to_string_lossy();
        lang_str.parse()
            .map_err(|e| I18nError::parse_error(path, &e.to_string()))
    }

    /// Cache a loaded resource
    fn cache_resource(&self, resource: TranslationResource) {
        if !self.config.cache_translations {
            return;
        }

        let mut resources = self.resources.write().unwrap();
        
        // Evict oldest if at capacity
        if resources.len() >= self.config.max_cache_size {
            let oldest_key = resources.iter()
                .min_by_key(|(_, r)| r.loaded_at)
                .map(|(k, _)| k.clone());
            
            if let Some(key) = oldest_key {
                resources.remove(&key);
            }
        }

        resources.insert(resource.language.clone(), resource);
    }

    /// Get cached resource
    pub fn get_resource(&self, lang: &LanguageId) -> Option<TranslationResource> {
        let resources = self.resources.read().unwrap();
        resources.get(lang).cloned()
    }

    /// Get translation for a key
    pub fn get_translation(&self, lang: &LanguageId, key: &str) -> Option<String> {
        let resources = self.resources.read().unwrap();
        resources.get(lang)?.entries.get(key).cloned()
    }

    /// Get all translations for a language
    pub fn get_all_translations(&self, lang: &LanguageId) -> HashMap<String, String> {
        let resources = self.resources.read().unwrap();
        resources.get(lang).map(|r| r.entries.clone()).unwrap_or_default()
    }

    /// Reload all translations
    pub async fn reload_all(&self) -> Result<()> {
        self.resources.write().unwrap().clear();
        self.load_all_languages()
    }

    /// Start file watcher for hot reload
    #[cfg(feature = "async")]
    fn start_watcher(&mut self) -> Result<()> {
        let resources = Arc::clone(&self.resources);
        let config = self.config.clone();
        
        let (tx, mut rx) = tokio::sync::mpsc::channel(100);
        
        let mut watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    let _ = tx.blocking_send(event);
                }
            },
            notify::Config::default(),
        )?;

        watcher.watch(&self.config.resources_path, RecursiveMode::Recursive)?;

        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                if matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                    for path in event.paths {
                        if path.is_file() {
                            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                                if config.extensions.contains(&ext.to_string()) {
                                    // Reload this file
                                    // In production, implement proper reload
                                }
                            }
                        }
                    }
                }
            }
        });

        self.watcher = Some(watcher);
        Ok(())
    }

    /// Get loaded languages
    pub fn loaded_languages(&self) -> Vec<LanguageId> {
        let resources = self.resources.read().unwrap();
        resources.keys().cloned().collect()
    }

    /// Clear cache
    pub fn clear_cache(&self) {
        self.resources.write().unwrap().clear();
    }

    /// Get cache stats
    pub fn cache_stats(&self) -> CacheStats {
        let resources = self.resources.read().unwrap();
        CacheStats {
            loaded_languages: resources.len(),
            total_entries: resources.values().map(|r| r.entries.len()).sum(),
            cache_size_bytes: resources.values()
                .map(|r| r.entries.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>())
                .sum(),
        }
    }
}

/// Cache statistics
#[derive(Debug, Clone, serde::Serialize)]
pub struct CacheStats {
    pub loaded_languages: usize,
    pub total_entries: usize,
    pub cache_size_bytes: usize,
}

impl Default for ResourceMetadata {
    fn default() -> Self {
        Self {
            domain: None,
            version: None,
            source_language: None,
            plural_forms: None,
            translator_notes: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_translation_loader() {
        let dir = tempdir().unwrap();
        let resources_path = dir.path().join("i18n");
        std::fs::create_dir_all(&resources_path).unwrap();
        
        // Create test JSON translation
        let en_dir = resources_path.join("en-US");
        std::fs::create_dir_all(&en_dir).unwrap();
        
        let json_content = r#"{"hello": "Hello", "welcome": "Welcome to rustOS"}"#;
        std::fs::write(en_dir.join("translations.json"), json_content).unwrap();

        let config = LoadConfig {
            resources_path: resources_path.clone(),
            extensions: vec!["json".to_string()],
            watch_files: false,
            cache_translations: true,
            max_cache_size: 10,
        };

        let loader = TranslationLoader::new(config).unwrap();
        
        let hello = loader.get_translation(&"en-US".parse().unwrap(), "hello");
        assert_eq!(hello, Some("Hello".to_string()));
        
        let welcome = loader.get_translation(&"en-US".parse().unwrap(), "welcome");
        assert_eq!(welcome, Some("Welcome to rustOS".to_string()));
    }

    #[test]
    fn test_load_fluent() {
        let dir = tempdir().unwrap();
        let resources_path = dir.path().join("i18n");
        std::fs::create_dir_all(&resources_path).unwrap();
        
        let en_dir = resources_path.join("en-US");
        std::fs::create_dir_all(&en_dir).unwrap();
        
        let ftl_content = r#"
hello = Hello
welcome = Welcome to { $os }
"#;
        std::fs::write(en_dir.join("messages.ftl"), ftl_content).unwrap();

        let config = LoadConfig {
            resources_path: resources_path.clone(),
            extensions: vec!["ftl".to_string()],
            watch_files: false,
            cache_translations: true,
            max_cache_size: 10,
        };

        let loader = TranslationLoader::new(config).unwrap();
        
        let hello = loader.get_translation(&"en-US".parse().unwrap(), "hello");
        assert_eq!(hello, Some("Hello".to_string()));
    }
}