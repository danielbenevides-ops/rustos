//! Desktop integration (.desktop files, MIME types, icons).

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use crate::{Error, Result};

/// Desktop entry (.desktop file)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopEntry {
    /// Entry type (Application, Link, Directory)
    #[serde(rename = "Type")]
    pub entry_type: DesktopEntryType,
    /// Application name
    #[serde(rename = "Name")]
    pub name: String,
    /// Generic name
    #[serde(rename = "GenericName", skip_serializing_if = "Option::is_none")]
    pub generic_name: Option<String>,
    /// Comment/tooltip
    #[serde(rename = "Comment", skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Executable command
    #[serde(rename = "Exec", skip_serializing_if = "Option::is_none")]
    pub exec: Option<String>,
    /// Icon name or path
    #[serde(rename = "Icon", skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Terminal required
    #[serde(rename = "Terminal", skip_serializing_if = "Option::is_none")]
    pub terminal: Option<bool>,
    /// Categories
    #[serde(rename = "Categories", skip_serializing_if = "Option::is_none")]
    pub categories: Option<String>,
    /// MIME types
    #[serde(rename = "MimeType", skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// Startup notify
    #[serde(rename = "StartupNotify", skip_serializing_if = "Option::is_none")]
    pub startup_notify: Option<bool>,
    /// Startup WM class
    #[serde(rename = "StartupWMClass", skip_serializing_if = "Option::is_none")]
    pub startup_wm_class: Option<String>,
    /// Path to run in
    #[serde(rename = "Path", skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Only show in specific environments
    #[serde(rename = "OnlyShowIn", skip_serializing_if = "Option::is_none")]
    pub only_show_in: Option<String>,
    /// Don't show in specific environments
    #[serde(rename = "NotShowIn", skip_serializing_if = "Option::is_none")]
    pub not_show_in: Option<String>,
    /// Try exec (for validation)
    #[serde(rename = "TryExec", skip_serializing_if = "Option::is_none")]
    pub try_exec: Option<String>,
    /// Actions
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub actions: HashMap<String, DesktopAction>,
    /// Additional fields
    #[serde(flatten, skip_serializing_if = "HashMap::is_empty")]
    pub extra: HashMap<String, String>,
}

impl DesktopEntry {
    /// Create a new application desktop entry
    pub fn new_application(name: String, exec: String) -> Self {
        Self {
            entry_type: DesktopEntryType::Application,
            name,
            generic_name: None,
            comment: None,
            exec: Some(exec),
            icon: None,
            terminal: Some(false),
            categories: None,
            mime_type: None,
            startup_notify: Some(true),
            startup_wm_class: None,
            path: None,
            only_show_in: None,
            not_show_in: None,
            try_exec: None,
            actions: HashMap::new(),
            extra: HashMap::new(),
        }
    }

    /// Create a new link desktop entry
    pub fn new_link(name: String, url: String) -> Self {
        Self {
            entry_type: DesktopEntryType::Link,
            name,
            generic_name: None,
            comment: None,
            exec: None,
            icon: None,
            terminal: None,
            categories: None,
            mime_type: None,
            startup_notify: None,
            startup_wm_class: None,
            path: None,
            only_show_in: None,
            not_show_in: None,
            try_exec: None,
            actions: HashMap::new(),
            extra: {
                let mut m = HashMap::new();
                m.insert("URL".to_string(), url);
                m
            },
        }
    }

    /// Create a new directory menu entry
    pub fn new_directory(name: String, icon: String) -> Self {
        Self {
            entry_type: DesktopEntryType::Directory,
            name,
            generic_name: None,
            comment: None,
            exec: None,
            icon: Some(icon),
            terminal: None,
            categories: None,
            mime_type: None,
            startup_notify: None,
            startup_wm_class: None,
            path: None,
            only_show_in: None,
            not_show_in: None,
            try_exec: None,
            actions: HashMap::new(),
            extra: HashMap::new(),
        }
    }

    /// Set generic name
    pub fn with_generic_name(mut self, name: String) -> Self {
        self.generic_name = Some(name);
        self
    }

    /// Set comment
    pub fn with_comment(mut self, comment: String) -> Self {
        self.comment = Some(comment);
        self
    }

    /// Set icon
    pub fn with_icon(mut self, icon: String) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Set terminal
    pub fn with_terminal(mut self, terminal: bool) -> Self {
        self.terminal = Some(terminal);
        self
    }

