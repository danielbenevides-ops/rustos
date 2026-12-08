//! SELinux Policy Compilation and Management
//!
//! Provides tools for compiling, installing, and managing SELinux policies
//! specifically tailored for RUSTOS.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use core::fmt;
#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::process::Command;
#[cfg(feature = "std")]
use std::fs;
use thiserror::Error;

/// Policy compilation errors
#[derive(Error, Debug)]
pub enum PolicyError {
    #[error("Checkpolicy not found in PATH")]
    CheckpolicyNotFound,
    #[error("Policy source directory not found: {0}")]
    SourceNotFound(String),
    #[error("Compilation failed: {0}")]
    CompilationFailed(String),
    #[error("Installation failed: {0}")]
    InstallationFailed(String),
    #[error("Invalid policy module: {0}")]
    InvalidModule(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Policy module metadata
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PolicyModule {
    pub name: String,
    pub version: String,
    pub description: String,
    pub dependencies: Vec<String>,
    pub source_files: Vec<String>,
}

/// Policy build configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PolicyConfig {
    pub name: String,
    pub version: String,
    pub output_dir: String,
    pub source_dir: String,
    pub checkpolicy_args: Vec<String>,
    pub modules: Vec<PolicyModule>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            name: "rustos".to_string(),
            version: "1.0.0".to_string(),
            output_dir: "/etc/selinux/rustos/policy".to_string(),
            source_dir: "/usr/share/selinux/rustos".to_string(),
            checkpolicy_args: vec!["-M".to_string(), "-c".to_string(), "32".to_string()],
            modules: Vec::new(),
        }
    }
}

/// SELinux policy compiler wrapper
pub struct PolicyCompiler {
    config: PolicyConfig,
    checkpolicy_path: String,
}

impl PolicyCompiler {
    /// Create a new policy compiler
    pub fn new(config: PolicyConfig) -> Result<Self, PolicyError> {
        let checkpolicy_path = which::which("checkpolicy")
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "/usr/sbin/checkpolicy".to_string());

        if !Path::new(&checkpolicy_path).exists() {
            return Err(PolicyError::CheckpolicyNotFound);
        }

        Ok(Self { config, checkpolicy_path })
    }

    /// Compile a policy module (.te file) to .mod
    #[cfg(feature = "std")]
    pub fn compile_module(&self, module: &PolicyModule) -> Result<PathBuf, PolicyError> {
        let source_path = Path::new(&self.config.source_dir).join(&module.source_files[0]);
        if !source_path.exists() {
            return Err(PolicyError::SourceNotFound(source_path.display().to_string()));
        }

        let output_path = Path::new(&self.config.output_dir).join(format!("{}.mod", module.name));
        fs::create_dir_all(&self.config.output_dir)?;

        let mut cmd = Command::new(&self.checkpolicy_path);
        cmd.args(&self.config.checkpolicy_args)
            .arg("-o")
            .arg(&output_path)
            .arg(&source_path);

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(PolicyError::CompilationFailed(
                String::from_utf8_lossy(&output.stderr).into_owned()
            ));
        }

        Ok(output_path)
    }

    /// Compile all modules
    #[cfg(feature = "std")]
    pub fn compile_all(&self) -> Result<Vec<PathBuf>, PolicyError> {
        let mut compiled = Vec::new();
        for module in &self.config.modules {
            compiled.push(self.compile_module(module)?);
        }
        Ok(compiled)
    }

    /// Link modules into a policy package (.pp)
    #[cfg(feature = "std")]
    pub fn link_modules(&self, modules: &[PathBuf]) -> Result<PathBuf, PolicyError> {
        let output_path = Path::new(&self.config.output_dir).join(format!("{}.pp", self.config.name));

        let mut cmd = Command::new(&self.checkpolicy_path);
        cmd.arg("-M")
            .arg("-c")
            .arg("32")
            .arg("-o")
            .arg(&output_path);

        for module in modules {
            cmd.arg(module);
        }

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(PolicyError::CompilationFailed(
                String::from_utf8_lossy(&output.stderr).into_owned()
            ));
        }

        Ok(output_path)
    }

    /// Build complete policy package
    #[cfg(feature = "std")]
    pub fn build(&self) -> Result<PathBuf, PolicyError> {
        let modules = self.compile_all()?;
        self.link_modules(&modules)
    }
}

