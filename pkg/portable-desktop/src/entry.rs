//! Desktop entry (.desktop file) handling.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result};
use serde::{Deserialize, Serialize};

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
        let mut extra = HashMap::new();
        extra.insert("URL".to_string(), url);
        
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
            extra,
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

impl std::fmt::Display for DesktopEntryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DesktopEntryType::Application => write!(f, "Application"),
            DesktopEntryType::Link => write!(f, "Link"),
            DesktopEntryType::Directory => write!(f, "Directory"),
        }
    }
}

impl std::str::FromStr for DesktopEntryType {
    type Err = Error;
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

/// Desktop entry builder
pub struct DesktopEntryBuilder {
    entry: DesktopEntry,
}

impl DesktopEntryBuilder {
    pub fn new(name: String, exec: String) -> Self {
        Self {
            entry: DesktopEntry::new_application(name, exec),
        }
    }

    pub fn link(name: String, url: String) -> Self {
        Self {
            entry: DesktopEntry::new_link(name, url),
        }
    }

    pub fn directory(name: String, icon: String) -> Self {
        Self {
            entry: DesktopEntry::new_directory(name, icon),
        }
    }

    pub fn generic_name(mut self, name: String) -> Self {
        self.entry.generic_name = Some(name);
        self
    }

    pub fn comment(mut self, comment: String) -> Self {
        self.entry.comment = Some(comment);
        self
    }

    pub fn icon(mut self, icon: String) -> Self {
        self.entry.icon = Some(icon);
        self
    }

    pub fn terminal(mut self, terminal: bool) -> Self {
        self.entry.terminal = Some(terminal);
        self
    }

    pub fn categories(mut self, categories: String) -> Self {
        self.entry.categories = Some(categories);
        self
    }

    pub fn mime_type(mut self, mime_type: String) -> Self {
        self.entry.mime_type = Some(mime_type);
        self
    }

    pub fn startup_notify(mut self, notify: bool) -> Self {
        self.entry.startup_notify = Some(notify);
        self
    }

    pub fn startup_wm_class(mut self, wm_class: String) -> Self {
        self.entry.startup_wm_class = Some(wm_class);
        self
    }

    pub fn path(mut self, path: String) -> Self {
        self.entry.path = Some(path);
        self
    }

    pub fn only_show_in(mut self, envs: String) -> Self {
        self.entry.only_show_in = Some(envs);
        self
    }

    pub fn not_show_in(mut self, envs: String) -> Self {
        self.entry.not_show_in = Some(envs);
        self
    }

    pub fn try_exec(mut self, try_exec: String) -> Self {
        self.entry.try_exec = Some(try_exec);
        self
    }

    pub fn action(mut self, action: DesktopAction) -> Self {
        self.entry.add_action(action);
        self
    }

    pub fn extra(mut self, key: String, value: String) -> Self {
        self.entry.set_extra(key, value);
        self
    }

    pub fn build(self) -> Result<DesktopEntry> {
        self.entry.validate()?;
        Ok(self.entry)
    }
}