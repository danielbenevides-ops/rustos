use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::process::Command as TokioCommand;
use tracing::{info, warn};

#[cfg(target_family = "unix")]
use nix::mount::{mount, umount2, MntFlags, MsFlags};
#[cfg(target_family = "unix")]
use nix::sched::{clone, CloneFlags};
#[cfg(target_family = "unix")]
use nix::sys::signal::Signal;
#[cfg(target_family = "unix")]
use nix::unistd::{chdir, chroot, fork, getpid, ForkResult, Gid, Pid, Uid};
#[cfg(target_family = "unix")]
use std::fs;
#[cfg(target_family = "unix")]
use std::os::unix::process::CommandExt;

/// Chroot configuration (available on all platforms)
#[derive(Debug, Clone)]
pub struct ChrootConfig {
    pub build_dir: PathBuf,
    pub host_dir: PathBuf,
    pub repo_dir: PathBuf,
    pub target: Option<String>,
    pub arch: Option<String>,
    pub template: crate::template::Template,
}

/// Build chroot environment
pub struct Chroot {
    pub config: ChrootConfig,
    destdir: PathBuf,
    entered: bool,
    /// Extra environment variables applied on top of template.env in every
    /// run_command/run_script call (DESTDIR, FILESDIR, configure_args, ...).
    env: Vec<(String, String)>,
    /// Working directory for run_command/run_script calls. Defaults to
    /// build_dir; updated to the extracted source dir after source prep.
    workdir: PathBuf,
}

#[cfg(target_family = "unix")]
impl Chroot {
    /// Create a new chroot environment
    pub async fn new(config: ChrootConfig) -> Result<Self> {
        let destdir = config.build_dir.join("destdir");

        // Create directory structure
        fs::create_dir_all(&destdir)?;
        fs::create_dir_all(destdir.join("usr/bin"))?;
        fs::create_dir_all(destdir.join("usr/lib"))?;
        fs::create_dir_all(destdir.join("usr/include"))?;
        fs::create_dir_all(destdir.join("etc"))?;
        fs::create_dir_all(destdir.join("var"))?;
        fs::create_dir_all(destdir.join("tmp"))?;

        // Mount necessary filesystems
        Self::setup_mounts(&destdir)?;

        // Install base packages if needed
        Self::install_base_packages(&config).await?;

        let build_dir = config.build_dir.clone();
        Ok(Self {
            config,
            destdir,
            entered: false,
            env: Vec::new(),
            workdir: build_dir,
        })
    }

    /// Append an extra environment variable for subsequent run_command/run_script calls.
    pub fn set_env(&mut self, key: &str, value: &str) {
        self.env.push((key.to_string(), value.to_string()));
    }

    /// Set the working directory for run_command/run_script calls.
    pub fn set_workdir(&mut self, path: &Path) {
        self.workdir = path.to_path_buf();
    }