/// RUSTOS Targeted Policy Definition
pub mod targeted {
    use super::*;

    /// Base policy module for RUSTOS
    pub fn base_module() -> PolicyModule {
        PolicyModule {
            name: "rustos_base".to_string(),
            version: "1.0.0".to_string(),
            description: "Base RUSTOS policy".to_string(),
            dependencies: vec![],
            source_files: vec!["rustos_base.te".to_string()],
        }
    }

    /// Init system policy (runit integration)
    pub fn init_module() -> PolicyModule {
        PolicyModule {
            name: "rustos_init".to_string(),
            version: "1.0.0".to_string(),
            description: "RUSTOS init system (runit) policy".to_string(),
            dependencies: vec!["rustos_base".to_string()],
            source_files: vec!["rustos_init.te".to_string()],
        }
    }

    /// Network services policy
    pub fn network_module() -> PolicyModule {
        PolicyModule {
            name: "rustos_network".to_string(),
            version: "1.0.0".to_string(),
            description: "RUSTOS network services policy".to_string(),
            dependencies: vec!["rustos_base".to_string()],
            source_files: vec!["rustos_network.te".to_string()],
        }
    }

    /// Storage services policy
    pub fn storage_module() -> PolicyModule {
        PolicyModule {
            name: "rustos_storage".to_string(),
            version: "1.0.0".to_string(),
            description: "RUSTOS storage services policy".to_string(),
            dependencies: vec!["rustos_base".to_string()],
            source_files: vec!["rustos_storage.te".to_string()],
        }
    }

    /// Security services policy
    pub fn security_module() -> PolicyModule {
        PolicyModule {
            name: "rustos_security".to_string(),
            version: "1.0.0".to_string(),
            description: "RUSTOS security services policy".to_string(),
            dependencies: vec!["rustos_base".to_string()],
            source_files: vec!["rustos_security.te".to_string()],
        }
    }

    /// All RUSTOS modules
    pub fn all_modules() -> Vec<PolicyModule> {
        vec![
            base_module(),
            init_module(),
            network_module(),
            storage_module(),
            security_module(),
        ]
    }
}

/// Default RUSTOS policy configuration
pub fn default_config() -> PolicyConfig {
    PolicyConfig {
        modules: targeted::all_modules(),
        ..Default::default()
    }
}

/// Generate policy source files for RUSTOS
#[cfg(feature = "std")]
pub fn generate_policy_sources(output_dir: &Path) -> Result<(), PolicyError> {
    fs::create_dir_all(output_dir)?;

    // Generate base.te
    fs::write(output_dir.join("rustos_base.te"), BASE_TE)?;

    // Generate init.te
    fs::write(output_dir.join("rustos_init.te"), INIT_TE)?;

    // Generate network.te
    fs::write(output_dir.join("rustos_network.te"), NETWORK_TE)?;

    // Generate storage.te
    fs::write(output_dir.join("rustos_storage.te"), STORAGE_TE)?;

    // Generate security.te
    fs::write(output_dir.join("rustos_security.te"), SECURITY_TE)?;

    // Generate file_contexts
    fs::write(output_dir.join("file_contexts"), FILE_CONTEXTS)?;

    // Generate genfs_contexts
    fs::write(output_dir.join("genfs_contexts"), GENFS_CONTEXTS)?;

    // Generate netif_contexts
    fs::write(output_dir.join("netif_contexts"), NETIF_CONTEXTS)?;

    // Generate port_contexts
    fs::write(output_dir.join("port_contexts"), PORT_CONTEXTS)?;

    // Generate node_contexts
    fs::write(output_dir.join("node_contexts"), NODE_CONTEXTS)?;

    Ok(())
}

// Policy source templates
const BASE_TE: &str = r#"
policy_module(rustos_base, 1.0.0)

