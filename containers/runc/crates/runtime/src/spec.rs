//! Spec handling for runtime

use oci_spec::runtime::{Spec, SpecBuilder, RootBuilder, ProcessBuilder, LinuxBuilder, MountBuilder, LinuxNamespaceBuilder, LinuxNamespaceType, LinuxResourcesBuilder, LinuxMemoryBuilder, LinuxCpuBuilder, LinuxPidsBuilder};
use std::path::Path;
use crate::RuntimeError;

/// Create a default spec for a container
pub fn default_spec(rootfs: &Path, command: &[String]) -> Result<Spec, RuntimeError> {
    let spec = SpecBuilder::default()
        .version("1.0.2")
        .root(RootBuilder::default()
            .path(rootfs)
            .readonly(false)
            .build()?)
        .process(ProcessBuilder::default()
            .args(command)
            .env(vec![
                "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                "TERM=xterm".to_string(),
            ])
            .cwd("/")
            .build()?)
        .hostname("rustos-container")
        .mounts(vec![
            MountBuilder::default()
                .destination("/proc")
                .typ("proc")
                .source("proc")
                .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string()])
                .build()?,
            MountBuilder::default()
                .destination("/sys")
                .typ("sysfs")
                .source("sysfs")
                .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string(), "ro".to_string()])
                .build()?,
            MountBuilder::default()
                .destination("/dev")
                .typ("tmpfs")
                .source("tmpfs")
                .options(vec!["nosuid".to_string(), "strictatime".to_string(), "mode=755".to_string(), "size=65536k".to_string()])
                .build()?,
            MountBuilder::default()
                .destination("/dev/pts")
                .typ("devpts")
                .source("devpts")
                .options(vec!["nosuid".to_string(), "noexec".to_string(), "newinstance".to_string(), "ptmxmode=0666".to_string(), "mode=0620".to_string(), "gid=5".to_string()])
                .build()?,
            MountBuilder::default()
                .destination("/dev/shm")
                .typ("tmpfs")
                .source("shm")
                .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string(), "size=65536k".to_string()])
                .build()?,
            MountBuilder::default()
                .destination("/dev/mqueue")
                .typ("mqueue")
                .source("mqueue")
                .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string()])
                .build()?,
            MountBuilder::default()
                .destination("/sys/fs/cgroup")
                .typ("cgroup2")
                .source("cgroup2")
                .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string(), "ro".to_string()])
                .build()?,
        ])
        .linux(LinuxBuilder::default()
            .namespaces(vec![
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Pid)
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Network)
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Mount)
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Uts)
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Ipc)
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Cgroup)
                    .build()?,
            ])
            .resources(LinuxResourcesBuilder::default()
                .memory(LinuxMemoryBuilder::default()
                    .limit(512 * 1024 * 1024) // 512MB
                    .build()?)
                .cpu(LinuxCpuBuilder::default()
                    .shares(1024)
                    .build()?)
                .pids(LinuxPidsBuilder::default()
                    .limit(1024)
                    .build()?)
                .build()?)
            .build()?)
        .build()?;
    
    Ok(spec)
}

/// Create a rootless spec
pub fn rootless_spec(rootfs: &Path, command: &[String], uid_map: &[(u32, u32, u32)], gid_map: &[(u32, u32, u32)]) -> Result<Spec, RuntimeError> {
    let mut spec = default_spec(rootfs, command)?;
    
    // Add user namespace
    if let Some(linux) = spec.linux_mut() {
        let mut namespaces = linux.namespaces().cloned().unwrap_or_default();
        namespaces.push(LinuxNamespaceBuilder::default()
            .typ(LinuxNamespaceType::User)
            .build()?);
        linux.namespaces = Some(namespaces);
        
        // Set up uid/gid mappings in process
        if let Some(process) = spec.process_mut() {
            let mut user = process.user().cloned().unwrap_or_default();
            // User namespace mappings would be set here
            process.user = Some(user);
        }
    }
    
    Ok(spec)
}

/// Load spec from bundle directory
pub fn load_spec(bundle: &Path) -> Result<Spec, RuntimeError> {
    let config_path = bundle.join("config.json");
    let content = std::fs::read_to_string(config_path)
        .map_err(|e| RuntimeError::Io(e))?;
    
    let spec: Spec = serde_json::from_str(&content)
        .map_err(|e| RuntimeError::Process(format!("Invalid spec JSON: {}", e)))?;
    
    Ok(spec)
}

