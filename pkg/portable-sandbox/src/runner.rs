//! Sandbox runner - executes processes in sandboxed environment.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use portable_core::{Error, Result, SandboxProfile};
use crate::{LandlockSandbox, SeccompSandbox, NamespaceSandbox, CapabilitySandbox, NamespaceConfig, CapabilitySet};
use tokio::process::Command as TokioCommand;

/// Sandbox runner
pub struct SandboxRunner {
    profile: SandboxProfile,
    landlock: Option<LandlockSandbox>,
    seccomp: Option<SeccompSandbox>,
    namespace: Option<NamespaceSandbox>,
    capabilities: Option<CapabilitySandbox>,
    env_vars: Vec<(String, String)>,
    working_dir: Option<PathBuf>,
}

impl SandboxRunner {
    pub fn new(profile: SandboxProfile) -> Result<Self> {
        let landlock = if !profile.landlock.rules.is_empty() {
            Some(LandlockSandbox::new(profile.landlock.clone())?)
        } else {
            None
        };

        let seccomp = if !profile.seccomp.rules.is_empty() {
            Some(SeccompSandbox::new(profile.seccomp.clone())?)
        } else {
            None
        };

        let namespace = Some(NamespaceSandbox::new(NamespaceConfig::desktop()));
        let capabilities = Some(CapabilitySandbox::new(CapabilitySet::default()));

        Ok(Self {
            profile,
            landlock,
            seccomp,
            namespace,
            capabilities,
            env_vars: Vec::new(),
            working_dir: None,
        })
    }

    pub fn with_env(mut self, key: String, value: String) -> Self {
        self.env_vars.push((key, value));
        self
    }

    pub fn with_working_dir(mut self, dir: PathBuf) -> Self {
        self.working_dir = Some(dir);
        self
    }

    pub fn disable_landlock(mut self) -> Self {
        self.landlock = None;
        self
    }

    pub fn disable_seccomp(mut self) -> Self {
        self.seccomp = None;
        self
    }

    pub fn disable_namespace(mut self) -> Self {
        self.namespace = None;
        self
    }

    pub fn disable_capabilities(mut self) -> Self {
        self.capabilities = None;
        self
    }

    /// Run command in sandbox
    pub async fn run(&mut self, cmd: &str, args: &[String]) -> Result<SandboxedProcess> {
        // Apply sandbox layers
        if let Some(landlock) = &mut self.landlock {
            landlock.apply()?;
        }

        if let Some(seccomp) = &mut self.seccomp {
            seccomp.apply()?;
        }

        if let Some(namespace) = &mut self.namespace {
            namespace.apply()?;
        }

        if let Some(caps) = &mut self.capabilities {
            caps.apply()?;
        }

        // Build command
        let mut command = TokioCommand::new(cmd);
        command.args(args);

        if let Some(dir) = &self.working_dir {
            command.current_dir(dir);
        }

        for (k, v) in &self.env_vars {
            command.env(k, v);
        }

        // Add sandbox environment variables
        command.env("PORTABLE_SANDBOX", "1");
        command.env("PORTABLE_PROFILE", &self.profile.name);

        // Execute
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::Internal(format!("Failed to spawn process: {}", e)))?;