    /// Set categories
    pub fn with_categories(mut self, categories: String) -> Self {
        self.categories = Some(categories);
        self
    }

    /// Set MIME types
    pub fn with_mime_type(mut self, mime_type: String) -> Self {
        self.mime_type = Some(mime_type);
        self
    }

    /// Set startup notify
    pub fn with_startup_notify(mut self, notify: bool) -> Self {
        self.startup_notify = Some(notify);
        self
    }

    /// Set startup WM class
    pub fn with_startup_wm_class(mut self, wm_class: String) -> Self {
        self.startup_wm_class = Some(wm_class);
        self
    }

    /// Set path
    pub fn with_path(mut self, path: String) -> Self {
        self.path = Some(path);
        self
    }

    /// Set only show in
    pub fn with_only_show_in(mut self, envs: String) -> Self {
        self.only_show_in = Some(envs);
        self
    }

    /// Set not show in
    pub fn with_not_show_in(mut self, envs: String) -> Self {
        self.not_show_in = Some(envs);
        self
    }

    /// Set try exec
    pub fn with_try_exec(mut self, try_exec: String) -> Self {
        self.try_exec = Some(try_exec);
        self
    }

    /// Add action
    pub fn add_action(&mut self, action: DesktopAction) {
        self.actions.insert(action.id.clone(), action);
    }

    /// Set extra field
    pub fn set_extra(&mut self, key: String, value: String) {
        self.extra.insert(key, value);
    }

    /// Serialize to .desktop file format
    pub fn to_desktop_file(&self) -> String {
        let mut lines = vec!["[Desktop Entry]".to_string()];
        
        lines.push(format!("Type={}", self.entry_type));
        lines.push(format!("Name={}", self.name));
        
        if let Some(v) = &self.generic_name {
            lines.push(format!("GenericName={}", v));
        }
        if let Some(v) = &self.comment {
            lines.push(format!("Comment={}", v));
        }
        if let Some(v) = &self.exec {
            lines.push(format!("Exec={}", v));
        }
        if let Some(v) = &self.icon {
            lines.push(format!("Icon={}", v));
        }
        if let Some(v) = self.terminal {
            lines.push(format!("Terminal={}", if v { "true" } else { "false" }));
        }
        if let Some(v) = &self.categories {
            lines.push(format!("Categories={}", v));
        }
        if let Some(v) = &self.mime_type {
            lines.push(format!("MimeType={}", v));
        }
        if let Some(v) = self.startup_notify {
            lines.push(format!("StartupNotify={}", if v { "true" } else { "false" }));
        }
        if let Some(v) = &self.startup_wm_class {
            lines.push(format!("StartupWMClass={}", v));
        }
        if let Some(v) = &self.path {
            lines.push(format!("Path={}", v));
        }
        if let Some(v) = &self.only_show_in {
            lines.push(format!("OnlyShowIn={}", v));
        }
        if let Some(v) = &self.not_show_in {
            lines.push(format!("NotShowIn={}", v));
        }
        if let Some(v) = &self.try_exec {
            lines.push(format!("TryExec={}", v));
        }
        
        for (k, v) in &self.extra {
            lines.push(format!("{}={}", k, v));
        }
        
        // Actions
        for (id, action) in &self.actions {
            lines.push("".to_string());
            lines.push(format!("[Desktop Action {}]", id));
            lines.push(format!("Name={}", action.name));
            if let Some(v) = &action.exec {
                lines.push(format!("Exec={}", v));
            }
            if let Some(v) = &action.icon {
                lines.push(format!("Icon={}", v));
            }
        }
        
        lines.join("\n") + "\n"
    }

    /// Parse from .desktop file format
    pub fn from_desktop_file(content: &str) -> Result<Self> {
        let mut entry = Self::new_application("Unknown".into(), "".into());
        let mut current_section = "Desktop Entry";
        let mut current_action: Option<DesktopAction> = None;
        let mut action_id: Option<String> = None;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                // Save previous action
                if let (Some(id), Some(action)) = (action_id.take(), current_action.take()) {
                    entry.actions.insert(id, action);
                }

                current_section = &line[1..line.len()-1];
                if current_section.starts_with("Desktop Action ") {
                    action_id = Some(current_section["Desktop Action ".len()..].to_string());
                    current_action = Some(DesktopAction::new(action_id.as_ref().unwrap().clone()));
                } else {
                    current_section = "Desktop Entry";
                }
                continue;
            }

