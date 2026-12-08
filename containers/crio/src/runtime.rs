//! CRI-O Runtime Manager

use std::collections::HashMap;
use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};

/// Runtime manager for CRI-O
pub struct RuntimeManager {
    default_runtime: String,
    runtimes: HashMap<String, Runtime>,
    conmon_path: String,
    cgroup_manager: String,
}

#[derive(Debug, Clone)]
pub struct Runtime {
    pub runtime_path: String,
    pub runtime_type: String,
    pub runtime_root: String,
}

impl RuntimeManager {
    pub fn new(config: &crate::config::RuntimeConfig) -> Result<Self> {
        Ok(Self {
            default_runtime: config.default_runtime.clone(),
            runtimes: config.runtimes.clone(),
            conmon_path: config.conmon.clone(),
            cgroup_manager: config.cgroup_manager.clone(),
        })
    }

    /// Setup all runtimes
    pub async fn setup(&self) -> Result<()> {
        info!("Setting up CRI-O runtimes");

        // Verify default runtime exists
        if !self.runtimes.contains_key(&self.default_runtime) {
            return Err(anyhow::anyhow!("Default runtime '{}' not configured", self.default_runtime));
        }

        // Verify each runtime binary exists
        for (name, runtime) in &self.runtimes {
            self.verify_runtime(name, runtime)?;
        }

        // Verify conmon exists
        if !PathBuf::from(&self.conmon_path).exists() {
            warn!("conmon not found at {}", self.conmon_path);
        } else {
            info!("conmon found at {}", self.conmon_path);
        }

        info!("All runtimes verified");
        Ok(())
    }

    fn verify_runtime(&self, name: &str, runtime: &Runtime) -> Result<()> {
        let path = PathBuf::from(&runtime.runtime_path);
        if !path.exists() {
            warn!("Runtime '{}' binary not found at {:?}", name, path);
            // Don't fail, just warn - runtime might be installed later
        } else {
            info!("Runtime '{}' verified at {:?}", name, path);
        }

        // Create runtime root directory
        let root = PathBuf::from(&runtime.runtime_root);
        std::fs::create_dir_all(&root)
            .context(format!("Failed to create runtime root for {}", name))?;

        Ok(())
    }

    /// Get runtime by name
    pub fn get_runtime(&self, name: &str) -> Option<&Runtime> {
        self.runtimes.get(name)
    }

    /// Get default runtime
    pub fn get_default_runtime(&self) -> &Runtime {
        self.runtimes.get(&self.default_runtime)
            .expect("Default runtime should exist")
    }

    /// List available runtimes
    pub fn list_runtimes(&self) -> Vec<&str> {
        self.runtimes.keys().map(|s| s.as_str()).collect()
    }

    /// Run a container with specified runtime
    pub async fn run_container(
        &self,
        runtime_name: &str,
        spec: &oci_spec::runtime::Spec,
        bundle_path: &PathBuf,
    ) -> Result<()> {
        let runtime = self.get_runtime(runtime_name)
            .ok_or_else(|| anyhow::anyhow!("Runtime '{}' not found", runtime_name))?;

        info!("Running container with runtime: {}", runtime_name);

        // This would typically use the OCI runtime to create and start the container
        // For now, we simulate the operation
        debug!("Runtime: {:?}", runtime.runtime_path);
        debug!("Bundle: {:?}", bundle_path);
        debug!("Spec: {:?}", spec);

        Ok(())
    }

    /// Create container runtime spec with CRI-O defaults
    pub fn create_container_spec(
        &self,
        runtime_name: &str,
        image: &str,
        command: Vec<String>,
        args: Vec<String>,
        env: Vec<String>,
        mounts: Vec<oci_spec::runtime::Mount>,
        linux: Option<oci_spec::runtime::Linux>,
    ) -> Result<oci_spec::runtime::Spec> {
        let runtime = self.get_runtime(runtime_name)
            .ok_or_else(|| anyhow::anyhow!("Runtime '{}' not found", runtime_name))?;

        let mut spec = oci_spec::runtime::Spec::default();
        
        // Set process
        spec.process = Some(oci_spec::runtime::Process {
            args: Some({
                let mut all_args = command;
                all_args.extend(args);
                all_args
            }),
            env: Some(env),
            cwd: Some("/".to_string()),
            ..Default::default()
        });

        // Set root
        spec.root = Some(oci_spec::runtime::Root {
            path: bundle_path.join("rootfs").to_string_lossy().to_string(),
            readonly: Some(false),
        });

        // Set hostname
        spec.hostname = Some("crio-container".to_string());

        // Set linux config
        if let Some(mut linux_config) = linux {
            // Apply default capabilities
            linux_config.capabilities = Some(oci_spec::runtime::LinuxCapabilities {
                bounding: Some(crate::config::CrioConfig::default().runtime.default_capabilities),
                effective: Some(crate::config::CrioConfig::default().runtime.default_capabilities),
                inheritable: Some(vec![]),
                permitted: Some(crate::config::CrioConfig::default().runtime.default_capabilities),
                ambient: Some(vec![]),
            });

            // Set cgroup manager
            linux_config.cgroups_path = Some(format!("/crio/{}", uuid::Uuid::new_v4()));
            
            spec.linux = Some(linux_config);
        } else {
            let mut linux_config = oci_spec::runtime::Linux::default();
            linux_config.capabilities = Some(oci_spec::runtime::LinuxCapabilities {
                bounding: Some(crate::config::CrioConfig::default().runtime.default_capabilities),
                effective: Some(crate::config::CrioConfig::default().runtime.default_capabilities),
                inheritable: Some(vec![]),
                permitted: Some(crate::config::CrioConfig::default().runtime.default_capabilities),
                ambient: Some(vec![]),
            });
            linux_config.cgroups_path = Some(format!("/crio/{}", uuid::Uuid::new_v4()));
            spec.linux = Some(linux_config);
        }

        // Set mounts
        spec.mounts = Some(mounts);

        // Set annotations
        let mut annotations = std::collections::HashMap::new();
        annotations.insert("io.kubernetes.cri-o.runtime".to_string(), runtime_name.to_string());
        annotations.insert("io.kubernetes.cri-o.runtime-type".to_string(), runtime.runtime_type.clone());
        spec.annotations = Some(annotations);

        Ok(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_manager() {
        let config = crate::config::RuntimeConfig {
            default_runtime: "crun".to_string(),
            runtimes: {
                let mut m = HashMap::new();
                m.insert("crun".to_string(), Runtime {
                    runtime_path: "/usr/bin/crun".to_string(),
                    runtime_type: "oci".to_string(),
                    runtime_root: "/run/crun".to_string(),
                });
                m
            },
            conmon: "/usr/bin/conmon".to_string(),
            cgroup_manager: "cgroupfs".to_string(),
            selinux: false,
            seccomp_profile: "".to_string(),
            default_capabilities: vec![],
            default_env: vec![],
            log_level: "info".to_string(),
            max_log_size: "10m".to_string(),
        };

        let manager = RuntimeManager::new(&config).unwrap();
        assert_eq!(manager.default_runtime, "crun");
        assert!(manager.get_runtime("crun").is_some());
    }
}