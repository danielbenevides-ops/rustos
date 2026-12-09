//! MIME type definitions and handling.

use std::collections::HashMap;
use portable_core::{Error, Result};
use serde::{Deserialize, Serialize};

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
    /// Additional attributes
    #[serde(flatten, skip_serializing_if = "HashMap::is_empty")]
    pub attributes: HashMap<String, String>,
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
            attributes: HashMap::new(),
        }
    }

    /// Add glob pattern
    pub fn add_glob(&mut self, pattern: String) {
        self.globs.push(pattern);
    }

    /// Add multiple glob patterns
    pub fn add_globs(&mut self, patterns: Vec<String>) {
        self.globs.extend(patterns);
    }

    /// Add magic rule
    pub fn add_magic(&mut self, rule: MagicRule) {
        self.magic.push(rule);
    }

    /// Add parent MIME type
    pub fn add_parent(&mut self, parent: String) {
        self.parents.push(parent);
    }

    /// Set icon
    pub fn with_icon(mut self, icon: String) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Set default application
    pub fn with_default_app(mut self, app: String) -> Self {
        self.default_app = Some(app);
        self
    }

    /// Set attribute
    pub fn set_attribute(&mut self, key: String, value: String) {
        self.attributes.insert(key, value);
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
        for (key, value) in &self.attributes {
            xml.push_str(&format!("    <{}>{}</{}>\n", key, value, key));
        }
        xml.push_str("  </mime-type>\n");
        xml
    }

    /// Validate MIME type
    pub fn validate(&self) -> Result<()> {
        if self.mime_type.is_empty() {
            return Err(Error::DesktopIntegration("MIME type is required".into()));
        }
        if self.name.is_empty() {
            return Err(Error::DesktopIntegration("MIME type name is required".into()));
        }
        if !self.mime_type.contains('/') {
            return Err(Error::DesktopIntegration("Invalid MIME type format".into()));
        }
        Ok(())
    }

    /// Check if filename matches glob patterns
    pub fn matches_filename(&self, filename: &str) -> bool {
        for glob in &self.globs {
            if Self::match_glob(filename, glob) {
                return true;
            }
        }
        false
    }

    /// Check if file content matches magic rules
    pub fn matches_content(&self, content: &[u8]) -> bool {
        for magic in &self.magic {
            if magic.matches(content) {
                return true;
            }
        }
        false
    }

    fn match_glob(filename: &str, pattern: &str) -> bool {
        // Simple glob matching
        if pattern == "*" {
            return true;
        }
        if pattern.starts_with("*.") {
            let ext = &pattern[2..];
            return filename.ends_with(ext);
        }
        if pattern.ends_with("*") {
            let prefix = &pattern[..pattern.len()-1];
            return filename.starts_with(prefix);
        }
        filename == pattern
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

    pub fn with_mask(mut self, mask: Vec<u8>) -> Self {
        self.mask = Some(mask);
        self
    }

    pub fn with_type(mut self, match_type: MagicMatchType) -> Self {
        self.match_type = match_type;
        self
    }

    pub fn with_priority(mut self, priority: u32) -> Self {
        self.priority = priority;
        self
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

    /// Check if content matches this magic rule
    pub fn matches(&self, content: &[u8]) -> bool {
        if content.len() < (self.offset + self.value.len()) as usize {
            return false;
        }

        let start = self.offset as usize;
        let end = start + self.value.len();
        let slice = &content[start..end];

        if let Some(mask) = &self.mask {
            if mask.len() != self.value.len() {
                return false;
            }
            for (i, (c, v)) in slice.iter().zip(self.value.iter()).enumerate() {
                if (c & mask[i]) != (v & mask[i]) {
                    return false;
                }
            }
            true
        } else {
            slice == self.value
        }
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

impl std::fmt::Display for MagicMatchType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MagicMatchType::String => write!(f, "string"),
            MagicMatchType::Byte => write!(f, "byte"),
            MagicMatchType::Short => write!(f, "short"),
            MagicMatchType::Long => write!(f, "long"),
            MagicMatchType::Quad => write!(f, "quad"),
            MagicMatchType::Date => write!(f, "date"),
            MagicMatchType::Qdate => write!(f, "qdate"),
            MagicMatchType::Ldate => write!(f, "ldate"),
            MagicMatchType::Qldate => write!(f, "qldate"),
            MagicMatchType::Host => write!(f, "host"),
            MagicMatchType::Net => write!(f, "net"),
            MagicMatchType::Indirect => write!(f, "indirect"),
        }
    }
}

