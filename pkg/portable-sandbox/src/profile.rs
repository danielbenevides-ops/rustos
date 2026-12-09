//! Sandbox profile definitions.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{SandboxProfile as CoreSandboxProfile, SandboxRule, SandboxAction, NetworkAccess, FilesystemAccess, IpcAccess, SeccompProfile, SeccompRule, SeccompAction, LandlockProfile, LandlockRule, LandlockAccess, LandlockRuleType, LandlockAction, ResourceLimits, FileMode};
use serde::{Deserialize, Serialize};

/// Extended sandbox profile with additional metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxProfile {
    /// Profile name
    pub name: String,
    /// Profile version
    pub version: u32,
    /// Description
    pub description: String,
    /// Profile tags/categories
    #[serde(default)]
    pub tags: Vec<String>,
    /// Base profile to inherit from
    #[serde(default)]
    pub extends: Option<String>,
    /// Network access rules
    pub network: NetworkAccess,
    /// Filesystem access rules
    pub filesystem: FilesystemAccess,
    /// IPC access rules
    pub ipc: IpcAccess,
    /// Seccomp filter rules
    pub seccomp: SeccompProfile,
    /// Landlock rules
    pub landlock: LandlockProfile,
    /// Environment variable rules
    #[serde(default)]
    pub environment: HashMap<String, EnvRule>,
    /// Resource limits
    pub resources: ResourceLimits,
    /// Custom rules
    #[serde(default)]
    pub custom: HashMap<String, serde_json::Value>,
    /// Capabilities to drop
    #[serde(default)]
    pub drop_capabilities: Vec<String>,
    /// Capabilities to keep
    #[serde(default)]
    pub keep_capabilities: Vec<String>,
    /// Mount namespace options
    #[serde(default)]
    pub mount_namespace: MountNamespaceConfig,
    /// User namespace options
    #[serde(default)]
    pub user_namespace: UserNamespaceConfig,
}

impl SandboxProfile {
    /// Create a new profile
    pub fn new(name: String) -> Self {
        Self {
            name,
            version: 1,
            description: String::new(),
            tags: Vec::new(),
            extends: None,
            network: NetworkAccess::restricted(),
            filesystem: FilesystemAccess::standard(),
            ipc: IpcAccess::standard(),
            seccomp: SeccompProfile::standard(),
            landlock: LandlockProfile::standard(),
            environment: HashMap::new(),
            resources: ResourceLimits::default(),
            custom: HashMap::new(),
            drop_capabilities: Vec::new(),
            keep_capabilities: Vec::new(),
            mount_namespace: MountNamespaceConfig::default(),
            user_namespace: UserNamespaceConfig::default(),
        }
    }

    /// Create minimal profile (deny all)
    pub fn minimal(name: String) -> Self {
        let mut profile = Self::new(name);
        profile.network = NetworkAccess::none();
        profile.filesystem = FilesystemAccess::read_only(vec!["/usr".into(), "/lib".into(), "/lib64".into(), "/etc".into()]);
        profile.ipc = IpcAccess::none();
        profile.seccomp = SeccompProfile::strict();
        profile.landlock = LandlockProfile::strict();
        profile
    }

    /// Create standard desktop profile
    pub fn standard(name: String) -> Self {
        let mut profile = Self::new(name);
        profile.network = NetworkAccess::restricted();
        profile.filesystem = FilesystemAccess::standard();
        profile.ipc = IpcAccess::standard();
        profile.seccomp = SeccompProfile::standard();
        profile.landlock = LandlockProfile::standard();
        profile
    }

    /// Create permissive profile (allow most)
    pub fn permissive(name: String) -> Self {
        let mut profile = Self::new(name);
        profile.network = NetworkAccess::unrestricted();
        profile.filesystem = FilesystemAccess::unrestricted();
        profile.ipc = IpcAccess::unrestricted();
        profile.seccomp = SeccompProfile::permissive();
        profile.landlock = LandlockProfile::permissive();
        profile
    }