########################################
# RUSTOS Base Types and Attributes
########################################

# Base types
type rustos_t;
type rustos_exec_t;
type rustos_tmp_t;
type rustos_var_run_t;
type rustos_var_log_t;
type rustos_etc_t;
type rustos_lib_t;
type rustos_bin_t;
type rustos_sbin_t;
type rustos_usr_t;

# Domain attribute
attribute rustos_domain;
attribute rustos_privileged_domain;
attribute rustos_unprivileged_domain;

# Type attributes
attribute rustos_file_type;
attribute rustos_config_type;
attribute rustos_log_type;
attribute rustos_run_type;
attribute rustos_tmp_type;

# Assign base types to attributes
typeattribute rustos_t rustos_domain;
typeattribute rustos_t rustos_privileged_domain;

typeattribute rustos_exec_t rustos_file_type;
typeattribute rustos_etc_t rustos_file_type;
typeattribute rustos_etc_t rustos_config_type;
typeattribute rustos_lib_t rustos_file_type;
typeattribute rustos_bin_t rustos_file_type;
typeattribute rustos_sbin_t rustos_file_type;
typeattribute rustos_usr_t rustos_file_type;
typeattribute rustos_var_log_t rustos_file_type;
typeattribute rustos_var_log_t rustos_log_type;
typeattribute rustos_var_run_t rustos_file_type;
typeattribute rustos_var_run_t rustos_run_type;
typeattribute rustos_tmp_t rustos_file_type;
typeattribute rustos_tmp_t rustos_tmp_type;

########################################
# Base Rules
########################################

# Allow rustos domains to read/write their own files
allow rustos_domain rustos_file_type:file { read write create unlink getattr setattr };
allow rustos_domain rustos_dir_type:dir { read write create unlink getattr setattr };

# Config files
allow rustos_domain rustos_config_type:file { read getattr };

# Log files
allow rustos_domain rustos_log_type:file { read write create append getattr };
allow rustos_domain rustos_log_type:dir { read write create getattr };

# Runtime files
allow rustos_domain rustos_run_type:file { read write create unlink getattr };
allow rustos_domain rustos_run_type:dir { read write create getattr };

# Temp files
allow rustos_domain rustos_tmp_type:file { read write create unlink getattr };
allow rustos_domain rustos_tmp_type:dir { read write create getattr };

# Execute own binaries
allow rustos_domain rustos_exec_t:file { read getattr execute execute_no_trans };
allow rustos_domain rustos_bin_t:file { read getattr execute execute_no_trans };
allow rustos_domain rustos_sbin_t:file { read getattr execute execute_no_trans };

# Libraries
allow rustos_domain rustos_lib_t:file { read getattr execute };

# Capability rules
allow rustos_privileged_domain self:capability { setuid setgid dac_override sys_resource sys_admin };
allow rustos_unprivileged_domain self:capability { };

# Process rules
allow rustos_domain self:process { signal signull getattr setpgid };
allow rustos_privileged_domain self:process { fork transition };

# Socket rules
allow rustos_domain self:unix_stream_socket { create connect ioctl read write getattr setattr };
allow rustos_domain self:unix_dgram_socket { create connect ioctl read write getattr setattr };
allow rustos_domain self:tcp_socket { create connect accept bind listen ioctl read write getattr };
allow rustos_domain self:udp_socket { create connect ioctl read write getattr };

# D-Bus
allow rustos_domain self:dbus { send_msg acquire_svc };

# Keyring
allow rustos_domain self:key { create read write search link setattr };
allow rustos_domain self:keyring { create read write search link setattr };

# Filesystem
allow rustos_domain fs_type:filesystem { getattr mount unmount };

# Kernel
allow rustos_domain kernel_t:system { syslog_read };

# Device access
allow rustos_domain null_device_t:chr_file { read write getattr };
allow rustos_domain zero_device_t:chr_file { read write getattr };
allow rustos_domain random_device_t:chr_file { read getattr };
allow rustos_domain urandom_device_t:chr_file { read getattr };
allow rustos_domain tty_device_t:chr_file { read write getattr ioctl };

