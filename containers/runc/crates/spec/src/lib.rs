//! OCI Runtime Spec types and validation for rustos-runc

pub mod config;
pub mod validation;
pub mod hooks;
pub mod annotations;

use oci_spec::runtime::{Spec, LinuxResources, LinuxNamespaceType, LinuxCapability};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Extended OCI spec with rustos-specific fields
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustOSContainerSpec {
    #[serde(flatten)]
    pub oci: Spec,
    
    /// Rustos-specific extensions
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rustos: Option<RustOSExtensions>,
}

/// RustOS-specific extensions to OCI spec
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RustOSExtensions {
    /// Enable landlock LSM for additional sandboxing
    pub landlock: Option<LandlockConfig>,
    
    /// Custom seccomp profile name
    pub seccomp_profile: Option<String>,
    
    /// Enable checkpoint/restore with CRIU
    pub checkpoint_restore: Option<CheckpointRestoreConfig>,
    
    /// Resource limits beyond OCI standard
    pub resources: Option<ExtendedResources>,
    
    /// Network configuration extensions
    pub network: Option<NetworkExtensions>,
}

/// Landlock LSM configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandlockConfig {
    /// Enable landlock (requires kernel 5.13+)
    pub enabled: bool,
    /// Ruleset version
    pub version: u32,
    /// Filesystem access rules
    pub fs_rules: Vec<LandlockFsRule>,
    /// Network access rules
    pub net_rules: Vec<LandlockNetRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandlockFsRule {
    pub path: String,
    pub access: LandlockFsAccess,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LandlockFsAccess {
    Read,
    Write,
    Execute,
    ReadWrite,
    ReadExecute,
    WriteExecute,
    All,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandlockNetRule {
    pub port: u16,
    pub protocol: LandlockProtocol,
    pub action: LandlockAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LandlockProtocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LandlockAction {
    Allow,
    Deny,
}

/// Checkpoint/restore configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointRestoreConfig {
    pub enabled: bool,
    pub image_dir: String,
    pub work_dir: String,
    pub tcp_established: bool,
    pub shell_job: bool,
    pub file_locks: bool,
}

/// Extended resource limits
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendedResources {
    /// CPU bandwidth control (cgroups v2 cpu.max)
    pub cpu_max: Option<CpuMax>,
    /// IO limits (cgroups v2 io.max)
    pub io_max: Option<IoMax>,
    /// Memory swap limit
    pub memory_swap_limit: Option<i64>,
    /// PIDs limit (cgroups v2 pids.max)
    pub pids_max: Option<u64>,
    /// RDMA limits
    pub rdma: Option<RdmaLimits>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuMax {
    pub quota: u64,
    pub period: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoMax {
    pub device: String,
    pub rbps: Option<u64>,
    pub wbps: Option<u64>,
    pub riops: Option<u64>,
    pub wiops: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RdmaLimits {
    pub hca_handles: Option<u64>,
    pub hca_objects: Option<u64>,
}

/// Network extensions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkExtensions {
    /// Custom CNI network name
    pub cni_network: Option<String>,
    /// Additional CNI args
    pub cni_args: Vec<String>,
    /// DNS configuration
    pub dns: Option<DnsConfig>,
    /// Port mappings
    pub port_mappings: Vec<PortMapping>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    pub nameservers: Vec<String>,
    pub search: Vec<String>,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortMapping {
    pub container_port: u16,
    pub host_port: Option<u16>,
    pub protocol: PortProtocol,
    pub host_ip: Option<String>,
    pub range: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PortProtocol {
    Tcp,
    Udp,
    Sctp,
}

/// Error types for spec handling
#[derive(Debug, Error)]
pub enum SpecError {
    #[error("Invalid OCI spec: {0}")]
    InvalidSpec(String),
    
    #[error("Validation failed: {0}")]
    ValidationFailed(String),
    
    #[error("Missing required field: {0}")]
    MissingField(String),
    
    #[error("Incompatible configuration: {0}")]
    IncompatibleConfig(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, SpecError>;

/// Validate an OCI spec for compatibility with rustos-runc
pub fn validate_spec(spec: &Spec) -> Result<()> {
    // Check required fields
    if spec.root().is_none() {
        return Err(SpecError::MissingField("root".to_string()));
    }
    
    if spec.process().is_none() {
        return Err(SpecError::MissingField("process".to_string()));
    }
    
    // Validate Linux-specific config
    if let Some(linux) = spec.linux() {
        validate_linux_config(linux)?;
    }
    
    // Validate mounts
    if let Some(mounts) = spec.mounts() {
        validate_mounts(mounts)?;
    }
    
    // Validate namespaces
    if let Some(namespaces) = spec.linux().and_then(|l| l.namespaces()) {
        validate_namespaces(namespaces)?;
    }
    
    Ok(())
}

fn validate_linux_config(linux: &oci_spec::runtime::Linux) -> Result<()> {
    // Check resources
    if let Some(resources) = linux.resources() {
        validate_resources(resources)?;
    }
    
    // Check capabilities
    if let Some(caps) = linux.capabilities() {
        validate_capabilities(caps)?;
    }
    
    // Check seccomp
    if let Some(seccomp) = linux.seccomp() {
        validate_seccomp(seccomp)?;
    }
    
    Ok(())
}

fn validate_resources(resources: &LinuxResources) -> Result<()> {
    // Validate memory limits
    if let Some(memory) = resources.memory() {
        if let Some(limit) = memory.limit() {
            if limit < 4 * 1024 * 1024 { // Minimum 4MB
                return Err(SpecError::ValidationFailed(
                    "Memory limit too small (minimum 4MB)".to_string()
                ));
            }
        }
    }
    
    // Validate CPU limits
    if let Some(cpu) = resources.cpu() {
        if let Some(quota) = cpu.quota() {
            if quota < 1000 {
                return Err(SpecError::ValidationFailed(
                    "CPU quota too small (minimum 1000)".to_string()
                ));
            }
        }
    }
    
    // Validate pids limit
    if let Some(pids) = resources.pids() {
        if let Some(limit) = pids.limit() {
            if limit == 0 {
                return Err(SpecError::ValidationFailed(
                    "PIDs limit cannot be zero".to_string()
                ));
            }
        }
    }
    
    Ok(())
}

fn validate_capabilities(caps: &oci_spec::runtime::LinuxCapabilities) -> Result<()> {
    // Check for dangerous capability combinations
    let effective: Vec<LinuxCapability> = caps.effective().cloned().collect();
    let permitted: Vec<LinuxCapability> = caps.permitted().cloned().collect();
    let inheritable: Vec<LinuxCapability> = caps.inheritable().cloned().collect();
    
    // Warn about CAP_SYS_ADMIN without user namespace
    if effective.contains(&LinuxCapability::CAP_SYS_ADMIN) {
        tracing::warn!("CAP_SYS_ADMIN granted - ensure user namespace is enabled for rootless");
    }
    
    Ok(())
}

fn validate_seccomp(seccomp: &oci_spec::runtime::LinuxSeccomp) -> Result<()> {
    if seccomp.default_action() == oci_spec::runtime::LinuxSeccompAction::SCMP_ACT_ALLOW {
        tracing::warn!("Seccomp default action is ALLOW - consider using ERRNO or KILL");
    }
    Ok(())
}

fn validate_mounts(mounts: &[oci_spec::runtime::Mount]) -> Result<()> {
    for mount in mounts {
        if mount.destination().is_empty() {
            return Err(SpecError::ValidationFailed("Mount destination cannot be empty".to_string()));
        }
        if mount.typ().is_empty() {
            return Err(SpecError::ValidationFailed("Mount type cannot be empty".to_string()));
        }
    }
    Ok(())
}

fn validate_namespaces(namespaces: &[oci_spec::runtime::LinuxNamespace]) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for ns in namespaces {
        let ns_type = ns.typ();
        if !seen.insert(ns_type) {
            return Err(SpecError::ValidationFailed(
                format!("Duplicate namespace type: {:?}", ns_type)
            ));
        }
    }
    Ok(())
}

/// Load spec from config.json
pub fn load_spec(path: &std::path::Path) -> Result<Spec> {
    let content = std::fs::read_to_string(path)?;
    let spec: Spec = serde_json::from_str(&content)?;
    validate_spec(&spec)?;
    Ok(spec)
}

/// Load extended spec with rustos extensions
pub fn load_extended_spec(path: &std::path::Path) -> Result<RustOSContainerSpec> {
    let content = std::fs::read_to_string(path)?;
    let spec: RustOSContainerSpec = serde_json::from_str(&content)?;
    validate_spec(&spec.oci)?;
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::{Spec, LinuxBuilder, ProcessBuilder, RootBuilder};
    
    #[test]
    fn test_validate_valid_spec() {
        let spec = Spec::default()
            .with_root(RootBuilder::default().path("rootfs").build().unwrap())
            .with_process(ProcessBuilder::default()
                .args(vec!["/bin/sh"])
                .build()
                .unwrap())
            .with_linux(LinuxBuilder::default().build().unwrap());
        
        assert!(validate_spec(&spec).is_ok());
    }
    
    #[test]
    fn test_validate_missing_root() {
        let spec = Spec::default()
            .with_process(ProcessBuilder::default()
                .args(vec!["/bin/sh"])
                .build()
                .unwrap());
        
        assert!(validate_spec(&spec).is_err());
    }
}