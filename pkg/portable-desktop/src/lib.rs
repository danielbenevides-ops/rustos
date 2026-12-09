//! Desktop integration (.desktop, MIME, icons).

pub mod entry;
pub mod mime;
pub mod icon;
pub mod integration;

pub use entry::{DesktopEntry, DesktopEntryType, DesktopAction};
pub use mime::{MimeType, MagicRule, MagicMatchType};
pub use icon::{IconTheme, IconDirectory, IconDirectoryType};
pub use integration::{DesktopIntegration, IntegrationConfig};

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat};

/// Desktop integration format handler
pub struct DesktopFormat;

impl DesktopFormat {
    /// Extract desktop integration from package
    pub fn extract_integration(package: &Package) -> Result<DesktopIntegration> {
        let mut integration = DesktopIntegration::new(package.metadata.name.clone());

        // Check for desktop entries in package metadata
        if let Some(desktop_json) = package.metadata.custom.get("desktop") {
            let desktop: DesktopEntry = serde_json::from_value(desktop_json.clone())?;
            integration.add_desktop_entry(desktop);
        }

        // Check for MIME types
        if let Some(mime_json) = package.metadata.custom.get("mime_types") {
            let mime_types: Vec<MimeType> = serde_json::from_value(mime_json.clone())?;
            for mime in mime_types {
                integration.add_mime_type(mime);
            }
        }

        // Check for icons
        if let Some(icons_json) = package.metadata.custom.get("icons") {
            let icons: std::collections::HashMap<String, String> = serde_json::from_value(icons_json.clone())?;
            for (name, path) in icons {
                integration.add_icon(name, std::path::PathBuf::from(path));
            }
        }

        // Check for icon theme
        if let Some(theme_json) = package.metadata.custom.get("icon_theme") {
            let theme: IconTheme = serde_json::from_value(theme_json.clone())?;
            integration.set_icon_theme(theme);
        }

        Ok(integration)
    }

    /// Install desktop integration for package
    pub async fn install_integration(
        package: &Package,
        system: bool,
    ) -> Result<()> {
        let integration = Self::extract_integration(package)?;
        integration.install(system)
    }

    /// Uninstall desktop integration for package
    pub async fn uninstall_integration(
        package: &Package,
        system: bool,
    ) -> Result<()> {
        let integration = Self::extract_integration(package)?;
        integration.uninstall(system)
    }

    /// Update desktop databases
    pub fn update_databases(system: bool) -> Result<()> {
        // Update desktop database
        let cmd = if system { "update-desktop-database" } else { "update-desktop-database" };
        let dir = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("applications")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/applications")
        };
        std::process::Command::new(cmd).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update desktop database: {}", e)))?;

        // Update MIME database
        let cmd = if system { "update-mime-database" } else { "update-mime-database" };
        let dir = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("mime")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/mime")
        };
        std::process::Command::new(cmd).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update MIME database: {}", e)))?;

        // Update icon cache
        let cmd = "gtk-update-icon-cache";
        let dir = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("icons/hicolor")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/icons/hicolor")
        };
        std::process::Command::new(cmd).args(["-f", "-t"]).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update icon cache: {}", e)))?;

        Ok(())
    }
}

/// Create desktop entry for package
pub fn create_desktop_entry(
    name: String,
    exec: String,
    icon: Option<String>,
    categories: Option<String>,
) -> DesktopEntry {
    let mut entry = DesktopEntry::new_application(name, exec);
    if let Some(icon) = icon {
        entry = entry.with_icon(icon);
    }
    if let Some(categories) = categories {
        entry = entry.with_categories(categories);
    }
    entry
}

/// Create MIME type for package
pub fn create_mime_type(
    mime_type: String,
    name: String,
    globs: Vec<String>,
) -> MimeType {
    let mut mime = MimeType::new(mime_type, name);
    for glob in globs {
        mime.add_glob(glob);
    }
    mime
}