########################################
# Runit Integration
########################################

# Runit types
type runit_t;
type runit_exec_t;
type runit_var_service_t;
type runit_ctl_t;

typeattribute runit_t rustos_domain;
typeattribute runit_t rustos_privileged_domain;

# Allow runit to manage services
allow runit_t rustos_var_run_t:dir { read write create add_name remove_name };
allow runit_t rustos_var_run_t:file { read write create unlink };
allow runit_t rustos_ctl_t:fifo_file { read write };

# Runit can execute service scripts
allow runit_t rustos_exec_t:file { execute execute_no_trans };
allow runit_t rustos_bin_t:file { execute execute_no_trans };
allow runit_t rustos_sbin_t:file { execute execute_no_trans };

# Runit can read service definitions
allow runit_t rustos_etc_t:dir { read getattr };
allow runit_t rustos_etc_t:file { read getattr };
"#;

const INIT_TE: &str = r#"
policy_module(rustos_init, 1.0.0)

require {
    type rustos_t;
    type rustos_exec_t;
    type rustos_etc_t;
    type rustos_var_run_t;
    type rustos_var_log_t;
    type runit_t;
    type runit_exec_t;
    type runit_var_service_t;
    type runit_ctl_t;
    attribute rustos_domain;
    attribute rustos_privileged_domain;
}

########################################
# Init System (runit) Policy
########################################

# Runit as init
init_daemon_domain(runit_t, runit_exec_t)

# Runit manages all services
allow runit_t rustos_domain:process { transition sigchld signal signull };
allow runit_t rustos_exec_t:file entrypoint;

# Service directory
allow runit_t runit_var_service_t:dir { read write getattr search };
allow runit_t runit_var_service_t:lnk_file { read getattr };

# Control fifo
allow runit_t runit_ctl_t:fifo_file { read write };

# Logging
logging_send_syslog_msg(runit_t)
logging_send_audit_msg(runit_t)

# Capabilities for init
allow runit_t self:capability {
    setuid setgid
    dac_override dac_read_search
    sys_resource sys_admin sys_tty_config
    cap_dac_override cap_sys_admin cap_sys_resource
};

# Runit can manage service processes
allow runit_t self:process { fork execmem execstack };

# File contexts for runit
# /etc/runit -> rustos_etc_t
# /run/runit -> rustos_var_run_t
# /var/log/runit -> rustos_var_log_t
# /usr/bin/runit -> rustos_bin_t
# /usr/bin/sv -> rustos_bin_t
# /usr/bin/chpst -> rustos_bin_t
# /usr/bin/runsv -> rustos_bin_t
# /usr/bin/runsvdir -> rustos_bin_t
# /usr/bin/runsvchdir -> rustos_bin_t
# /usr/bin/svlogd -> rustos_bin_t
# /usr/bin/utmpset -> rustos_bin_t
"#;

const NETWORK_TE: &str = r#"
policy_module(rustos_network, 1.0.0)

require {
    type rustos_t;
    type rustos_exec_t;
    type rustos_etc_t;
    type rustos_var_run_t;
    type rustos_var_log_t;
    attribute rustos_domain;
    attribute rustos_privileged_domain;
}

########################################
# Network Services
########################################

# Network service types
type rustos_network_t;
type rustos_network_exec_t;
type rustos_network_port_t;
type rustos_network_var_run_t;
type rustos_network_var_log_t;
type rustos_network_etc_t;

typeattribute rustos_network_t rustos_domain;
typeattribute rustos_network_t rustos_unprivileged_domain;

typeattribute rustos_network_exec_t rustos_file_type;
typeattribute rustos_network_port_t rustos_file_type;
typeattribute rustos_network_var_run_t rustos_file_type;
typeattribute rustos_network_var_run_t rustos_run_type;
typeattribute rustos_network_var_log_t rustos_file_type;
typeattribute rustos_network_var_log_t rustos_log_type;
typeattribute rustos_network_etc_t rustos_file_type;
typeattribute rustos_network_etc_t rustos_config_type;

