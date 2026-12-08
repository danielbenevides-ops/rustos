//! Command execution utilities

use std::process::{Command, Stdio, Output};
use std::time::Duration;
use anyhow::{Context, Result};
use tracing::{debug, info, warn};
use tokio::time::timeout;

use crate::error::*;

/// Execute a command with timeout and output capture
pub async fn execute_command(
    program: &str,
    args: &[&str],
    timeout_secs: Option<u64>,
    input: Option<&str>,
) -> Result<CommandResult> {
    debug!("Executing: {} {}", program, args.join(" "));

    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd.spawn()
        .with_context(|| format!("Failed to spawn {}", program))?;

    // Write input if provided
    if let Some(input) = input {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin.write_all(input.as_bytes())?;
        }
    }

    // Wait with timeout
    let output = if let Some(secs) = timeout_secs {
        match timeout(Duration::from_secs(secs), child.wait_with_output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => {
                let _ = child.kill();
                return Err(ExecError::Timeout {
                    command: format!("{} {}", program, args.join(" ")),
                    seconds: secs,
                }.into());
            }
        }
    } else {
        child.wait_with_output()
            .with_context(|| format!("Failed to wait for {}", program))?
    };

    Ok(CommandResult {
        status: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        success: output.status.success(),
    })
}

/// Execute command in chroot
pub async fn execute_in_chroot(
    root_dir: &std::path::Path,
    program: &str,
    args: &[&str],
    timeout_secs: Option<u64>,
    input: Option<&str>,
) -> Result<CommandResult> {
    let mut chroot_args = vec!["chroot".to_string(), root_dir.to_string_lossy().to_string()];
    chroot_args.extend(args.iter().map(|s| s.to_string()));
    
    execute_command("chroot", &chroot_args.iter().map(|s| s.as_str()).collect::<Vec<_>>(), timeout_secs, input).await
}

/// Execute multiple commands in sequence (pipeline)
pub async fn execute_pipeline(
    commands: Vec<(&str, Vec<&str>)>,
    timeout_secs: Option<u64>,
) -> Result<CommandResult> {
    if commands.is_empty() {
        return Ok(CommandResult::default());
    }

    let mut last_output = String::new();
    
    for (i, (program, args)) in commands.into_iter().enumerate() {
        let input = if i > 0 { Some(last_output.as_str()) } else { None };
        let result = execute_command(program, &args, timeout_secs, input).await?;
        
        if !result.success {
            return Ok(result);
        }
        
        last_output = result.stdout;
    }

    Ok(CommandResult {
        success: true,
        stdout: last_output,
        ..Default::default()
    })
}

/// Command result
#[derive(Debug, Default, Clone)]
pub struct CommandResult {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}

impl CommandResult {
    pub fn stdout(&self) -> &str {
        &self.stdout
    }

    pub fn stderr(&self) -> &str {
        &self.stderr
    }

    pub fn status(&self) -> i32 {
        self.status
    }

    pub fn is_success(&self) -> bool {
        self.success
    }
}

/// Background process handle
pub struct BackgroundProcess {
    child: std::process::Child,
}

impl BackgroundProcess {
    pub fn spawn(program: &str, args: &[&str]) -> Result<Self> {
        let child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Failed to spawn {}", program))?;

        Ok(Self { child })
    }

    pub fn wait(self) -> Result<CommandResult> {
        let output = self.child.wait_with_output()?;
        Ok(CommandResult {
            status: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            success: output.status.success(),
        })
    }

    pub fn try_wait(&mut self) -> Result<Option<CommandResult>> {
        match self.child.try_wait()? {
            Some(status) => {
                let output = self.child.wait_with_output()?;
                Ok(Some(CommandResult {
                    status: output.status.code().unwrap_or(-1),
                    stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                    stderr: String::from_utf8_lossy(&output.stderr).to_string(),
                    success: output.status.success(),
                }))
            }
            None => Ok(None),
        }
    }