    /// Set profile description
    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    /// Add tag
    pub fn with_tag(mut self, tag: String) -> Self {
        self.tags.push(tag);
        self
    }

    /// Extend another profile
    pub fn extends(mut self, base: String) -> Self {
        self.extends = Some(base);
        self
    }

    /// Set network access
    pub fn with_network(mut self, network: NetworkAccess) -> Self {
        self.network = network;
        self
    }

    /// Set filesystem access
    pub fn with_filesystem(mut self, filesystem: FilesystemAccess) -> Self {
        self.filesystem = filesystem;
        self
    }

    /// Set IPC access
    pub fn with_ipc(mut self, ipc: IpcAccess) -> Self {
        self.ipc = ipc;
        self
    }

    /// Set seccomp profile
    pub fn with_seccomp(mut self, seccomp: SeccompProfile) -> Self {
        self.seccomp = seccomp;
        self
    }

    /// Set landlock profile
    pub fn with_landlock(mut self, landlock: LandlockProfile) -> Self {
        self.landlock = landlock;
        self
    }

    /// Add environment rule
    pub fn add_env_rule(mut self, key: String, rule: EnvRule) -> Self {
        self.environment.insert(key, rule);
        self
    }

    /// Set resource limits
    pub fn with_resources(mut self, resources: ResourceLimits) -> Self {
        self.resources = resources;
        self
    }

    /// Drop capability
    pub fn drop_capability(mut self, cap: String) -> Self {
        self.drop_capabilities.push(cap);
        self
    }

    /// Keep capability
    pub fn keep_capability(mut self, cap: String) -> Self {
        self.keep_capabilities.push(cap);
        self
    }

    /// Set mount namespace config
    pub fn with_mount_namespace(mut self, config: MountNamespaceConfig) -> Self {
        self.mount_namespace = config;
        self
    }

    /// Set user namespace config
    pub fn with_user_namespace(mut self, config: UserNamespaceConfig) -> Self {
        self.user_namespace = config;
        self
    }

    /// Merge with another profile (restrictive merge)
    pub fn merge(&self, other: &SandboxProfile) -> SandboxProfile {
        let mut merged = self.clone();
        merged.network = self.network.merge(&other.network);
        merged.filesystem = self.filesystem.merge(&other.filesystem);
        merged.ipc = self.ipc.merge(&other.ipc);
        merged.seccomp = self.seccomp.merge(&other.seccomp);
        merged.landlock = self.landlock.merge(&other.landlock);
        merged.resources = self.resources.merge(&other.resources);
        
        // Merge capabilities
        for cap in &other.drop_capabilities {
            if !merged.drop_capabilities.contains(cap) {
                merged.drop_capabilities.push(cap.clone());
            }
        }
        for cap in &other.keep_capabilities {
            if !merged.keep_capabilities.contains(cap) {
                merged.keep_capabilities.push(cap.clone());
            }
        }
        
        merged
    }

    /// Convert to core sandbox profile
    pub fn to_core(&self) -> CoreSandboxProfile {
        let mut core = CoreSandboxProfile::new(self.name.clone());
        core.version = self.version;
        core.description = self.description.clone();
        core.network = self.network.clone();
        core.filesystem = self.filesystem.clone();
        core.ipc = self.ipc.clone();
        core.seccomp = self.seccomp.clone();
        core.landlock = self.landlock.clone();
        core.environment = self.environment.clone();
        core.resources = self.resources.clone();
        core.custom = self.custom.clone();
        core
    }

    /// Load from TOML file
    pub fn from_file(path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        toml::from_str(&content)
            .map_err(|e| Error::Serialization(e.into()))
    }

    /// Save to TOML file
    pub fn to_file(&self, path: &PathBuf) -> Result<()> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| Error::Serialization(e.into()))?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

/// Environment variable rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvRule {
    pub action: SandboxAction,
    pub value: Option<String>,
    pub pattern: Option<String>,
}