# Network service can bind to network ports
allow rustos_network_t rustos_network_port_t:tcp_socket { name_bind name_connect };
allow rustos_network_t rustos_network_port_t:udp_socket { name_bind };

# Network service transitions
allow rustos_t rustos_network_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_network_exec_t:process rustos_network_t;

# Network service file access
allow rustos_network_t rustos_network_etc_t:dir { read getattr };
allow rustos_network_t rustos_network_etc_t:file { read getattr };
allow rustos_network_t rustos_network_var_run_t:dir { read write create getattr };
allow rustos_network_t rustos_network_var_run_t:file { read write create unlink getattr };
allow rustos_network_t rustos_network_var_log_t:dir { read write create getattr };
allow rustos_network_t rustos_network_var_log_t:file { read write create append getattr };

# Capabilities
allow rustos_network_t self:capability { net_bind_service net_raw net_admin };

# DHCP client
type rustos_dhcp_t;
type rustos_dhcp_exec_t;
typeattribute rustos_dhcp_t rustos_domain;
typeattribute rustos_dhcp_t rustos_unprivileged_domain;
allow rustos_t rustos_dhcp_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_dhcp_exec_t:process rustos_dhcp_t;
allow rustos_dhcp_t self:capability { net_admin net_raw net_bind_service };
allow rustos_dhcp_t rustos_var_run_t:dir { read write create getattr };
allow rustos_dhcp_t rustos_var_run_t:file { read write create unlink getattr };

# DNS resolver
type rustos_dns_t;
type rustos_dns_exec_t;
typeattribute rustos_dns_t rustos_domain;
typeattribute rustos_dns_t rustos_unprivileged_domain;
allow rustos_t rustos_dns_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_dns_exec_t:process rustos_dns_t;
allow rustos_dns_t self:capability { net_bind_service };
allow rustos_dns_t rustos_network_port_t:udp_socket { name_bind };
allow rustos_dns_t rustos_etc_t:dir { read getattr };
allow rustos_dns_t rustos_etc_t:file { read getattr };

# SSH daemon
type rustos_sshd_t;
type rustos_sshd_exec_t;
type rustos_sshd_var_run_t;
type rustos_sshd_key_t;
typeattribute rustos_sshd_t rustos_domain;
typeattribute rustos_sshd_t rustos_privileged_domain;
allow rustos_t rustos_sshd_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_sshd_exec_t:process rustos_sshd_t;
allow rustos_sshd_t self:capability { setuid setgid dac_override sys_resource };
allow rustos_sshd_t rustos_sshd_var_run_t:dir { read write create getattr };
allow rustos_sshd_t rustos_sshd_var_run_t:file { read write create unlink getattr };
allow rustos_sshd_t rustos_sshd_key_t:file { read getattr };
allow rustos_sshd_t rustos_etc_t:dir { read getattr };
allow rustos_sshd_t rustos_etc_t:file { read getattr };
allow rustos_sshd_t rustos_network_port_t:tcp_socket { name_bind name_connect accept listen };

# NTP daemon
type rustos_ntp_t;
type rustos_ntp_exec_t;
typeattribute rustos_ntp_t rustos_domain;
typeattribute rustos_ntp_t rustos_unprivileged_domain;
allow rustos_t rustos_ntp_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_ntp_exec_t:process rustos_ntp_t;
allow rustos_ntp_t self:capability { net_bind_service sys_time };
allow rustos_ntp_t rustos_network_port_t:udp_socket { name_bind };
allow rustos_ntp_t rustos_var_run_t:dir { read write create getattr };
allow rustos_ntp_t rustos_var_run_t:file { read write create unlink getattr };
"#;

const STORAGE_TE: &str = r#"
policy_module(rustos_storage, 1.0.0)

require {
    type rustos_t;
    type rustos_exec_t;
    type rustos_etc_t;
    type rustos_var_run_t;
    type rustos_var_log_t;
    attribute rustos_domain;
    attribute rustos_privileged_domain;
}

