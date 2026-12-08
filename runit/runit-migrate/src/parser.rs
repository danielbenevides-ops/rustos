//! Systemd unit parser

use crate::{SystemdUnit, UnitType, UnitSection};
use runit_core::{Error, Result};
use std::path::Path;
use std::collections::HashMap;
use std::fs;
use tracing::{debug, warn};

/// Systemd unit parser
pub struct UnitParser;

impl UnitParser {
    pub fn new() -> Self {
        Self
    }

    /// Parse unit file
    pub fn parse_file(&self, path: &Path) -> Result<SystemdUnit> {
        let content = fs::read_to_string(path)?;
        let name = path.file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::InvalidServiceName("Invalid unit file".to_string()))?
            .to_string();

        let unit_type = Self::detect_type(&name);
        let sections = Self::parse_content(&content)?;

        Ok(SystemdUnit {
            name,
            unit_type,
            sections,
            path: path.to_path_buf(),
        })
    }

    fn detect_type(name: &str) -> UnitType {
        if name.ends_with(".service") {
            UnitType::Service
        } else if name.ends_with(".socket") {
            UnitType::Socket
        } else if name.ends_with(".timer") {
            UnitType::Timer
        } else if name.ends_with(".target") {
            UnitType::Target
        } else if name.ends_with(".mount") {
            UnitType::Mount
        } else if name.ends_with(".automount") {
            UnitType::Automount
        } else if name.ends_with(".swap") {
            UnitType::Swap
        } else if name.ends_with(".path") {
            UnitType::Path
        } else if name.ends_with(".slice") {
            UnitType::Slice
        } else if name.ends_with(".scope") {
            UnitType::Scope
        } else {
            UnitType::Unknown
        }
    }

    fn parse_content(content: &str) -> Result<HashMap<String, UnitSection>> {
        let mut sections = HashMap::new();
        let mut current_section: Option<String> = None;
        mut current_content: HashMap<String, String> = HashMap::new();

        for line in content.lines() {
            let line = line.trim();
            
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                // Save previous section
                if let Some(section) = current_section.take() {
                    sections.insert(section, UnitSection { entries: std::mem::take(&mut current_content) });
                }
                
                current_section = Some(line[1..line.len()-1].to_string());
            } else if let Some(section) = &current_section {
                if let Some((key, value)) = line.split_once('=') {
                    current_content.insert(key.trim().to_string(), value.trim().to_string());
                }
            }
        }

        // Save last section
        if let Some(section) = current_section {
            sections.insert(section, UnitSection { entries: current_content });
        }

        Ok(sections)
    }
}

/// Systemd unit
#[derive(Debug, Clone)]
pub struct SystemdUnit {
    pub name: String,
    pub unit_type: UnitType,
    pub sections: HashMap<String, UnitSection>,
    pub path: std::path::PathBuf,
}

/// Unit type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnitType {
    Service,
    Socket,
    Timer,
    Target,
    Mount,
    Automount,
    Swap,
    Path,
    Slice,
    Scope,
    Unknown,
}

/// Unit section
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnitSection {
    pub entries: HashMap<String, String>,
}

impl UnitSection {
    pub fn get(&self, key: &str) -> Option<&String> {
        self.entries.get(key)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }
}