        Ok(SandboxedProcess { child })
    }

    /// Run with bubblewrap (alternative)
    pub async fn run_bwrap(&mut self, cmd: &str, args: &[String]) -> Result<SandboxedProcess> {
        if !Self::which("bwrap") {
            return Err(Error::Unsupported("bwrap not found".into()));
        }

        let mut bwrap_cmd = TokioCommand::new("bwrap");

        // Basic namespaces
        bwrap_cmd.arg("--unshare-all");
        bwrap_cmd.arg("--share-net");
        bwrap_cmd.arg("--die-with-parent");
        bwrap_cmd.arg("--new-session");

        // Bind mounts
        bwrap_cmd.arg("--ro-bind").arg("/usr").arg("/usr");
        bwrap_cmd.arg("--ro-bind").arg("/lib").arg("/lib");
        bwrap_cmd.arg("--ro-bind").arg("/lib64").arg("/lib64");
        bwrap_cmd.arg("--ro-bind").arg("/etc").arg("/etc");
        bwrap_cmd.arg("--bind").arg("/tmp").arg("/tmp");
        bwrap_cmd.arg("--bind").arg("/var/tmp").arg("/var/tmp");

        // Home directory
        if let Some(home) = dirs::home_dir() {
            bwrap_cmd.arg("--bind").arg(home.join(".config")).arg("/home/user/.config");
            bwrap_cmd.arg("--bind").arg(home.join(".local/share")).arg("/home/user/.local/share");
        }

        // Apply Landlock rules as bind mounts
        if let Some(landlock) = &self.landlock {
            for rule in &landlock.profile().rules {
                match rule.access {
                    portable_core::LandlockAccess::Read => {
                        bwrap_cmd.arg("--ro-bind").arg(&rule.path).arg(&rule.path);
                    }
                    portable_core::LandlockAccess::Write => {
                        bwrap_cmd.arg("--bind").arg(&rule.path).arg(&rule.path);
                    }
                    portable_core::LandlockAccess::ReadWrite => {
                        bwrap_cmd.arg("--bind").arg(&rule.path).arg(&rule.path);
                    }
                    _ => {}
                }
            }
        }

        // Environment
        for (k, v) in &self.env_vars {
            bwrap_cmd.env(k, v);
        }
        bwrap_cmd.env("PORTABLE_SANDBOX", "1");
        bwrap_cmd.env("PORTABLE_PROFILE", &self.profile.name);

        // Execute
        bwrap_cmd.arg("--").arg(cmd).args(args);

        let child = bwrap_cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::Internal(format!("Failed to spawn bwrap: {}", e)))?;

        Ok(SandboxedProcess { child })
    }

    fn which(cmd: &str) -> bool {
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths).find_map(|dir| {
                let path = dir.join(cmd);
                if path.is_file() {
                    Some(path)
                } else {
                    None
                }
            })
        }).is_some()
    }
}

/// Sandboxed process
pub struct SandboxedProcess {
    child: tokio::process::Child,
}

impl SandboxedProcess {
    pub async fn wait(&mut self) -> Result<std::process::ExitStatus> {
        self.child.wait().await
            .map_err(|e| Error::Internal(format!("Wait failed: {}", e)))
    }

    pub async fn stdout(&mut self) -> Result<Vec<u8>> {
        use tokio::io::AsyncReadExt;
        let mut stdout = self.child.stdout.take()
            .ok_or_else(|| Error::Internal("No stdout".into()))?;
        
        let mut output = Vec::new();
        stdout.read_to_end(&mut output).await
            .map_err(|e| Error::Internal(format!("Read stdout failed: {}", e)))?;
        
        Ok(output)
    }

    pub async fn stderr(&mut self) -> Result<Vec<u8>> {
        use tokio::io::AsyncReadExt;
        let mut stderr = self.child.stderr.take()
            .ok_or_else(|| Error::Internal("No stderr".into()))?;
        
        let mut output = Vec::new();
        stderr.read_to_end(&mut output).await
            .map_err(|e| Error::Internal(format!("Read stderr failed: {}", e)))?;
        
        Ok(output)
    }

    pub fn pid(&self) -> u32 {
        self.child.id().unwrap_or(0)
    }

    pub fn kill(&mut self) -> Result<()> {
        self.child.kill().await
            .map_err(|e| Error::Internal(format!("Kill failed: {}", e)))
    }
}

/// Run a command in a sandbox with the given profile
pub async fn run_in_sandbox(
    profile: SandboxProfile,
    cmd: &str,
    args: &[String],
) -> Result<std::process::ExitStatus> {
    let mut runner = SandboxRunner::new(profile)?;
    let mut process = runner.run(cmd, args).await?;
    process.wait().await
}

/// Run a command in a sandbox with bubblewrap
pub async fn run_in_sandbox_bwrap(
    profile: SandboxProfile,
    cmd: &str,
    args: &[String],
) -> Result<std::process::ExitStatus> {
    let mut runner = SandboxRunner::new(profile)?;
    let mut process = runner.run_bwrap(cmd, args).await?;
    process.wait().await
}