    /// Setup bind mounts for chroot
    fn setup_mounts(destdir: &Path) -> Result<()> {
        // Mount /proc
        let proc_path = destdir.join("proc");
        fs::create_dir_all(&proc_path)?;
        if let Err(e) = mount(
            Some("proc"),
            &proc_path,
            Some("proc"),
            MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC,
            None::<&str>,
        ) {
            eprintln!("Warning: Failed to mount proc: {}", e);
        }

        // Mount /sys
        let sys_path = destdir.join("sys");
        fs::create_dir_all(&sys_path)?;
        if let Err(e) = mount(
            Some("sysfs"),
            &sys_path,
            Some("sysfs"),
            MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC,
            None::<&str>,
        ) {
            eprintln!("Warning: Failed to mount sysfs: {}", e);
        }

        // Mount /dev
        let dev_path = destdir.join("dev");
        fs::create_dir_all(&dev_path)?;
        if let Err(e) = mount(
            Some("devtmpfs"),
            &dev_path,
            Some("devtmpfs"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC,
            None::<&str>,
        ) {
            eprintln!("Warning: Failed to mount devtmpfs: {}", e);
        }

        // Mount /dev/pts
        let pts_path = destdir.join("dev/pts");
        fs::create_dir_all(&pts_path)?;
        if let Err(e) = mount(
            Some("devpts"),
            &pts_path,
            Some("devpts"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC,
            None::<&str>,
        ) {
            eprintln!("Warning: Failed to mount devpts: {}", e);
        }

        // Mount /tmp
        let tmp_path = destdir.join("tmp");
        if let Err(e) = mount(
            Some("tmpfs"),
            &tmp_path,
            Some("tmpfs"),
            MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC,
            Some("mode=1777"),
        ) {
            eprintln!("Warning: Failed to mount tmpfs: {}", e);
        }

        Ok(())
    }

    /// Cleanup mounts
    fn cleanup_mounts(destdir: &Path) -> Result<()> {
        let mounts = ["proc", "sys", "dev/pts", "dev", "tmp"];
        for mount_point in mounts {
            let path = destdir.join(mount_point);
            if path.exists() {
                umount2(&path, MntFlags::MNT_DETACH).ok();
            }
        }
        Ok(())
    }

    /// Install base packages into chroot
    async fn install_base_packages(config: &ChrootConfig) -> Result<()> {
        let destdir = config.build_dir.join("destdir");
        let repo_dir = &config.repo_dir;

        // Check if base is already installed
        if destdir.join("usr/bin/sh").exists() {
            return Ok(());
        }

        info!("Installing base packages into chroot");

        // Use xbps-install to install base system
        let mut cmd = TokioCommand::new("xbps-install");
        cmd.args([
            "-r",
            destdir.to_str().unwrap(),
            "-R",
            repo_dir.to_str().unwrap(),
            "-y", // assume yes
            "base-system",
        ]);

        let output = cmd.output().await?;
        if !output.status.success() {
            warn!(
                "xbps-install failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            // Try without base-system, just essential packages
            let mut cmd = TokioCommand::new("xbps-install");
            cmd.args([
                "-r",
                destdir.to_str().unwrap(),
                "-R",
                repo_dir.to_str().unwrap(),
                "-y",
                "bash",
                "coreutils",
                "findutils",
                "grep",
                "sed",
                "gawk",
                "xbps",
                "ca-certificates",
            ]);
            let output = cmd.output().await?;
            if !output.status.success() {
                anyhow::bail!(
                    "Failed to install base packages: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
        }

        Ok(())
    }

    /// Run a command inside the chroot
    pub async fn run_command(&self, program: &str, args: &[&str]) -> Result<()> {
        let mut cmd = TokioCommand::new("xbps-uunshare");
        cmd.args([
            "-r",
            self.destdir.to_str().unwrap(),
            "-b",
            self.config.host_dir.to_str().unwrap(),
            "-b",
            self.config.repo_dir.to_str().unwrap(),
            "-b",
            self.config.build_dir.to_str().unwrap(),
            "--",
            program,
        ]);
        cmd.args(args);
        cmd.current_dir(&self.workdir);

        // Set environment variables
        cmd.env("HOME", "/root");
        cmd.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        cmd.env("TERM", "dumb");
        cmd.env(
            "MAKEFLAGS",
            format!(
                "-j{}",
                self.config
                    .template
                    .env
                    .get("MAKEFLAGS")
                    .map(|s| s.as_str())
                    .unwrap_or("4")
            ),
        );

        if let Some(ref target) = self.config.target {
            cmd.env("CHOST", target);
            cmd.env("CBUILD", target);
        }

        // Add template env vars
        for (k, v) in &self.config.template.env {
            cmd.env(k, v);
        }
        // Extra env injected by the builder (DESTDIR, FILESDIR, configure_args, ...).
        for (k, v) in &self.env {
            cmd.env(k, v);
        }

        let output = cmd.output().await?;
        if !output.status.success() {
            anyhow::bail!(
                "Command failed: {} {}\nstdout: {}\nstderr: {}",
                program,
                args.join(" "),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }

        Ok(())
    }

    /// Run a shell script inside the chroot
    pub async fn run_script(&self, script: &str) -> Result<()> {
        let mut cmd = TokioCommand::new("xbps-uunshare");
        cmd.args([
            "-r",
            self.destdir.to_str().unwrap(),
            "-b",
            self.config.host_dir.to_str().unwrap(),
            "-b",
            self.config.repo_dir.to_str().unwrap(),
            "-b",
            self.config.build_dir.to_str().unwrap(),
            "--",
            "sh",
            "-c",
            script,
        ]);
        cmd.current_dir(&self.workdir);

        cmd.env("HOME", "/root");
        cmd.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        cmd.env("TERM", "dumb");

        if let Some(ref target) = self.config.target {
            cmd.env("CHOST", target);
            cmd.env("CBUILD", target);
        }

        for (k, v) in &self.config.template.env {
            cmd.env(k, v);
        }

        let output = cmd.output().await?;
        if !output.status.success() {
            anyhow::bail!(
                "Script failed:\nstdout: {}\nstderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }

        Ok(())
    }

    /// Run a shell command string
    pub async fn run_shell(&self, command: &str) -> Result<()> {
        self.run_script(command).await
    }

    /// Enter the chroot interactively
    pub async fn enter(&mut self) -> Result<()> {
        if self.entered {
            return Ok(());
        }

        // This would require interactive terminal handling
        // For now, just run a shell
        self.run_script("exec bash").await?;
        self.entered = true;
        Ok(())
    }

    /// Get the destdir path
    pub fn destdir(&self) -> &Path {
        &self.destdir
    }

    /// Get the build directory
    pub fn build_dir(&self) -> &Path {
        &self.config.build_dir
    }
}

#[cfg(target_family = "unix")]
impl Drop for Chroot {
    fn drop(&mut self) {
        Self::cleanup_mounts(&self.destdir).ok();
    }
}

/// Alternative chroot implementation using Linux namespaces directly
#[cfg(target_family = "unix")]
pub struct NamespaceChroot {
    config: ChrootConfig,
    pid: Option<Pid>,
}

#[cfg(target_family = "unix")]
impl NamespaceChroot {
    pub fn new(config: ChrootConfig) -> Self {
        Self { config, pid: None }
    }

    /// Enter namespace and chroot
    pub fn enter(&mut self) -> Result<()> {
        // Create new namespaces
        let flags = CloneFlags::CLONE_NEWNS
            | CloneFlags::CLONE_NEWUTS
            | CloneFlags::CLONE_NEWIPC
            | CloneFlags::CLONE_NEWPID
            | CloneFlags::CLONE_NEWNET;

        match unsafe { fork()? } {
            ForkResult::Parent { child } => {
                self.pid = Some(child);
                // Wait for child
                nix::sys::wait::waitpid(child, None)?;
                Ok(())
            }
            ForkResult::Child => {
                // In child process
                // Unshare namespaces
                nix::sched::unshare(flags)?;

                // Mount proc
                fs::create_dir_all("/proc")?;
                mount(
                    Some("proc"),
                    "/proc",
                    Some("proc"),
                    MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC,
                    None::<&str>,
                )?;

                // Chroot
                chroot(self.config.build_dir.join("destdir").as_os_str())?;
                chdir("/")?;

                // Drop privileges if needed
                // setuid/setgid would go here

                // Execute shell
                let err = Command::new("bash")
                    .env("HOME", "/root")
                    .env("PATH", "/usr/bin:/bin")
                    .exec();

                // If exec fails
                eprintln!("Failed to exec bash: {}", err);
                std::process::exit(1);
            }
        }
    }
}

/// Cross-compilation support
pub struct CrossCompiler {
    target: String,
    sysroot: PathBuf,
}

impl CrossCompiler {
    pub fn new(target: String, sysroot: PathBuf) -> Self {
        Self { target, sysroot }
    }

    pub fn cc(&self) -> String {
        format!("{}-gcc", self.target)
    }

    pub fn cxx(&self) -> String {
        format!("{}-g++", self.target)
    }

    pub fn ar(&self) -> String {
        format!("{}-ar", self.target)
    }

    pub fn ranlib(&self) -> String {
        format!("{}-ranlib", self.target)
    }

    pub fn strip(&self) -> String {
        format!("{}-strip", self.target)
    }

    pub fn pkg_config(&self) -> String {
        format!("{}-pkg-config", self.target)
    }

    pub fn env_vars(&self) -> Vec<(String, String)> {
        vec![
            ("CC".to_string(), self.cc()),
            ("CXX".to_string(), self.cxx()),
            ("AR".to_string(), self.ar()),
            ("RANLIB".to_string(), self.ranlib()),
            ("STRIP".to_string(), self.strip()),
            ("PKG_CONFIG".to_string(), self.pkg_config()),
            (
                "PKG_CONFIG_SYSROOT_DIR".to_string(),
                self.sysroot.to_string_lossy().to_string(),
            ),
            (
                "PKG_CONFIG_LIBDIR".to_string(),
                self.sysroot
                    .join("usr/lib/pkgconfig")
                    .to_string_lossy()
                    .to_string(),
            ),
            ("CHOST".to_string(), self.target.clone()),
            ("CBUILD".to_string(), self.target.clone()),
        ]
    }
}

// Stub implementation for non-Unix platforms
#[cfg(not(target_family = "unix"))]
impl Chroot {
    pub async fn new(_config: ChrootConfig) -> Result<Self> {
        anyhow::bail!("Chroot is only supported on Unix-like systems");
    }

    pub async fn run_command(&self, _program: &str, _args: &[&str]) -> Result<()> {
        anyhow::bail!("Chroot is only supported on Unix-like systems");
    }

    pub async fn run_script(&self, _script: &str) -> Result<()> {
        anyhow::bail!("Chroot is only supported on Unix-like systems");
    }

    pub async fn run_shell(&self, _command: &str) -> Result<()> {
        anyhow::bail!("Chroot is only supported on Unix-like systems");
    }

    pub async fn enter(&mut self) -> Result<()> {
        anyhow::bail!("Chroot is only supported on Unix-like systems");
    }

    pub fn set_env(&mut self, _key: &str, _value: &str) {}

    pub fn set_workdir(&mut self, _path: &Path) {}

    pub fn destdir(&self) -> &Path {
        &self.destdir
    }

    pub fn build_dir(&self) -> &Path {
        &self.config.build_dir
    }
} // force cache clear 12/09/2026 10:56:54
