//! Desktop integration manager.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result, Package, PackageMetadata};
use serde::{Deserialize, Serialize};
use crate::{DesktopEntry, MimeType, IconTheme};

/// Desktop integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationConfig {
    /// Application ID
    pub app_id: String,
    /// Install system-wide (requires root)
    pub system: bool,
    /// Desktop entries
    pub desktop_entries: Vec<DesktopEntry>,
    /// MIME types
    pub mime_types: Vec<MimeType>,
    /// Icon theme
    pub icon_theme: Option<IconTheme>,
    /// Icons (name -> path)
    pub icons: HashMap<String, PathBuf>,
    /// Auto-update databases
    pub auto_update_databases: bool,
}

impl IntegrationConfig {
    pub fn new(app_id: String) -> Self {
        Self {
            app_id,
            system: false,
            desktop_entries: Vec::new(),
            mime_types: Vec::new(),
            icon_theme: None,
            icons: HashMap::new(),
            auto_update_databases: true,
        }
    }

    pub fn with_system(mut self, system: bool) -> Self {
        self.system = system;
        self
    }

    pub fn add_desktop_entry(mut self, entry: DesktopEntry) -> Self {
        self.desktop_entries.push(entry);
        self
    }

    pub fn add_mime_type(mut self, mime: MimeType) -> Self {
        self.mime_types.push(mime);
        self
    }

    pub fn set_icon_theme(mut self, theme: IconTheme) -> Self {
        self.icon_theme = Some(theme);
        self
    }

    pub fn add_icon(mut self, name: String, path: PathBuf) -> Self {
        self.icons.insert(name, path);
        self
    }
}

/// Desktop integration manager
pub struct DesktopIntegration {
    config: IntegrationConfig,
}

impl DesktopIntegration {
    pub fn new(app_id: String) -> Self {
        Self {
            config: IntegrationConfig::new(app_id),
        }
    }

    pub fn with_config(config: IntegrationConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &IntegrationConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut IntegrationConfig {
        &mut self.config
    }

    /// Add desktop entry
    pub fn add_desktop_entry(&mut self, entry: DesktopEntry) {
        self.config.desktop_entries.push(entry);
    }

    /// Add MIME type
    pub fn add_mime_type(&mut self, mime: MimeType) {
        self.config.mime_types.push(mime);
    }

    /// Set icon theme
    pub fn set_icon_theme(&mut self, theme: IconTheme) {
        self.config.icon_theme = Some(theme);
    }

    /// Add icon
    pub fn add_icon(&mut self, name: String, path: PathBuf) {
        self.config.icons.insert(name, path);
    }

    /// Install all desktop integration
    pub fn install(&self) -> Result<()> {
        // Install desktop entries
        for entry in &self.config.desktop_entries {
            entry.validate()?;
            if self.config.system {
                entry.install_system(&self.config.app_id)?;
            } else {
                entry.install_user(&self.config.app_id)?;
            }
        }

        // Install MIME types
        for mime in &self.config.mime_types {
            self.install_mime_type(mime)?;
        }

        // Install icons
        self.install_icons()?;

        // Install icon theme
        if let Some(theme) = &self.config.icon_theme {
            self.install_icon_theme(theme)?;
        }

        // Update databases
        if self.config.auto_update_databases {
            self.update_databases()?;
        }

        Ok(())
    }

    /// Uninstall all desktop integration
    pub fn uninstall(&self) -> Result<()> {
        // Remove desktop entries
        for entry in &self.config.desktop_entries {
            let path = if self.config.system {
                dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
                    .join("applications")
                    .join(format!("{}.desktop", self.config.app_id))
            } else {
                dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?
                    .join(".local/share/applications")
                    .join(format!("{}.desktop", self.config.app_id))
            };
            if path.exists() {
                std::fs::remove_file(path)?;
            }
        }

        // Remove MIME types
        for mime in &self.config.mime_types {
            self.uninstall_mime_type(mime)?;
        }

        // Remove icons
        self.uninstall_icons()?;

        // Remove icon theme
        if let Some(theme) = &self.config.icon_theme {
            self.uninstall_icon_theme(theme)?;
        }

        // Update databases
        if self.config.auto_update_databases {
            self.update_databases()?;
        }

        Ok(())
    }

    fn install_mime_type(&self, mime: &MimeType) -> Result<()> {
        let base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let mime_dir = base.join("share/mime/packages");
        std::fs::create_dir_all(&mime_dir)?;

        let filename = format!("{}.xml", self.config.app_id);
        let path = mime_dir.join(filename);

        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n{}</mime-info>\n",
            mime.to_xml()
        );

        std::fs::write(&path, xml)?;
        Ok(())
    }