            if let Some(eq_pos) = line.find('=') {
                let key = &line[..eq_pos];
                let value = &line[eq_pos+1..];

                match current_section {
                    "Desktop Entry" => entry.set_field(key, value),
                    _ => {
                        if let Some(action) = &mut current_action {
                            action.set_field(key, value);
                        }
                    }
                }
            }
        }

        // Save last action
        if let (Some(id), Some(action)) = (action_id, current_action) {
            entry.actions.insert(id, action);
        }

        Ok(entry)
    }

    fn set_field(&mut self, key: &str, value: &str) {
        match key {
            "Type" => self.entry_type = value.parse().unwrap_or(DesktopEntryType::Application),
            "Name" => self.name = value.to_string(),
            "GenericName" => self.generic_name = Some(value.to_string()),
            "Comment" => self.comment = Some(value.to_string()),
            "Exec" => self.exec = Some(value.to_string()),
            "Icon" => self.icon = Some(value.to_string()),
            "Terminal" => self.terminal = Some(value == "true"),
            "Categories" => self.categories = Some(value.to_string()),
            "MimeType" => self.mime_type = Some(value.to_string()),
            "StartupNotify" => self.startup_notify = Some(value == "true"),
            "StartupWMClass" => self.startup_wm_class = Some(value.to_string()),
            "Path" => self.path = Some(value.to_string()),
            "OnlyShowIn" => self.only_show_in = Some(value.to_string()),
            "NotShowIn" => self.not_show_in = Some(value.to_string()),
            "TryExec" => self.try_exec = Some(value.to_string()),
            _ => { self.extra.insert(key.to_string(), value.to_string()); }
        }
    }

    /// Validate the desktop entry
    pub fn validate(&self) -> Result<()> {
        if self.name.is_empty() {
            return Err(Error::DesktopIntegration("Name is required".into()));
        }
        if self.entry_type == DesktopEntryType::Application && self.exec.is_none() {
            return Err(Error::DesktopIntegration("Exec is required for Application type".into()));
        }
        if self.entry_type == DesktopEntryType::Link && !self.extra.contains_key("URL") {
            return Err(Error::DesktopIntegration("URL is required for Link type".into()));
        }
        Ok(())
    }

    /// Install to system/applications directory
    pub fn install_system(&self, app_id: &str) -> Result<PathBuf> {
        let path = dirs::data_dir()
            .ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
            .join("applications")
            .join(format!("{}.desktop", app_id));
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, self.to_desktop_file())?;
        Ok(path)
    }

    /// Install to user applications directory
    pub fn install_user(&self, app_id: &str) -> Result<PathBuf> {
        let path = dirs::home_dir()
            .ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?
            .join(".local/share/applications")
            .join(format!("{}.desktop", app_id));
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, self.to_desktop_file())?;
        Ok(path)
    }
}

/// Desktop entry type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DesktopEntryType {
    Application,
    Link,
    Directory,
}

impl fmt::Display for DesktopEntryType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DesktopEntryType::Application => write!(f, "Application"),
            DesktopEntryType::Link => write!(f, "Link"),
            DesktopEntryType::Directory => write!(f, "Directory"),
        }
    }
}

impl std::str::FromStr for DesktopEntryType {
    type Err = crate::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "application" => Ok(DesktopEntryType::Application),
            "link" => Ok(DesktopEntryType::Link),
            "directory" => Ok(DesktopEntryType::Directory),
            _ => Err(Error::invalid_format(format!("Invalid desktop entry type: {}", s))),
        }
    }
}

/// Desktop action
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopAction {
    /// Action ID
    pub id: String,
    /// Action name
    pub name: String,
    /// Exec command
    pub exec: Option<String>,
    /// Icon
    pub icon: Option<String>,
}

impl DesktopAction {
    pub fn new(id: String) -> Self {
        Self {
            id,
            name: String::new(),
            exec: None,
            icon: None,
        }
    }

    fn set_field(&mut self, key: &str, value: &str) {
        match key {
            "Name" => self.name = value.to_string(),
            "Exec" => self.exec = Some(value.to_string()),
            "Icon" => self.icon = Some(value.to_string()),
            _ => {}
        }
    }
}