########################################
# Storage Services
########################################

# Storage service types
type rustos_storage_t;
type rustos_storage_exec_t;
type rustos_storage_var_run_t;
type rustos_storage_var_log_t;
type rustos_storage_etc_t;
type rustos_block_device_t;
type rustos_mount_t;

typeattribute rustos_storage_t rustos_domain;
typeattribute rustos_storage_t rustos_privileged_domain;

typeattribute rustos_storage_exec_t rustos_file_type;
typeattribute rustos_storage_var_run_t rustos_file_type;
typeattribute rustos_storage_var_run_t rustos_run_type;
typeattribute rustos_storage_var_log_t rustos_file_type;
typeattribute rustos_storage_var_log_t rustos_log_type;
typeattribute rustos_storage_etc_t rustos_file_type;
typeattribute rustos_storage_etc_t rustos_config_type;
typeattribute rustos_block_device_t rustos_file_type;
typeattribute rustos_mount_t rustos_file_type;

# Storage service transitions
allow rustos_t rustos_storage_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_storage_exec_t:process rustos_storage_t;

# Block device access
allow rustos_storage_t rustos_block_device_t:blk_file { read write getattr ioctl lock };

# Mount operations
allow rustos_storage_t rustos_mount_t:filesystem { mount unmount getattr };
allow rustos_storage_t self:capability { sys_admin sys_resource dac_override };

# Filesystem management
allow rustos_storage_t fs_type:filesystem { mount unmount getattr };

# LVM
type rustos_lvm_t;
type rustos_lvm_exec_t;
typeattribute rustos_lvm_t rustos_domain;
typeattribute rustos_lvm_t rustos_privileged_domain;
allow rustos_t rustos_lvm_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_lvm_exec_t:process rustos_lvm_t;
allow rustos_lvm_t rustos_block_device_t:blk_file { read write getattr ioctl };
allow rustos_lvm_t self:capability { sys_admin sys_resource };

# Filesystem types
type rustos_fsadm_t;
type rustos_fsadm_exec_t;
typeattribute rustos_fsadm_t rustos_domain;
typeattribute rustos_fsadm_t rustos_privileged_domain;
allow rustos_t rustos_fsadm_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_fsadm_exec_t:process rustos_fsadm_t;
allow rustos_fsadm_t rustos_block_device_t:blk_file { read write getattr ioctl };
allow rustos_fsadm_t fs_type:filesystem { mount unmount getattr };
allow rustos_fsadm_t self:capability { sys_admin sys_resource };

# Mount namespace
allow rustos_storage_t self:mount { create unmount };

# Device mapper
type rustos_dm_t;
type rustos_dm_exec_t;
typeattribute rustos_dm_t rustos_domain;
typeattribute rustos_dm_t rustos_privileged_domain;
allow rustos_t rustos_dm_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_dm_exec_t:process rustos_dm_t;
allow rustos_dm_t rustos_block_device_t:blk_file { read write getattr ioctl };
allow rustos_dm_t self:capability { sys_admin };
"#;

const SECURITY_TE: &str = r#"
policy_module(rustos_security, 1.0.0)

require {
    type rustos_t;
    type rustos_exec_t;
    type rustos_etc_t;
    type rustos_var_run_t;
    type rustos_var_log_t;
    attribute rustos_domain;
    attribute rustos_privileged_domain;
}

########################################
# Security Services
########################################

# Audit daemon
type rustos_auditd_t;
type rustos_auditd_exec_t;
type rustos_auditd_var_run_t;
type rustos_auditd_var_log_t;
type rustos_auditd_etc_t;

typeattribute rustos_auditd_t rustos_domain;
typeattribute rustos_auditd_t rustos_privileged_domain;

typeattribute rustos_auditd_exec_t rustos_file_type;
typeattribute rustos_auditd_var_run_t rustos_file_type;
typeattribute rustos_auditd_var_run_t rustos_run_type;
typeattribute rustos_auditd_var_log_t rustos_file_type;
typeattribute rustos_auditd_var_log_t rustos_log_type;
typeattribute rustos_auditd_etc_t rustos_file_type;
typeattribute rustos_auditd_etc_t rustos_config_type;