    pub fn kill(&mut self) -> Result<()> {
        self.child.kill()?;
        Ok(())
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}

/// Progress tracking for long-running commands
pub struct ProgressTracker {
    total: u64,
    current: u64,
    callback: Box<dyn Fn(u64, u64) + Send + Sync>,
}

impl ProgressTracker {
    pub fn new<F>(total: u64, callback: F) -> Self
    where
        F: Fn(u64, u64) + Send + Sync + 'static,
    {
        Self {
            total,
            current: 0,
            callback: Box::new(callback),
        }
    }

    pub fn update(&mut self, current: u64) {
        self.current = current.min(self.total);
        (self.callback)(self.current, self.total);
    }

    pub fn increment(&mut self, delta: u64) {
        self.update(self.current + delta);
    }

    pub fn finish(&mut self) {
        self.update(self.total);
    }
}

/// Command builder for complex operations
pub struct CommandBuilder {
    program: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
    working_dir: Option<std::path::PathBuf>,
    timeout: Option<Duration>,
    input: Option<String>,
}

impl CommandBuilder {
    pub fn new(program: &str) -> Self {
        Self {
            program: program.to_string(),
            args: Vec::new(),
            env: Vec::new(),
            working_dir: None,
            timeout: None,
            input: None,
        }
    }

    pub fn arg(mut self, arg: &str) -> Self {
        self.args.push(arg.to_string());
        self
    }

    pub fn args(mut self, args: &[&str]) -> Self {
        self.args.extend(args.iter().map(|s| s.to_string()));
        self
    }

    pub fn env(mut self, key: &str, value: &str) -> Self {
        self.env.push((key.to_string(), value.to_string()));
        self
    }

    pub fn working_dir(mut self, dir: &std::path::Path) -> Self {
        self.working_dir = Some(dir.to_path_buf());
        self
    }

    pub fn timeout(mut self, duration: Duration) -> Self {
        self.timeout = Some(duration);
        self
    }

    pub fn input(mut self, input: &str) -> Self {
        self.input = Some(input.to_string());
        self
    }

    pub async fn execute(self) -> Result<CommandResult> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);
        
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        
        if let Some(dir) = &self.working_dir {
            cmd.current_dir(dir);
        }

        cmd.stdin(if self.input.is_some() { Stdio::piped() } else { Stdio::null() });
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd.spawn()
            .with_context(|| format!("Failed to spawn {}", self.program))?;

        if let Some(input) = self.input {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                stdin.write_all(input.as_bytes())?;
            }
        }

        let output = if let Some(timeout) = self.timeout {
            match tokio::time::timeout(timeout, child.wait_with_output()).await {
                Ok(Ok(output)) => output,
                Ok(Err(e)) => return Err(e.into()),
                Err(_) => {
                    let _ = child.kill();
                    return Err(ExecError::Timeout {
                        command: format!("{} {}", self.program, self.args.join(" ")),
                        seconds: timeout.as_secs(),
                    }.into());
                }
            }
        } else {
            child.wait_with_output()
                .with_context(|| format!("Failed to wait for {}", self.program))?
        };

        Ok(CommandResult {
            status: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            success: output.status.success(),
        })
    }

    pub fn spawn(self) -> Result<BackgroundProcess> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);
        
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        
        if let Some(dir) = &self.working_dir {
            cmd.current_dir(dir);
        }

        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Failed to spawn {}", self.program))?;

        Ok(BackgroundProcess { child })
    }
}

/// Common system commands
pub mod syscmd {
    use super::*;

    /// Run lsblk with JSON output
    pub async fn lsblk_json(args: &[&str]) -> Result<CommandResult> {
        let mut full_args = vec!["-J"];
        full_args.extend(args);
        execute_command("lsblk", &full_args, Some(30), None).await
    }