/// MIME type definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MimeType {
    /// MIME type (e.g., "application/vnd.myapp")
    pub mime_type: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub comment: Option<String>,
    /// Glob patterns
    pub globs: Vec<String>,
    /// Magic rules (file signatures)
    pub magic: Vec<MagicRule>,
    /// Parent MIME types
    pub parents: Vec<String>,
    /// Icon name
    pub icon: Option<String>,
    /// Application to open with
    pub default_app: Option<String>,
}

impl MimeType {
    /// Create a new MIME type
    pub fn new(mime_type: String, name: String) -> Self {
        Self {
            mime_type,
            name,
            comment: None,
            globs: Vec::new(),
            magic: Vec::new(),
            parents: Vec::new(),
            icon: None,
            default_app: None,
        }
    }

    /// Add glob pattern
    pub fn add_glob(&mut self, pattern: String) {
        self.globs.push(pattern);
    }

    /// Add magic rule
    pub fn add_magic(&mut self, rule: MagicRule) {
        self.magic.push(rule);
    }

    /// Generate MIME info XML
    pub fn to_xml(&self) -> String {
        let mut xml = String::new();
        xml.push_str(&format!("  <mime-type type=\"{}\">\n", self.mime_type));
        xml.push_str(&format!("    <comment>{}</comment>\n", self.name));
        if let Some(c) = &self.comment {
            xml.push_str(&format!("    <comment xml:lang=\"en\">{}</comment>\n", c));
        }
        for glob in &self.globs {
            xml.push_str(&format!("    <glob pattern=\"{}\"/>\n", glob));
        }
        for magic in &self.magic {
            xml.push_str(&magic.to_xml());
        }
        for parent in &self.parents {
            xml.push_str(&format!("    <sub-class-of type=\"{}\"/>\n", parent));
        }
        if let Some(icon) = &self.icon {
            xml.push_str(&format!("    <icon name=\"{}\"/>\n", icon));
        }
        if let Some(app) = &self.default_app {
            xml.push_str(&format!("    <default-app>{}</default-app>\n", app));
        }
        xml.push_str("  </mime-type>\n");
        xml
    }
}

/// Magic rule for file type detection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagicRule {
    /// Priority
    pub priority: u32,
    /// Offset
    pub offset: u32,
    /// Value (bytes)
    pub value: Vec<u8>,
    /// Mask (optional)
    pub mask: Option<Vec<u8>>,
    /// Type (string, byte, etc.)
    pub match_type: MagicMatchType,
}

impl MagicRule {
    pub fn new(offset: u32, value: Vec<u8>) -> Self {
        Self {
            priority: 50,
            offset,
            value,
            mask: None,
            match_type: MagicMatchType::String,
        }
    }

    fn to_xml(&self) -> String {
        let mut xml = String::new();
        xml.push_str("    <magic priority=\"");
        xml.push_str(&self.priority.to_string());
        xml.push_str("\">\n");
        xml.push_str("      <match");
        xml.push_str(&format!(" type=\"{}\"", self.match_type));
        xml.push_str(&format!(" offset=\"{}\"", self.offset));
        xml.push_str(&format!(" value=\"{}\"", hex::encode(&self.value)));
        if let Some(mask) = &self.mask {
            xml.push_str(&format!(" mask=\"{}\"", hex::encode(mask)));
        }
        xml.push_str("/>\n");
        xml.push_str("    </magic>\n");
        xml
    }
}

/// Magic match type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MagicMatchType {
    String,
    Byte,
    Short,
    Long,
    Quad,
    Date,
    Qdate,
    Ldate,
    Qldate,
    Host,
    Net,
    Indirect,
}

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
}

/// Icon directory type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconDirectoryType {
    Fixed,
    Scalable,
    Threshold,
}

/// Desktop integration manager
#[derive(Debug, Clone)]
pub struct DesktopIntegration {
    /// Application ID
    pub app_id: String,
    /// Desktop entries
    pub desktop_entries: Vec<DesktopEntry>,
    /// MIME types
    pub mime_types: Vec<MimeType>,
    /// Icon theme
    pub icon_theme: Option<IconTheme>,
    /// Icons (name -> path)
    pub icons: HashMap<String, PathBuf>,
}

impl DesktopIntegration {
    /// Create new desktop integration
    pub fn new(app_id: String) -> Self {
        Self {
            app_id,
            desktop_entries: Vec::new(),
            mime_types: Vec::new(),
            icon_theme: None,
            icons: HashMap::new(),
        }
    }

    /// Add desktop entry
    pub fn add_desktop_entry(&mut self, entry: DesktopEntry) {
        self.desktop_entries.push(entry);
    }

