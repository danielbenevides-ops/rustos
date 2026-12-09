//! Icon theme handling.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result};
use serde::{Deserialize, Serialize};

/// Icon theme specification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconTheme {
    /// Theme name
    pub name: String,
    /// Comment
    pub comment: Option<String>,
    /// Inherits from
    pub inherits: Vec<String>,
    /// Directories
    pub directories: Vec<IconDirectory>,
    /// Hidden
    pub hidden: bool,
    /// Example icon
    pub example: Option<String>,
}

impl IconTheme {
    /// Create new icon theme
    pub fn new(name: String) -> Self {
        Self {
            name,
            comment: None,
            inherits: vec!["hicolor".to_string()],
            directories: Vec::new(),
            hidden: false,
            example: None,
        }
    }

    /// Add directory
    pub fn add_directory(&mut self, dir: IconDirectory) {
        self.directories.push(dir);
    }

    /// Add multiple directories
    pub fn add_directories(&mut self, dirs: Vec<IconDirectory>) {
        self.directories.extend(dirs);
    }

    /// Set comment
    pub fn with_comment(mut self, comment: String) -> Self {
        self.comment = Some(comment);
        self
    }

    /// Set inherits
    pub fn with_inherits(mut self, inherits: Vec<String>) -> Self {
        self.inherits = inherits;
        self
    }

    /// Set hidden
    pub fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Set example
    pub fn with_example(mut self, example: String) -> Self {
        self.example = Some(example);
        self
    }

    /// Generate index.theme file
    pub fn to_index_theme(&self) -> String {
        let mut content = String::new();
        content.push_str("[Icon Theme]\n");
        content.push_str(&format!("Name={}\n", self.name));
        if let Some(c) = &self.comment {
            content.push_str(&format!("Comment={}\n", c));
        }
        if !self.inherits.is_empty() {
            content.push_str(&format!("Inherits={}\n", self.inherits.join(",")));
        }
        if self.hidden {
            content.push_str("Hidden=true\n");
        }
        if let Some(e) = &self.example {
            content.push_str(&format!("Example={}\n", e));
        }
        content.push('\n');
        for dir in &self.directories {
            content.push_str(&dir.to_config());
        }
        content
    }

    /// Validate icon theme
    pub fn validate(&self) -> Result<()> {
        if self.name.is_empty() {
            return Err(Error::DesktopIntegration("Icon theme name is required".into()));
        }
        if self.directories.is_empty() {
            return Err(Error::DesktopIntegration("At least one directory is required".into()));
        }
        Ok(())
    }

    /// Save to file
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        std::fs::write(path, self.to_index_theme())?;
        Ok(())
    }

    /// Load from file
    pub fn load(path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        Self::parse(&content)
    }

    fn parse(content: &str) -> Result<Self> {
        let mut theme = Self::new(String::new());
        let mut current_section = "";
        let mut current_dir: Option<IconDirectory> = None;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                // Save previous directory
                if let Some(dir) = current_dir.take() {
                    theme.directories.push(dir);
                }

                current_section = &line[1..line.len()-1];
                if current_section != "Icon Theme" {
                    current_dir = Some(IconDirectory::parse(current_section)?);
                }
                continue;
            }

            if let Some(eq_pos) = line.find('=') {
                let key = &line[..eq_pos];
                let value = &line[eq_pos+1..];

                if current_section == "Icon Theme" {
                    match key {
                        "Name" => theme.name = value.to_string(),
                        "Comment" => theme.comment = Some(value.to_string()),
                        "Inherits" => theme.inherits = value.split(',').map(|s| s.trim().to_string()).collect(),
                        "Hidden" => theme.hidden = value == "true",
                        "Example" => theme.example = Some(value.to_string()),
                        _ => {}
                    }
                } else if let Some(dir) = &mut current_dir {
                    dir.set_field(key, value);
                }
            }
        }

        if let Some(dir) = current_dir {
            theme.directories.push(dir);
        }

        Ok(theme)
    }
}

/// Icon directory
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconDirectory {
    /// Size (e.g., "48x48")
    pub size: String,
    /// Context (e.g., "apps", "mimetypes")
    pub context: String,
    /// Type (Fixed, Scalable, Threshold)
    pub dir_type: IconDirectoryType,
    /// Min size (for Threshold)
    pub min_size: Option<u32>,
    /// Max size (for Threshold)
    pub max_size: Option<u32>,
    /// Threshold (for Threshold)
    pub threshold: Option<u32>,
}