/// MIME type registry
pub struct MimeRegistry {
    types: HashMap<String, MimeType>,
    glob_map: HashMap<String, Vec<String>>, // glob -> mime types
    magic_map: Vec<(MagicRule, String)>, // (rule, mime_type)
}

impl MimeRegistry {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
            glob_map: HashMap::new(),
            magic_map: Vec::new(),
        }
    }

    pub fn register(&mut self, mime: MimeType) {
        let mime_type = mime.mime_type.clone();
        
        // Register globs
        for glob in &mime.globs {
            self.glob_map.entry(glob.clone()).or_default().push(mime_type.clone());
        }

        // Register magic rules
        for magic in &mime.magic {
            self.magic_map.push((magic.clone(), mime_type.clone()));
        }

        self.types.insert(mime_type, mime);
    }

    pub fn get(&self, mime_type: &str) -> Option<&MimeType> {
        self.types.get(mime_type)
    }

    pub fn find_by_filename(&self, filename: &str) -> Vec<&MimeType> {
        let mut results = Vec::new();
        for (glob, mime_types) in &self.glob_map {
            if MimeType::match_glob(filename, glob) {
                for mt in mime_types {
                    if let Some(mime) = self.types.get(mt) {
                        results.push(mime);
                    }
                }
            }
        }
        results
    }

    pub fn find_by_content(&self, content: &[u8]) -> Vec<&MimeType> {
        let mut results = Vec::new();
        for (magic, mime_type) in &self.magic_map {
            if magic.matches(content) {
                if let Some(mime) = self.types.get(mime_type) {
                    results.push(mime);
                }
            }
        }
        // Sort by priority
        results.sort_by(|a, b| {
            let a_priority = a.magic.first().map(|m| m.priority).unwrap_or(0);
            let b_priority = b.magic.first().map(|m| m.priority).unwrap_or(0);
            b_priority.cmp(&a_priority)
        });
        results
    }

    pub fn list_all(&self) -> Vec<&MimeType> {
        self.types.values().collect()
    }
}

impl Default for MimeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// MIME database for system integration
pub struct MimeDatabase {
    system_path: PathBuf,
    user_path: PathBuf,
}

impl MimeDatabase {
    pub fn new() -> Result<Self> {
        let system_path = dirs::data_dir()
            .ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
            .join("mime");
        let user_path = dirs::home_dir()
            .ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?
            .join(".local/share/mime");

        Ok(Self { system_path, user_path })
    }

    /// Install MIME type
    pub fn install(&self, mime: &MimeType, system: bool) -> Result<()> {
        let base = if system { &self.system_path } else { &self.user_path };
        let mime_dir = base.join("packages");
        std::fs::create_dir_all(&mime_dir)?;

        let filename = format!("{}.xml", mime.mime_type.replace('/', "-"));
        let path = mime_dir.join(filename);

        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n{}</mime-info>\n",
            mime.to_xml()
        );

        std::fs::write(&path, xml)?;

        // Update database
        self.update(system)?;

        Ok(())
    }

    /// Uninstall MIME type
    pub fn uninstall(&self, mime_type: &str, system: bool) -> Result<()> {
        let base = if system { &self.system_path } else { &self.user_path };
        let mime_dir = base.join("packages");
        
        let filename = format!("{}.xml", mime_type.replace('/', "-"));
        let path = mime_dir.join(filename);

        if path.exists() {
            std::fs::remove_file(path)?;
            self.update(system)?;
        }

        Ok(())
    }

    /// Update MIME database
    pub fn update(&self, system: bool) -> Result<()> {
        let cmd = "update-mime-database";
        let dir = if system { &self.system_path } else { &self.user_path };
        
        std::process::Command::new(cmd).arg(dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update MIME database: {}", e)))?;

        Ok(())
    }
}

impl Default for MimeDatabase {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

use std::path::PathBuf;