    /// Run blkid with JSON output
    pub async fn blkid_json(device: &str) -> Result<CommandResult> {
        execute_command("blkid", &["-J", device], Some(10), None).await
    }

    /// Run cryptsetup
    pub async fn cryptsetup(args: &[&str], input: Option<&str>) -> Result<CommandResult> {
        execute_command("cryptsetup", args, Some(60), input).await
    }

    /// Run mkfs
    pub async fn mkfs(fstype: &str, device: &str, args: &[&str]) -> Result<CommandResult> {
        let mut full_args = vec![device];
        full_args.extend(args);
        execute_command(&format!("mkfs.{}", fstype), &full_args, Some(120), None).await
    }

    /// Run mount
    pub async fn mount(device: &str, mountpoint: &str, fstype: &str, options: &[&str]) -> Result<CommandResult> {
        let mut args = vec!["-t", fstype];
        if !options.is_empty() {
            args.push("-o");
            args.push(&options.join(","));
        }
        args.push(device);
        args.push(mountpoint);
        execute_command("mount", &args, Some(30), None).await
    }

    /// Run umount
    pub async fn umount(mountpoint: &str, lazy: bool) -> Result<CommandResult> {
        let mut args = Vec::new();
        if lazy {
            args.push("-l");
        }
        args.push(mountpoint);
        execute_command("umount", &args, Some(30), None).await
    }

    /// Run xbps-install
    pub async fn xbps_install(root_dir: &std::path::Path, packages: &[String], args: &[&str]) -> Result<CommandResult> {
        let mut full_args = vec!["-S", "-y", "-r", &root_dir.to_string_lossy()];
        full_args.extend(args);
        full_args.extend(packages.iter().map(|s| s.as_str()));
        execute_in_chroot(root_dir, "xbps-install", &full_args, Some(300), None).await
    }

    /// Run xbps-query
    pub async fn xbps_query(root_dir: &std::path::Path, args: &[&str]) -> Result<CommandResult> {
        execute_in_chroot(root_dir, "xbps-query", args, Some(30), None).await
    }

    /// Run grub-install
    pub async fn grub_install(root_dir: &std::path::Path, args: &[&str]) -> Result<CommandResult> {
        execute_in_chroot(root_dir, "grub-install", args, Some(60), None).await
    }

    /// Run grub-mkconfig
    pub async fn grub_mkconfig(root_dir: &std::path::Path, output: &str) -> Result<CommandResult> {
        execute_in_chroot(root_dir, "grub-mkconfig", &["-o", output], Some(60), None).await
    }

    /// Run dracut
    pub async fn dracut(root_dir: &std::path::Path, args: &[&str]) -> Result<CommandResult> {
        execute_in_chroot(root_dir, "dracut", args, Some(120), None).await
    }

    /// Run hwclock
    pub async fn hwclock(args: &[&str]) -> Result<CommandResult> {
        execute_command("hwclock", args, Some(10), None).await
    }

    /// Run timedatectl
    pub async fn timedatectl(args: &[&str]) -> Result<CommandResult> {
        execute_command("timedatectl", args, Some(10), None).await
    }

    /// Run hostnamectl
    pub async fn hostnamectl(args: &[&str]) -> Result<CommandResult> {
        execute_command("hostnamectl", args, Some(10), None).await
    }

    /// Run localectl
    pub async fn localectl(args: &[&str]) -> Result<CommandResult> {
        execute_command("localectl", args, Some(10), None).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_execute_command() {
        let result = execute_command("echo", &["hello"], Some(5), None).await.unwrap();
        assert!(result.success);
        assert_eq!(result.stdout.trim(), "hello");
    }

    #[tokio::test]
    async fn test_command_builder() {
        let result = CommandBuilder::new("echo")
            .arg("hello")
            .arg("world")
            .execute()
            .await
            .unwrap();
        assert!(result.success);
        assert_eq!(result.stdout.trim(), "hello world");
    }
}