impl EnvRule {
    pub fn allow(value: String) -> Self {
        Self { action: SandboxAction::Allow, value: Some(value), pattern: None }
    }

    pub fn deny() -> Self {
        Self { action: SandboxAction::Deny, value: None, pattern: None }
    }

    pub fn allow_pattern(pattern: String) -> Self {
        Self { action: SandboxAction::Allow, value: None, pattern: Some(pattern) }
    }
}

/// Mount namespace configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountNamespaceConfig {
    pub enabled: bool,
    pub readonly_paths: Vec<PathBuf>,
    pub tmpfs_paths: Vec<PathBuf>,
    pub bind_mounts: Vec<BindMount>,
    pub propagation: MountPropagation,
}

impl Default for MountNamespaceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            readonly_paths: vec!["/usr".into(), "/lib".into(), "/lib64".into(), "/etc".into()],
            tmpfs_paths: vec!["/tmp".into(), "/var/tmp".into()],
            bind_mounts: Vec::new(),
            propagation: MountPropagation::Private,
        }
    }
}

/// Bind mount configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindMount {
    pub source: PathBuf,
    pub target: PathBuf,
    pub readonly: bool,
    pub recursive: bool,
}

/// Mount propagation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MountPropagation {
    Private,
    Shared,
    Slave,
    Unbindable,
}

/// User namespace configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserNamespaceConfig {
    pub enabled: bool,
    pub map_root: bool,
    pub uid_map: Vec<UidMap>,
    pub gid_map: Vec<GidMap>,
}

impl Default for UserNamespaceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            map_root: true,
            uid_map: Vec::new(),
            gid_map: Vec::new(),
        }
    }
}

/// UID mapping
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UidMap {
    pub container_id: u32,
    pub host_id: u32,
    pub length: u32,
}

/// GID mapping
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GidMap {
    pub container_id: u32,
    pub host_id: u32,
    pub length: u32,
}

/// Profile template for generating profiles
pub struct ProfileTemplate {
    name: String,
    template: String,
    variables: HashMap<String, String>,
}

impl ProfileTemplate {
    pub fn new(name: String, template: String) -> Self {
        Self {
            name,
            template,
            variables: HashMap::new(),
        }
    }

    pub fn set_variable(&mut self, key: String, value: String) {
        self.variables.insert(key, value);
    }

    pub fn render(&self) -> Result<SandboxProfile> {
        let mut content = self.template.clone();
        
        for (key, value) in &self.variables {
            content = content.replace(&format!("{{{{{}}}}}", key), value);
        }
        
        toml::from_str(&content)
            .map_err(|e| Error::Serialization(e.into()))
    }
}

/// Profile registry for managing profiles
pub struct ProfileRegistry {
    profiles: HashMap<String, SandboxProfile>,
    templates: HashMap<String, ProfileTemplate>,
}

impl ProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: HashMap::new(),
            templates: HashMap::new(),
        }
    }

    pub fn register(&mut self, profile: SandboxProfile) {
        self.profiles.insert(profile.name.clone(), profile);
    }

    pub fn get(&self, name: &str) -> Option<&SandboxProfile> {
        self.profiles.get(name)
    }

    pub fn remove(&mut self, name: &str) -> bool {
        self.profiles.remove(name).is_some()
    }

    pub fn list(&self) -> Vec<&str> {
        self.profiles.keys().map(|s| s.as_str()).collect()
    }

    pub fn register_template(&mut self, template: ProfileTemplate) {
        self.templates.insert(template.name.clone(), template);
    }

    pub fn get_template(&self, name: &str) -> Option<&ProfileTemplate> {
        self.templates.get(name)
    }

    pub fn create_from_template(&self, template_name: &str, profile_name: String) -> Result<SandboxProfile> {
        let template = self.templates.get(template_name)
            .ok_or_else(|| Error::NotFound(format!("Template not found: {}", template_name)))?;
        
        let mut rendered = template.render()?;
        rendered.name = profile_name;
        Ok(rendered)
    }
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

use crate::Error;