allow rustos_t rustos_auditd_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_auditd_exec_t:process rustos_auditd_t;

allow rustos_auditd_t self:capability { audit_write audit_control audit_read };
allow rustos_auditd_t rustos_auditd_var_run_t:dir { read write create getattr };
allow rustos_auditd_t rustos_auditd_var_run_t:file { read write create unlink getattr };
allow rustos_auditd_t rustos_auditd_var_log_t:dir { read write create getattr };
allow rustos_auditd_t rustos_auditd_var_log_t:file { read write create append getattr };
allow rustos_auditd_t rustos_auditd_etc_t:dir { read getattr };
allow rustos_auditd_t rustos_auditd_etc_t:file { read getattr };
allow rustos_auditd_t self:netlink_audit_socket { create read write };

# SELinux management tools
type rustos_semanage_t;
type rustos_semanage_exec_t;
typeattribute rustos_semanage_t rustos_domain;
typeattribute rustos_semanage_t rustos_privileged_domain;
allow rustos_t rustos_semanage_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_semanage_exec_t:process rustos_semanage_t;
allow rustos_semanage_t self:capability { dac_override sys_admin };
allow rustos_semanage_t rustos_etc_t:dir { read write getattr };
allow rustos_semanage_t rustos_etc_t:file { read write create unlink getattr };

# Security policy load
type rustos_load_policy_t;
type rustos_load_policy_exec_t;
typeattribute rustos_load_policy_t rustos_domain;
typeattribute rustos_load_policy_t rustos_privileged_domain;
allow rustos_t rustos_load_policy_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_load_policy_exec_t:process rustos_load_policy_t;
allow rustos_load_policy_t self:capability { mac_admin mac_override };
allow rustos_load_policy_t security_t:security { load_policy check_context };

# Kernel security
allow rustos_privileged_domain security_t:security {
    load_policy
    check_context
    compute_av
    compute_create
    compute_relabel
    compute_member
    compute_user
    setbool
    setsecparam
    read_policy
};

# Capability bounding
allow rustos_domain self:capability2 { };

# MAC override for security tools
allow rustos_semanage_t self:capability { mac_override mac_admin };
allow rustos_load_policy_t self:capability { mac_override mac_admin };
allow rustos_auditd_t self:capability { audit_write audit_control };

# Keyring for security keys
allow rustos_privileged_domain self:key { create read write search link setattr };
allow rustos_privileged_domain self:keyring { create read write search link setattr };

# Integrity measurement
type rustos_ima_t;
type rustos_ima_exec_t;
typeattribute rustos_ima_t rustos_domain;
typeattribute rustos_ima_t rustos_privileged_domain;
allow rustos_t rustos_ima_exec_t:file { execute execute_no_trans };
type_transition rustos_t rustos_ima_exec_t:process rustos_ima_t;
allow rustos_ima_t self:capability { mac_admin };
"#;

const FILE_CONTEXTS: &str = r#"
# RUSTOS file contexts
/etc/rustos(/.*)?                          system_u:object_r:rustos_etc_t:s0
/etc/runit(/.*)?                           system_u:object_r:rustos_etc_t:s0
/etc/sv(/.*)?                              system_u:object_r:rustos_etc_t:s0
/usr/bin/runit                             system_u:object_r:rustos_bin_t:s0
/usr/bin/sv                                system_u:object_r:rustos_bin_t:s0
/usr/bin/chpst                             system_u:object_r:rustos_bin_t:s0
/usr/bin/runsv                             system_u:object_r:rustos_bin_t:s0
/usr/bin/runsvdir                          system_u:object_r:rustos_bin_t:s0
/usr/bin/runsvchdir                        system_u:object_r:rustos_bin_t:s0
/usr/bin/svlogd                            system_u:object_r:rustos_bin_t:s0
/usr/bin/utmpset                           system_u:object_r:rustos_bin_t:s0
/sbin/runit-init                           system_u:object_r:rustos_sbin_t:s0
/sbin/runsvdir                             system_u:object_r:rustos_sbin_t:s0
/var/run/runit(/.*)?                       system_u:object_r:rustos_var_run_t:s0
/var/log/runit(/.*)?                       system_u:object_r:rustos_var_log_t:s0
/var/service(/.*)?                         system_u:object_r:rustos_var_run_t:s0
/run/runit(/.*)?                           system_u:object_r:rustos_var_run_t:s0
/run/rustos(/.*)?                          system_u:object_r:rustos_var_run_t:s0
/var/log/rustos(/.*)?                      system_u:object_r:rustos_var_log_t:s0
/tmp/rustos(/.*)?                          system_u:object_r:rustos_tmp_t:s0
/var/tmp/rustos(/.*)?                      system_u:object_r:rustos_tmp_t:s0
/dev/rustos.*                              system_u:object_r:rustos_block_device_t:s0
"#;