/// Save spec to bundle directory
pub fn save_spec(bundle: &Path, spec: &Spec) -> Result<(), RuntimeError> {
    let config_path = bundle.join("config.json");
    let content = serde_json::to_string_pretty(spec)
        .map_err(|e| RuntimeError::Process(format!("Failed to serialize spec: {}", e)))?;
    
    std::fs::write(config_path, content)
        .map_err(|e| RuntimeError::Io(e))?;
    
    Ok(())
}

/// Validate spec for runtime compatibility
pub fn validate_spec(spec: &Spec) -> Result<(), RuntimeError> {
    // Check required fields
    if spec.root().is_none() {
        return Err(RuntimeError::Process("Missing root in spec".to_string()));
    }
    
    if spec.process().is_none() {
        return Err(RuntimeError::Process("Missing process in spec".to_string()));
    }
    
    // Validate rootfs exists
    if let Some(root) = spec.root() {
        let rootfs = Path::new(root.path());
        if !rootfs.exists() {
            return Err(RuntimeError::Process(format!("Rootfs does not exist: {}", rootfs.display())));
        }
    }
    
    // Validate process args
    if let Some(process) = spec.process() {
        if process.args().is_none() || process.args().unwrap().is_empty() {
            return Err(RuntimeError::Process("No command specified in process.args".to_string()));
        }
    }
    
    // Validate mounts
    if let Some(mounts) = spec.mounts() {
        for mount in mounts {
            if mount.destination().is_empty() {
                return Err(RuntimeError::Process("Mount destination cannot be empty".to_string()));
            }
            if mount.typ().is_empty() {
                return Err(RuntimeError::Process("Mount type cannot be empty".to_string()));
            }
        }
    }
    
    // Validate Linux config
    if let Some(linux) = spec.linux() {
        if let Some(resources) = linux.resources() {
            validate_resources(resources)?;
        }
    }
    
    Ok(())
}

fn validate_resources(resources: &oci_spec::runtime::LinuxResources) -> Result<(), RuntimeError> {
    if let Some(memory) = resources.memory() {
        if let Some(limit) = memory.limit() {
            if limit < 4 * 1024 * 1024 {
                return Err(RuntimeError::Process("Memory limit too small (minimum 4MB)".to_string()));
            }
        }
    }
    
    if let Some(cpu) = resources.cpu() {
        if let Some(quota) = cpu.quota() {
            if quota < 1000 {
                return Err(RuntimeError::Process("CPU quota too small (minimum 1000)".to_string()));
            }
        }
    }
    
    if let Some(pids) = resources.pids() {
        if let Some(limit) = pids.limit() {
            if limit == 0 {
                return Err(RuntimeError::Process("PIDs limit cannot be zero".to_string()));
            }
        }
    }
    
    Ok(())
}

/// Generate spec template for user customization
pub fn generate_spec_template() -> String {
    let spec = SpecBuilder::default()
        .version("1.0.2")
        .root(RootBuilder::default()
            .path("rootfs")
            .readonly(false)
            .build().unwrap())
        .process(ProcessBuilder::default()
            .args(vec!["/bin/sh".to_string()])
            .env(vec![
                "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                "TERM=xterm".to_string(),
            ])
            .cwd("/")
            .build().unwrap())
        .hostname("container")
        .linux(LinuxBuilder::default()
            .namespaces(vec![
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Pid).build().unwrap(),
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Network).build().unwrap(),
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Mount).build().unwrap(),
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Uts).build().unwrap(),
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Ipc).build().unwrap(),
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Cgroup).build().unwrap(),
            ])
            .resources(LinuxResourcesBuilder::default()
                .memory(LinuxMemoryBuilder::default().limit(512 * 1024 * 1024).build().unwrap())
                .cpu(LinuxCpuBuilder::default().shares(1024).build().unwrap())
                .pids(LinuxPidsBuilder::default().limit(1024).build().unwrap())
                .build().unwrap())
            .build().unwrap())
        .build().unwrap();
    
    serde_json::to_string_pretty(&spec).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[test]
    fn test_default_spec() {
        let temp_dir = TempDir::new().unwrap();
        let rootfs = temp_dir.path().join("rootfs");
        std::fs::create_dir_all(&rootfs).unwrap();
        
        let spec = default_spec(&rootfs, &["/bin/sleep".to_string(), "10".to_string()]).unwrap();
        
        assert_eq!(spec.version(), "1.0.2");
        assert!(spec.process().is_some());
        assert!(spec.root().is_some());
        assert!(spec.linux().is_some());
    }
    
    #[test]
    fn test_spec_template() {
        let template = generate_spec_template();
        assert!(template.contains("version"));
        assert!(template.contains("root"));
        assert!(template.contains("process"));
    }
}