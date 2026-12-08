//! Snapcraft.yaml parsing and generation.

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use portable_core::{Error, Result};

/// Snapcraft.yaml representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapcraftYaml {
    pub name: String,
    pub version: String,
    pub summary: String,
    pub description: String,
    pub base: String,
    pub grade: Grade,
    pub confinement: Confinement,
    pub adopt_info: Option<String>,
    pub apps: HashMap<String, App>,
    pub parts: HashMap<String, Part>,
    pub plugs: HashMap<String, Plug>,
    pub slots: HashMap<String, Slot>,
    pub hooks: HashMap<String, Hook>,
    pub layout: Vec<LayoutEntry>,
    pub environment: HashMap<String, String>,
}

impl SnapcraftYaml {
    pub fn new(name: String, version: String, summary: String, description: String) -> Self {
        Self {
            name,
            version,
            summary,
            description,
            base: "core22".to_string(),
            grade: Grade::Stable,
            confinement: Confinement::Strict,
            adopt_info: None,
            apps: HashMap::new(),
            parts: HashMap::new(),
            plugs: HashMap::new(),
            slots: HashMap::new(),
            hooks: HashMap::new(),
            layout: Vec::new(),
            environment: HashMap::new(),
        }
    }

    pub fn add_app(&mut self, app: App) {
        self.apps.insert(app.name.clone(), app);
    }

    pub fn add_part(&mut self, part: Part) {
        self.parts.insert(part.name.clone(), part);
    }

    pub fn add_plug(&mut self, plug: Plug) {
        self.plugs.insert(plug.name.clone(), plug);
    }

    pub fn add_slot(&mut self, slot: Slot) {
        self.slots.insert(slot.name.clone(), slot);
    }

    pub fn to_yaml(&self) -> Result<String> {
        serde_yaml::to_string(self)
            .map_err(|e| Error::Serialization(e.into()))
    }

    pub fn from_yaml(content: &str) -> Result<Self> {
        serde_yaml::from_str(content)
            .map_err(|e| Error::Serialization(e.into()))
    }

    pub fn from_file(path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        Self::from_yaml(&content)
    }

    pub fn write_to_file(&self, path: &PathBuf) -> Result<()> {
        let yaml = self.to_yaml()?;
        std::fs::write(path, yaml)?;
        Ok(())
    }
}

/// Grade
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Devel,
    Stable,
}

/// Confinement level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confinement {
    Strict,
    Classic,
    Devmode,
}

/// Application definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub command: String,
    pub daemon: Option<DaemonType>,
    pub plugs: Vec<String>,
    pub slots: Vec<String>,
    pub environment: HashMap<String, String>,
    pub command_chain: Vec<String>,
    pub desktop: Option<String>,
    pub common_id: Option<String>,
    pub icons: HashMap<String, String>,
}

impl App {
    pub fn new(name: String, command: String) -> Self {
        Self {
            name,
            command,
            daemon: None,
            plugs: Vec::new(),
            slots: Vec::new(),
            environment: HashMap::new(),
            command_chain: Vec::new(),
            desktop: None,
            common_id: None,
            icons: HashMap::new(),
        }
    }
}

/// Daemon type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DaemonType {
    Simple,
    Oneshot,
    Forking,
    Notify,
    Dbus,
}

/// Part definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub plugin: Plugin,
    pub source: Option<String>,
    pub source_type: Option<SourceType>,
    pub source_tag: Option<String>,
    pub source_commit: Option<String>,
    pub source_branch: Option<String>,
    pub source_depth: Option<u32>,
    pub source_subdir: Option<String>,
    pub source_checksum: Option<String>,
    pub build_packages: Vec<String>,
    pub build_snaps: Vec<String>,
    pub stage_packages: Vec<String>,
    pub stage_snaps: Vec<String>,
    pub prime: Vec<String>,
    pub organize: HashMap<String, String>,
    pub filesets: HashMap<String, Vec<String>>,
    pub build_environment: HashMap<String, String>,
    pub build_attributes: Vec<String>,
    pub parse_info: Vec<String>,
    pub after: Vec<String>,
    pub before: Vec<String>,
}

impl Part {
    pub fn new(name: String, plugin: Plugin) -> Self {
        Self {
            name,
            plugin,
            source: None,
            source_type: None,
            source_tag: None,
            source_commit: None,
            source_branch: None,
            source_depth: None,
            source_subdir: None,
            source_checksum: None,
            build_packages: Vec::new(),
            build_snaps: Vec::new(),
            stage_packages: Vec::new(),
            stage_snaps: Vec::new(),
            prime: Vec::new(),
            organize: HashMap::new(),
            filesets: HashMap::new(),
            build_environment: HashMap::new(),
            build_attributes: Vec::new(),
            parse_info: Vec::new(),
            after: Vec::new(),
            before: Vec::new(),
        }
    }
}

/// Plugin type
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "plugin")]
pub enum Plugin {
    Nil,
    Dump { source: String },
    Make { make_parameters: Vec<String>, makefile: Option<String> },
    Makefile { makefile: String },
    Cmake { cmake_parameters: Vec<String> },
    Meson { meson_parameters: Vec<String> },
    Autotools { configure_parameters: Vec<String> },
    Qmake { qmake_parameters: Vec<String> },
    Cargo { cargo_parameters: Vec<String> },
    Go { go_parameters: Vec<String> },
    Python { python_version: String, requirements: Vec<String> },
    Nodejs { node_version: String, package_manager: String },
    Ruby { ruby_version: String, bundler: bool },
    Rust { rust_version: String },
    Kernel { kernel_source: String },
    Custom { build_commands: Vec<String> },
}

/// Source type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceType {
    Git,
    Hg,
    Svn,
    Bzr,
    Tar,
    Zip,
    Deb,
    Rpm,
    Snap,
    Dir,
    File,
}

/// Plug definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plug {
    pub name: String,
    pub interface: String,
    pub target: Option<String>,
    pub attributes: HashMap<String, serde_json::Value>,
}

impl Plug {
    pub fn new(name: String, interface: String) -> Self {
        Self {
            name,
            interface,
            target: None,
            attributes: HashMap::new(),
        }
    }
}

/// Slot definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    pub name: String,
    pub interface: String,
    pub target: Option<String>,
    pub attributes: HashMap<String, serde_json::Value>,
}

impl Slot {
    pub fn new(name: String, interface: String) -> Self {
        Self {
            name,
            interface,
            target: None,
            attributes: HashMap::new(),
        }
    }
}

/// Hook definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hook {
    pub name: String,
    pub command: String,
    pub plugs: Vec<String>,
}

impl Hook {
    pub fn new(name: String, command: String) -> Self {
        Self {
            name,
            command,
            plugs: Vec::new(),
        }
    }
}

/// Layout entry
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum LayoutEntry {
    Bind { source: String, target: String },
    Symlink { source: String, target: String },
    Directory { path: String, mode: Option<String> },
    File { path: String, content: String },
}