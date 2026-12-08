//! WASI (WebAssembly System Interface) support

use anyhow::Result;
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, DirPerms, FilePerms};
use std::path::PathBuf;

/// WASI configuration
#[derive(Debug, Clone)]
pub struct WasiConfig {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub preopened_dirs: Vec<PreopenedDir>,
    pub stdout: Option<PathBuf>,
    pub stderr: Option<PathBuf>,
    pub stdin: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct PreopenedDir {
    pub guest_path: String,
    pub host_path: PathBuf,
    pub dir_perms: DirPerms,
    pub file_perms: FilePerms,
}

impl Default for WasiConfig {
    fn default() -> Self {
        Self {
            args: vec![],
            env: vec![],
            preopened_dirs: vec![],
            stdout: None,
            stderr: None,
            stdin: None,
        }
    }
}

/// Build WASI context
pub fn build_wasi_ctx(config: WasiConfig) -> Result<WasiCtx> {
    let mut builder = WasiCtxBuilder::new();
    
    // Set args
    builder.args(&config.args)?;
    
    // Set env
    for (k, v) in config.env {
        builder.env(k, v)?;
    }
    
    // Add preopened directories
    for dir in config.preopened_dirs {
        builder.preopened_dir(
            dir.host_path,
            dir.guest_path,
            dir.dir_perms,
            dir.file_perms,
        )?;
    }
    
    // Set stdio
    if let Some(stdout) = config.stdout {
        builder.stdout(stdout)?;
    }
    if let Some(stderr) = config.stderr {
        builder.stderr(stderr)?;
    }
    if let Some(stdin) = config.stdin {
        builder.stdin(stdin)?;
    }
    
    Ok(builder.build())
}

/// Create WASI context for container
pub fn create_container_wasi_ctx(
    container_root: &PathBuf,
    args: &[String],
    env: &[(String, String)],
) -> Result<WasiCtx> {
    let config = WasiConfig {
        args: args.to_vec(),
        env: env.to_vec(),
        preopened_dirs: vec![
            PreopenedDir {
                guest_path: "/".to_string(),
                host_path: container_root.clone(),
                dir_perms: DirPerms::all(),
                file_perms: FilePerms::all(),
            },
        ],
        stdout: None,
        stderr: None,
        stdin: None,
    };
    
    build_wasi_ctx(config)
}

/// WASI capability flags
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasiCapabilities {
    pub filesystem: bool,
    pub network: bool,
    pub clocks: bool,
    pub random: bool,
    pub args: bool,
    pub env: bool,
    pub stdio: bool,
}

impl Default for WasiCapabilities {
    fn default() -> Self {
        Self {
            filesystem: true,
            network: false,
            clocks: true,
            random: true,
            args: true,
            env: true,
            stdio: true,
        }
    }
}

/// Build restricted WASI context
pub fn build_restricted_wasi_ctx(
    config: WasiConfig,
    capabilities: WasiCapabilities,
) -> Result<WasiCtx> {
    let mut builder = WasiCtxBuilder::new();
    
    if capabilities.args {
        builder.args(&config.args)?;
    }
    
    if capabilities.env {
        for (k, v) in config.env {
            builder.env(k, v)?;
        }
    }
    
    if capabilities.filesystem {
        for dir in config.preopened_dirs {
            builder.preopened_dir(
                dir.host_path,
                dir.guest_path,
                dir.dir_perms,
                dir.file_perms,
            )?;
        }
    }
    
    if capabilities.stdio {
        if let Some(stdout) = config.stdout {
            builder.stdout(stdout)?;
        }
        if let Some(stderr) = config.stderr {
            builder.stderr(stderr)?;
        }
        if let Some(stdin) = config.stdin {
            builder.stdin(stdin)?;
        }
    }
    
    // Note: clocks, random, network are handled by wasmtime-wasi internally
    
    Ok(builder.build())
}

/// WASI preview 2 (component model) support
pub mod preview2 {
    use super::*;
    use wasmtime_wasi::preview2::{WasiCtx, WasiCtxBuilder};
    
    /// Build WASI P2 context
    pub fn build_wasi_p2_ctx(config: WasiConfig) -> Result<WasiCtx> {
        let mut builder = WasiCtxBuilder::new();
        
        builder.args(&config.args)?;
        
        for (k, v) in config.env {
            builder.env(k, v)?;
        }
        
        for dir in config.preopened_dirs {
            builder.preopened_dir(
                dir.host_path,
                dir.guest_path,
                dir.dir_perms,
                dir.file_perms,
            )?;
        }
        
        if let Some(stdout) = config.stdout {
            builder.stdout(stdout)?;
        }
        if let Some(stderr) = config.stderr {
            builder.stderr(stderr)?;
        }
        if let Some(stdin) = config.stdin {
            builder.stdin(stdin)?;
        }
        
        Ok(builder.build())
    }
    
    /// Create WASI P2 for container
    pub fn create_container_wasi_p2_ctx(
        container_root: &PathBuf,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<WasiCtx> {
        let config = WasiConfig {
            args: args.to_vec(),
            env: env.to_vec(),
            preopened_dirs: vec![
                PreopenedDir {
                    guest_path: "/".to_string(),
                    host_path: container_root.clone(),
                    dir_perms: DirPerms::all(),
                    file_perms: FilePerms::all(),
                },
            ],
            stdout: None,
            stderr: None,
            stdin: None,
        };
        
        build_wasi_p2_ctx(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wasi_config_default() {
        let config = WasiConfig::default();
        assert!(config.args.is_empty());
        assert!(config.preopened_dirs.is_empty());
    }

    #[test]
    fn test_wasi_capabilities_default() {
        let caps = WasiCapabilities::default();
        assert!(caps.filesystem);
        assert!(!caps.network);
    }
}