impl IconDirectory {
    pub fn fixed(size: &str, context: &str) -> Self {
        Self {
            size: size.to_string(),
            context: context.to_string(),
            dir_type: IconDirectoryType::Fixed,
            min_size: None,
            max_size: None,
            threshold: None,
        }
    }

    pub fn scalable(size: &str, context: &str, min_size: u32, max_size: u32) -> Self {
        Self {
            size: size.to_string(),
            context: context.to_string(),
            dir_type: IconDirectoryType::Scalable,
            min_size: Some(min_size),
            max_size: Some(max_size),
            threshold: None,
        }
    }

    pub fn threshold(size: &str, context: &str, threshold: u32) -> Self {
        Self {
            size: size.to_string(),
            context: context.to_string(),
            dir_type: IconDirectoryType::Threshold,
            min_size: None,
            max_size: None,
            threshold: Some(threshold),
        }
    }

    fn to_config(&self) -> String {
        let mut content = String::new();
        content.push_str(&format!("[{}/{}]\n", self.size, self.context));
        content.push_str(&format!("Type={}\n", self.dir_type));
        if let Some(v) = self.min_size {
            content.push_str(&format!("MinSize={}\n", v));
        }
        if let Some(v) = self.max_size {
            content.push_str(&format!("MaxSize={}\n", v));
        }
        if let Some(v) = self.threshold {
            content.push_str(&format!("Threshold={}\n", v));
        }
        content.push('\n');
        content
    }

    fn parse(section: &str) -> Result<Self> {
        // Section format: "size/context"
        let parts: Vec<&str> = section.split('/').collect();
        if parts.len() != 2 {
            return Err(Error::DesktopIntegration(format!("Invalid icon directory section: {}", section)));
        }

        let mut dir = Self::fixed(parts[0], parts[1]);

        // The actual parsing would continue with the fields
        // This is simplified
        Ok(dir)
    }

    fn set_field(&mut self, key: &str, value: &str) {
        match key {
            "Type" => self.dir_type = value.parse().unwrap_or(IconDirectoryType::Fixed),
            "MinSize" => self.min_size = value.parse().ok(),
            "MaxSize" => self.max_size = value.parse().ok(),
            "Threshold" => self.threshold = value.parse().ok(),
            _ => {}
        }
    }
}

/// Icon directory type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconDirectoryType {
    Fixed,
    Scalable,
    Threshold,
}

impl std::fmt::Display for IconDirectoryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IconDirectoryType::Fixed => write!(f, "Fixed"),
            IconDirectoryType::Scalable => write!(f, "Scalable"),
            IconDirectoryType::Threshold => write!(f, "Threshold"),
        }
    }
}

impl std::str::FromStr for IconDirectoryType {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "fixed" => Ok(IconDirectoryType::Fixed),
            "scalable" => Ok(IconDirectoryType::Scalable),
            "threshold" => Ok(IconDirectoryType::Threshold),
            _ => Err(Error::invalid_format(format!("Invalid icon directory type: {}", s))),
        }
    }
}

/// Icon theme builder
pub struct IconThemeBuilder {
    theme: IconTheme,
}

impl IconThemeBuilder {
    pub fn new(name: String) -> Self {
        Self {
            theme: IconTheme::new(name),
        }
    }

    pub fn comment(mut self, comment: String) -> Self {
        self.theme.comment = Some(comment);
        self
    }

    pub fn inherits(mut self, inherits: Vec<String>) -> Self {
        self.theme.inherits = inherits;
        self
    }

    pub fn hidden(mut self, hidden: bool) -> Self {
        self.theme.hidden = hidden;
        self
    }

    pub fn example(mut self, example: String) -> Self {
        self.theme.example = Some(example);
        self
    }

    pub fn directory(mut self, dir: IconDirectory) -> Self {
        self.theme.add_directory(dir);
        self
    }

    pub fn fixed_dir(mut self, size: &str, context: &str) -> Self {
        self.theme.add_directory(IconDirectory::fixed(size, context));
        self
    }

    pub fn scalable_dir(mut self, size: &str, context: &str, min: u32, max: u32) -> Self {
        self.theme.add_directory(IconDirectory::scalable(size, context, min, max));
        self
    }

