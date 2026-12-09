use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::{debug, info, warn};

use crate::service::Service;

pub struct RunitManager {
    sv_dir: PathBuf,
    run_dir: PathBuf,
}

impl RunitManager {
    pub fn new(sv_dir: PathBuf, run_dir: PathBuf) -> Self {
        Self { sv_dir, run_dir }
    }

    pub fn list_services(&self) -> Result<Vec<Service>> {
        let mut services = Vec::new();
        
        if !self.sv_dir.exists() {
            return Ok(services);
        }

        for entry in fs::read_dir(&self.sv_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    let service = self.get_service(name)?;
                    services.push(service);
                }
            }
        }

        services.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(services)
    }

    pub fn get_service(&self, name: &str) -> Result<Service> {
        let sv_path = self.sv_dir.join(name);
        let run_path = self.run_dir.join(name);
        
        let exists = sv_path.exists();
        let enabled = run_path.join("supervise").exists() || run_path.join("down").exists();
        let running = self.is_running(name)?;
        let pid = self.get_pid(name);
        let status = self.get_status(name)?;
        let log_status = self.get_log_status(name);

        Ok(Service {
            name: name.to_string(),
            exists,
            enabled,
            running,
            pid,
            status,
            log_status,
            description: self.get_description(&sv_path),
        })
    }

    fn is_running(&self, name: &str) -> Result<bool> {
        let supervise_dir = self.run_dir.join(name).join("supervise");
        if !supervise_dir.exists() {
            return Ok(false);
        }

        let status_file = supervise_dir.join("status");
        if !status_file.exists() {
            return Ok(false);
        }

        let status = fs::read(&status_file)?;
        Ok(!status.is_empty() && status[0] != 0)
    }

    fn get_pid(&self, name: &str) -> Option<u32> {
        let pid_file = self.run_dir.join(name).join("supervise").join("pid");
        if pid_file.exists() {
            if let Ok(content) = fs::read_to_string(&pid_file) {
                if let Ok(pid) = content.trim().parse::<u32>() {
                    return Some(pid);
                }
            }
        }
        None
    }

    fn get_status(&self, name: &str) -> Result<String> {
        let status_file = self.run_dir.join(name).join("supervise").join("status");
        if status_file.exists() {
            let status = fs::read(&status_file)?;
            if status.is_empty() {
                return Ok("down".to_string());
            }
            let state = status[0];
            match state {
                0 => Ok("down".to_string()),
                1 => Ok("run".to_string()),
                2 => Ok("finish".to_string()),
                _ => Ok(format!("unknown({})", state)),
            }
        } else {
            Ok("not supervised".to_string())
        }
    }

    fn get_log_status(&self, name: &str) -> Option<String> {
        let log_dir = self.run_dir.join(name).join("log").join("supervise");
        if log_dir.exists() {
            let status_file = log_dir.join("status");
            if status_file.exists() {
                if let Ok(status) = fs::read(&status_file) {
                    if status.is_empty() {
                        return Some("down".to_string());
                    }
                    let state = status[0];
                    return Some(match state {
                        0 => "down".to_string(),
                        1 => "run".to_string(),
                        2 => "finish".to_string(),
                        _ => format!("unknown({})", state),
                    });
                }
            }
        }
        None
    }

    fn get_description(&self, sv_path: &Path) -> Option<String> {
        let run_file = sv_path.join("run");
        if run_file.exists() {
            if let Ok(content) = fs::read_to_string(&run_file) {
                for line in content.lines() {
                    let line = line.trim();
                    if line.starts_with("#!") { continue; }
                    if line.starts_with("# ") {
                        return Some(line[2..].to_string());
                    }
                }
            }
        }
        None
    }

    pub fn start_service(&self, name: &str) -> Result<()> {
        let output = Command::new("sv")
            .args(["start", name])
            .output()
            .context("Failed to execute sv start")?;
        
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Failed to start service '{}': {}", name, err);
        }
        Ok(())
    }

    pub fn stop_service(&self, name: &str) -> Result<()> {
        let output = Command::new("sv")
            .args(["stop", name])
            .output()
            .context("Failed to execute sv stop")?;
        
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Failed to stop service '{}': {}", name, err);
        }
        Ok(())
    }

    pub fn restart_service(&self, name: &str) -> Result<()> {
        let output = Command::new("sv")
            .args(["restart", name])
            .output()
            .context("Failed to execute sv restart")?;
        
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Failed to restart service '{}': {}", name, err);
        }
        Ok(())
    }

    pub fn enable_service(&self, name: &str) -> Result<()> {
        let sv_path = self.sv_dir.join(name);
        if !sv_path.exists() {
            anyhow::bail!("Service '{}' does not exist", name);
        }

        let run_path = self.run_dir.join(name);
        if run_path.exists() {
            anyhow::bail!("Service '{}' is already enabled", name);
        }

        #[cfg(target_family = "unix")]
        std::os::unix::fs::symlink(&sv_path, &run_path)
            .context("Failed to create symlink")?;
        
        #[cfg(not(target_family = "unix"))]
        anyhow::bail!("Symlink creation not supported on this platform");

        // Start the service
        self.start_service(name)?;
        Ok(())
    }

    pub fn disable_service(&self, name: &str) -> Result<()> {
        let run_path = self.run_dir.join(name);
        if !run_path.exists() {
            anyhow::bail!("Service '{}' is not enabled", name);
        }

        // Stop the service first
        let _ = self.stop_service(name);

        fs::remove_dir_all(&run_path)
            .context("Failed to remove service directory")?;
        Ok(())
    }

    pub async fn show_logs(&self, name: &str, follow: bool, lines: usize) -> Result<()> {
        let log_dir = self.run_dir.join(name).join("log");
        let log_file = log_dir.join("current");
        
        if !log_file.exists() {
            anyhow::bail!("Log file not found for service '{}'", name);
        }

        if follow {
            let mut cmd = Command::new("tail");
            cmd.args(["-f", "-n", &lines.to_string(), log_file.to_str().unwrap()]);
            let mut child = cmd.spawn()?;
            child.wait()?;
        } else {
            let output = Command::new("tail")
                .args(["-n", &lines.to_string(), log_file.to_str().unwrap()])
                .output()?;
            print!("{}", String::from_utf8_lossy(&output.stdout));
        }
        Ok(())
    }

    pub fn get_service_log_path(&self, name: &str) -> Option<PathBuf> {
        let log_file = self.run_dir.join(name).join("log").join("current");
        if log_file.exists() {
            Some(log_file)
        } else {
            None
        }
    }
}