    fn uninstall_mime_type(&self, mime: &MimeType) -> Result<()> {
        let base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let mime_dir = base.join("share/mime/packages");

        let filename = format!("{}.xml", self.config.app_id);
        let path = mime_dir.join(filename);

        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    fn install_icons(&self) -> Result<()> {
        let base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let icon_base = base.join("share/icons/hicolor");
        std::fs::create_dir_all(&icon_base)?;

        for (name, path) in &self.config.icons {
            if path.exists() {
                let target = icon_base.join("scalable/apps").join(format!("{}.svg", name));
                std::fs::create_dir_all(target.parent().unwrap())?;
                std::fs::copy(path, target)?;
            }
        }

        Ok(())
    }

    fn uninstall_icons(&self) -> Result<()> {
        let base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let icon_base = base.join("share/icons/hicolor");

        for name in self.config.icons.keys() {
            let target = icon_base.join("scalable/apps").join(format!("{}.svg", name));
            if target.exists() {
                std::fs::remove_file(target)?;
            }
        }

        Ok(())
    }

    fn install_icon_theme(&self, theme: &IconTheme) -> Result<()> {
        let base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let theme_dir = base.join("share/icons").join(&self.config.app_id);
        std::fs::create_dir_all(&theme_dir)?;

        theme.save(&theme_dir.join("index.theme"))?;

        Ok(())
    }

    fn uninstall_icon_theme(&self, theme: &IconTheme) -> Result<()> {
        let base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let theme_dir = base.join("share/icons").join(&self.config.app_id);

        if theme_dir.exists() {
            std::fs::remove_dir_all(theme_dir)?;
        }

        Ok(())
    }

    fn update_databases(&self) -> Result<()> {
        // Update desktop database
        let cmd = "update-desktop-database";
        let dir = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("applications")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/applications")
        };
        std::process::Command::new(cmd).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update desktop database: {}", e)))?;

        // Update MIME database
        let cmd = "update-mime-database";
        let dir = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("mime")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/mime")
        };
        std::process::Command::new(cmd).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update MIME database: {}", e)))?;

        // Update icon cache
        let cmd = "gtk-update-icon-cache";
        let dir = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("icons/hicolor")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/icons/hicolor")
        };
        std::process::Command::new(cmd).args(["-f", "-t"]).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update icon cache: {}", e)))?;

        Ok(())
    }
}

/// Desktop integration extractor from package
pub struct IntegrationExtractor;

impl IntegrationExtractor {
    /// Extract desktop integration from package metadata
    pub fn extract(package: &Package) -> Result<DesktopIntegration> {
        let mut integration = DesktopIntegration::new(package.metadata.name.clone());

        // Extract desktop entries
        if let Some(desktop_json) = package.metadata.custom.get("desktop") {
            if let Ok(entry) = serde_json::from_value::<DesktopEntry>(desktop_json.clone()) {
                integration.add_desktop_entry(entry);
            }
        }

        // Extract multiple desktop entries
        if let Some(desktops_json) = package.metadata.custom.get("desktop_entries") {
            if let Ok(entries) = serde_json::from_value::<Vec<DesktopEntry>>(desktops_json.clone()) {
                for entry in entries {
                    integration.add_desktop_entry(entry);
                }
            }
        }

        // Extract MIME types
        if let Some(mime_json) = package.metadata.custom.get("mime_type") {
            if let Ok(mime) = serde_json::from_value::<MimeType>(mime_json.clone()) {
                integration.add_mime_type(mime);
            }
        }

        if let Some(mimes_json) = package.metadata.custom.get("mime_types") {
            if let Ok(mimes) = serde_json::from_value::<Vec<MimeType>>(mimes_json.clone()) {
                for mime in mimes {
                    integration.add_mime_type(mime);
                }
            }
        }

        // Extract icon theme
        if let Some(theme_json) = package.metadata.custom.get("icon_theme") {
            if let Ok(theme) = serde_json::from_value::<IconTheme>(theme_json.clone()) {
                integration.set_icon_theme(theme);
            }
        }

        // Extract icons
        if let Some(icons_json) = package.metadata.custom.get("icons") {
            if let Ok(icons) = serde_json::from_value::<HashMap<String, String>>(icons_json.clone()) {
                for (name, path) in icons {
                    integration.add_icon(name, PathBuf::from(path));
                }
            }
        }

        Ok(integration)
    }

    /// Create integration from package metadata directly
    pub fn from_metadata(metadata: &PackageMetadata) -> Result<DesktopIntegration> {
        let mut integration = DesktopIntegration::new(metadata.name.clone());

        if let Some(desktop_json) = metadata.custom.get("desktop") {
            if let Ok(entry) = serde_json::from_value::<DesktopEntry>(desktop_json.clone()) {
                integration.add_desktop_entry(entry);
            }
        }

        if let Some(mime_json) = metadata.custom.get("mime_type") {
            if let Ok(mime) = serde_json::from_value::<MimeType>(mime_json.clone()) {
                integration.add_mime_type(mime);
            }
        }

        if let Some(theme_json) = metadata.custom.get("icon_theme") {
            if let Ok(theme) = serde_json::from_value::<IconTheme>(theme_json.clone()) {
                integration.set_icon_theme(theme);
            }
        }

        if let Some(icons_json) = metadata.custom.get("icons") {
            if let Ok(icons) = serde_json::from_value::<HashMap<String, String>>(icons_json.clone()) {
                for (name, path) in icons {
                    integration.add_icon(name, PathBuf::from(path));
                }
            }
        }

        Ok(integration)
    }
}