    pub fn threshold_dir(mut self, size: &str, context: &str, threshold: u32) -> Self {
        self.theme.add_directory(IconDirectory::threshold(size, context, threshold));
        self
    }

    pub fn build(mut self) -> Result<IconTheme> {
        self.theme.validate()?;
        Ok(self.theme)
    }
}

/// Standard icon theme (hicolor-compatible)
pub fn standard_icon_theme(name: String) -> IconTheme {
    IconThemeBuilder::new(name)
        .comment("Standard icon theme".to_string())
        .inherits(vec!["hicolor".to_string()])
        .fixed_dir("16x16", "apps")
        .fixed_dir("22x22", "apps")
        .fixed_dir("24x24", "apps")
        .fixed_dir("32x32", "apps")
        .fixed_dir("48x48", "apps")
        .fixed_dir("64x64", "apps")
        .fixed_dir("128x128", "apps")
        .fixed_dir("256x256", "apps")
        .fixed_dir("512x512", "apps")
        .scalable_dir("scalable", "apps", 16, 512)
        .fixed_dir("16x16", "mimetypes")
        .fixed_dir("22x22", "mimetypes")
        .fixed_dir("24x24", "mimetypes")
        .fixed_dir("32x32", "mimetypes")
        .fixed_dir("48x48", "mimetypes")
        .fixed_dir("64x64", "mimetypes")
        .fixed_dir("128x128", "mimetypes")
        .fixed_dir("256x256", "mimetypes")
        .build()
        .unwrap()
}

/// Icon manager for installing and managing icons
pub struct IconManager {
    system_path: PathBuf,
    user_path: PathBuf,
}

impl IconManager {
    pub fn new() -> Result<Self> {
        let system_path = dirs::data_dir()
            .ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
            .join("icons");
        let user_path = dirs::home_dir()
            .ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?
            .join(".local/share/icons");

        Ok(Self { system_path, user_path })
    }

    /// Install icon
    pub fn install(&self, theme: &str, context: &str, size: &str, name: &str, source: &PathBuf, system: bool) -> Result<()> {
        let base = if system { &self.system_path } else { &self.user_path };
        let target_dir = base.join(theme).join(size).join(context);
        std::fs::create_dir_all(&target_dir)?;

        let target = target_dir.join(format!("{}.png", name));
        std::fs::copy(source, &target)?;

        // Update icon cache
        self.update_cache(system)?;

        Ok(())
    }

    /// Install scalable icon (SVG)
    pub fn install_scalable(&self, theme: &str, context: &str, name: &str, source: &PathBuf, system: bool) -> Result<()> {
        let base = if system { &self.system_path } else { &self.user_path };
        let target_dir = base.join(theme).join("scalable").join(context);
        std::fs::create_dir_all(&target_dir)?;

        let target = target_dir.join(format!("{}.svg", name));
        std::fs::copy(source, &target)?;

        self.update_cache(system)?;

        Ok(())
    }

    /// Uninstall icon
    pub fn uninstall(&self, theme: &str, context: &str, size: &str, name: &str, system: bool) -> Result<()> {
        let base = if system { &self.system_path } else { &self.user_path };
        let target = base.join(theme).join(size).join(context).join(format!("{}.png", name));

        if target.exists() {
            std::fs::remove_file(target)?;
            self.update_cache(system)?;
        }

        Ok(())
    }

    /// Update icon cache
    pub fn update_cache(&self, system: bool) -> Result<()> {
        let cmd = "gtk-update-icon-cache";
        let dir = if system { &self.system_path } else { &self.user_path };
        let hicolor = dir.join("hicolor");

        std::process::Command::new(cmd).args(["-f", "-t"]).arg(&hicolor).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update icon cache: {}", e)))?;

        Ok(())
    }

    /// Install icon theme
    pub fn install_theme(&self, theme: &IconTheme, system: bool) -> Result<()> {
        let base = if system { &self.system_path } else { &self.user_path };
        let theme_dir = base.join(&theme.name);
        std::fs::create_dir_all(&theme_dir)?;

        // Write index.theme
        theme.save(&theme_dir.join("index.theme"))?;

        // Create directories
        for dir in &theme.directories {
            let dir_path = theme_dir.join(&dir.size).join(&dir.context);
            std::fs::create_dir_all(&dir_path)?;
        }

        self.update_cache(system)?;

        Ok(())
    }
}

impl Default for IconManager {
    fn default() -> Self {
        Self::new().unwrap()
    }
}