const GENFS_CONTEXTS: &str = r#"
# RUSTOS genfs contexts
genfscon proc /rustos                  system_u:object_r:rustos_proc_t:s0
genfscon sysfs /rustos                 system_u:object_r:rustos_sysfs_t:s0
genfscon debugfs /rustos               system_u:object_r:rustos_debugfs_t:s0
genfscon tmpfs /rustos                 system_u:object_r:rustos_tmp_t:s0
genfscon devtmpfs /rustos              system_u:object_r:rustos_device_t:s0
"#;

const NETIF_CONTEXTS: &str = r#"
# RUSTOS network interface contexts
netifcon lo    system_u:object_r:rustos_loopback_if_t:s0
netifcon eth*  system_u:object_r:rustos_netif_t:s0
netifcon wlan* system_u:object_r:rustos_wifi_if_t:s0
netifcon br*   system_u:object_r:rustos_bridge_if_t:s0
netifcon veth* system_u:object_r:rustos_veth_if_t:s0
netifcon docker* system_u:object_r:rustos_docker_if_t:s0
"#;

const PORT_CONTEXTS: &str = r#"
# RUSTOS port contexts
portcon tcp 22   system_u:object_r:rustos_sshd_port_t:s0
portcon tcp 80   system_u:object_r:rustos_http_port_t:s0
portcon tcp 443  system_u:object_r:rustos_https_port_t:s0
portcon tcp 53   system_u:object_r:rustos_dns_port_t:s0
portcon udp 53   system_u:object_r:rustos_dns_port_t:s0
portcon udp 67   system_u:object_r:rustos_dhcp_port_t:s0
portcon udp 68   system_u:object_r:rustos_dhcp_port_t:s0
portcon udp 123  system_u:object_r:rustos_ntp_port_t:s0
portcon tcp 631  system_u:object_r:rustos_ipp_port_t:s0
portcon tcp 3306 system_u:object_r:rustos_mysql_port_t:s0
portcon tcp 5432 system_u:object_r:rustos_postgres_port_t:s0
portcon tcp 6379 system_u:object_r:rustos_redis_port_t:s0
portcon tcp 8080 system_u:object_r:rustos_proxy_port_t:s0
portcon tcp 8443 system_u:object_r:rustos_proxy_ssl_port_t:s0
"#;

const NODE_CONTEXTS: &str = r#"
# RUSTOS node contexts
nodecon 127.0.0.1    system_u:object_r:rustos_loopback_node_t:s0
nodecon 127.0.0.0/8  system_u:object_r:rustos_loopback_node_t:s0
nodecon ::1          system_u:object_r:rustos_loopback_node_t:s0
nodecon ::1/128      system_u:object_r:rustos_loopback_node_t:s0
nodecon 10.0.0.0/8   system_u:object_r:rustos_private_node_t:s0
nodecon 172.16.0.0/12 system_u:object_r:rustos_private_node_t:s0
nodecon 192.168.0.0/16 system_u:object_r:rustos_private_node_t:s0
nodecon fc00::/7     system_u:object_r:rustos_private_node_t:s0
"#;