    /// Add MIME type
    pub fn add_mime_type(&mut self, mime: MimeType) {
        self.mime_types.push(mime);
    }

    /// Set icon theme
    pub fn set_icon_theme(&mut self, theme: IconTheme) {
        self.icon_theme = Some(theme);
    }

    /// Add icon
    pub fn add_icon(&mut self, name: String, path: PathBuf) {
        self.icons.insert(name, path);
    }

    /// Install all desktop integration
    pub fn install(&self, system: bool) -> Result<()> {
        // Install desktop entries
        for entry in &self.desktop_entries {
            entry.validate()?;
            if system {
                entry.install_system(&self.app_id)?;
            } else {
                entry.install_user(&self.app_id)?;
            }
        }

        // Install MIME types
        for mime in &self.mime_types {
            self.install_mime_type(mime, system)?;
        }

        // Install icons
        self.install_icons(system)?;

        // Update desktop database
        self.update_desktop_database(system)?;

        // Update MIME database
        self.update_mime_database(system)?;

        // Update icon cache
        self.update_icon_cache(system)?;

        Ok(())
    }

    fn install_mime_type(&self, mime: &MimeType, system: bool) -> Result<()> {
        let base = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let mime_dir = base.join("share/mime/packages");
        std::fs::create_dir_all(&mime_dir)?;
        let path = mime_dir.join(format!("{}.xml", self.app_id));
        let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n{}</mime-info>\n", mime.to_xml());
        std::fs::write(&path, xml)?;
        Ok(())
    }

    fn install_icons(&self, system: bool) -> Result<()> {
        let base = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let icon_base = base.join("share/icons/hicolor");
        std::fs::create_dir_all(&icon_base)?;

        for (name, path) in &self.icons {
            if path.exists() {
                // Determine size from path or use scalable
                let target = icon_base.join("scalable/apps").join(format!("{}.svg", name));
                std::fs::create_dir_all(target.parent().unwrap())?;
                std::fs::copy(path, target)?;
            }
        }

        if let Some(theme) = &self.icon_theme {
            let theme_dir = icon_base.parent().unwrap().join(&self.app_id);
            std::fs::create_dir_all(&theme_dir)?;
            std::fs::write(theme_dir.join("index.theme"), theme.to_index_theme())?;
        }

        Ok(())
    }

    fn update_desktop_database(&self, system: bool) -> Result<()> {
        let cmd = if system { "update-desktop-database" } else { "update-desktop-database" };
        let dir = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("applications")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/applications")
        };
        std::process::Command::new(cmd).arg(dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update desktop database: {}", e)))?;
        Ok(())
    }

    fn update_mime_database(&self, system: bool) -> Result<()> {
        let cmd = if system { "update-mime-database" } else { "update-mime-database" };
        let dir = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("mime")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/mime")
        };
        std::process::Command::new(cmd).arg(dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update MIME database: {}", e)))?;
        Ok(())
    }

    fn update_icon_cache(&self, system: bool) -> Result<()> {
        let cmd = "gtk-update-icon-cache";
        let dir = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("icons/hicolor")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/icons/hicolor")
        };
        std::process::Command::new(cmd).args(["-f", "-t"]).arg(dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update icon cache: {}", e)))?;
        Ok(())
    }

    /// Uninstall all desktop integration
    pub fn uninstall(&self, system: bool) -> Result<()> {
        // Remove desktop entries
        for entry in &self.desktop_entries {
            let path = if system {
                dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("applications").join(format!("{}.desktop", self.app_id))
            } else {
                dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/applications").join(format!("{}.desktop", self.app_id))
            };
            if path.exists() {
                std::fs::remove_file(path)?;
            }
        }

        // Remove MIME types
        let base = if system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let mime_path = base.join("share/mime/packages").join(format!("{}.xml", self.app_id));
        if mime_path.exists() {
            std::fs::remove_file(mime_path)?;
        }

        // Remove icons
        let icon_base = base.join("share/icons/hicolor");
        let app_icon_dir = icon_base.parent().unwrap().join(&self.app_id);
        if app_icon_dir.exists() {
            std::fs::remove_dir_all(app_icon_dir)?;
        }

        // Update databases
        self.update_desktop_database(system)?;
        self.update_mime_database(system)?;
        self.update_icon_cache(system)?;

        Ok(())
    }
}

use std::fmt;