//! Hook System
//!
//! Provides pre-mount, mount, and cleanup hooks for initramfs customization

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HookPoint {
    PreMount,
    Mount,
    Cleanup,
    Custom(String),
}

impl HookPoint {
    pub fn as_str(&self) -> &str {
        match self {
            HookPoint::PreMount => "pre-mount",
            HookPoint::Mount => "mount",
            HookPoint::Cleanup => "cleanup",
            HookPoint::Custom(s) => s,
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "pre-mount" => HookPoint::PreMount,
            "mount" => HookPoint::Mount,
            "cleanup" => HookPoint::Cleanup,
            _ => HookPoint::Custom(s.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hook {
    pub name: String,
    pub point: HookPoint,
    pub command: String,
    pub args: Vec<String>,
    pub environment: HashMap<String, String>,
    pub timeout: Option<u64>, // seconds
    pub required: bool,
    pub run_once: bool,
    pub description: String,
}

impl Hook {
    pub fn new(name: &str, point: HookPoint, command: &str) -> Self {
        Self {
            name: name.to_string(),
            point,
            command: command.to_string(),
            args: Vec::new(),
            environment: HashMap::new(),
            timeout: Some(30),
            required: true,
            run_once: true,
            description: String::new(),
        }
    }

    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    pub fn with_env(mut self, key: &str, value: &str) -> Self {
        self.environment.insert(key.to_string(), value.to_string());
        self
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout = Some(seconds);
        self
    }

    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    pub fn persistent(mut self) -> Self {
        self.run_once = false;
        self
    }

    pub fn with_description(mut self, desc: &str) -> Self {
        self.description = desc.to_string();
        self
    }
}

pub struct HookManager {
    hooks: HashMap<HookPoint, Vec<Hook>>,
    executed: HashMap<String, bool>,
}

impl HookManager {
    pub fn new() -> Self {
        Self {
            hooks: HashMap::new(),
            executed: HashMap::new(),
        }
    }

    pub fn add_hook(&mut self, hook: Hook) {
        self.hooks.entry(hook.point.clone()).or_default().push(hook);
    }

    pub fn add_hooks(&mut self, hooks: Vec<Hook>) {
        for hook in hooks {
            self.add_hook(hook);
        }
    }

    pub fn execute_hooks(&mut self, point: HookPoint, context: &HookContext) -> Result<()> {
        let hooks = self.hooks.get(&point).cloned().unwrap_or_default();
        
        for hook in hooks {
            if hook.run_once && self.executed.get(&hook.name).copied().unwrap_or(false) {
                continue;
            }

            tracing::info!("Executing hook: {} ({})", hook.name, hook.point.as_str());
            
            let result = self.execute_hook(&hook, context);
            
            match result {
                Ok(_) => {
                    self.executed.insert(hook.name.clone(), true);
                    tracing::debug!("Hook {} completed successfully", hook.name);
                }
                Err(e) => {
                    if hook.required {
                        return Err(e).context(format!("Required hook {} failed", hook.name));
                    } else {
                        tracing::warn!("Optional hook {} failed: {}", hook.name, e);
                    }
                }
            }
        }

        Ok(())
    }

    fn execute_hook(&self, hook: &Hook, context: &HookContext) -> Result<()> {
        let mut cmd = Command::new(&hook.command);
        cmd.args(&hook.args);
        
        // Set environment variables
        for (key, value) in &hook.environment {
            cmd.env(key, value);
        }

        // Pass context as environment variables
        cmd.env("INITRAMFS_HOOK_NAME", &hook.name);
        cmd.env("INITRAMFS_HOOK_POINT", hook.point.as_str());
        cmd.env("INITRAMFS_ROOT", &context.root_dir);
        cmd.env("INITRAMFS_KERNEL_VERSION", &context.kernel_version);
        
        if let Some(cmdline) = &context.kernel_cmdline {
            cmd.env("INITRAMFS_KERNEL_CMDLINE", cmdline);
        }

        // Set timeout (unused in current implementation)
        let _timeout = hook.timeout.unwrap_or(30);
        
        // Execute with timeout
        let output = std::thread::spawn(move || cmd.output());
        
        let result = match output.join() {
            Ok(Ok(output)) => {
                if output.status.success() {
                    Ok(())
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    anyhow::bail!("Hook exited with status {}: {}", output.status, stderr);
                }
            }
            Ok(Err(e)) => Err(e.into()),
            Err(_) => anyhow::bail!("Hook execution panicked"),
        };

        // Check timeout (simplified - in production use proper timeout handling)
        // For now we rely on the hook command itself to handle timeouts

        result
    }

    pub fn get_hooks(&self, point: HookPoint) -> Vec<&Hook> {
        self.hooks.get(&point).map(|v| v.iter().collect()).unwrap_or_default()
    }

    pub fn list_all_hooks(&self) -> Vec<&Hook> {
        self.hooks.values().flatten().collect()
    }
}

/// Command that does nothing and exits successfully on the host under test.
/// Used by tests so required hooks do not depend on Unix utilities like `true`
/// being available on Windows.
pub fn noop_command() -> (&'static str, Vec<&'static str>) {
    if cfg!(windows) {
        ("cmd", vec!["/C", "exit", "0"])
    } else {
        ("true", Vec::new())
    }
}

impl Default for HookManager {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct HookContext {
    pub root_dir: String,
    pub kernel_version: String,
    pub kernel_cmdline: Option<String>,
    pub modules: Vec<String>,
    pub firmware: Vec<String>,
}

impl HookContext {
    pub fn new(root_dir: &Path, kernel_version: &str) -> Self {
        Self {
            root_dir: root_dir.to_string_lossy().to_string(),
            kernel_version: kernel_version.to_string(),
            kernel_cmdline: None,
            modules: Vec::new(),
            firmware: Vec::new(),
        }
    }

    pub fn with_cmdline(mut self, cmdline: &str) -> Self {
        self.kernel_cmdline = Some(cmdline.to_string());
        self
    }

    pub fn with_modules(mut self, modules: Vec<String>) -> Self {
        self.modules = modules;
        self
    }

    pub fn with_firmware(mut self, firmware: Vec<String>) -> Self {
        self.firmware = firmware;
        self
    }
}

// Built-in hooks
pub mod builtin {
    use super::*;

    pub fn get_default_hooks() -> Vec<Hook> {
        vec![
            // Pre-mount hooks
            Hook::new("load-modules", HookPoint::PreMount, "modprobe")
                .with_args(vec!["-a".to_string()])
                .with_description("Load kernel modules from modules-load.d")
                .optional(),

            Hook::new("udev-trigger", HookPoint::PreMount, "udevadm")
                .with_args(vec!["trigger".to_string(), "--action=add".to_string()])
                .with_description("Trigger udev for device detection"),

            Hook::new("udev-settle", HookPoint::PreMount, "udevadm")
                .with_args(vec!["settle".to_string()])
                .with_description("Wait for udev to settle")
                .with_timeout(10),

            Hook::new("mdadm-assemble", HookPoint::PreMount, "mdadm")
                .with_args(vec!["--assemble".to_string(), "--scan".to_string()])
                .with_description("Assemble RAID arrays")
                .optional(),

            Hook::new("lvm-vgscan", HookPoint::PreMount, "vgscan")
                .with_description("Scan for LVM volume groups")
                .optional(),

            Hook::new("lvm-vgchange", HookPoint::PreMount, "vgchange")
                .with_args(vec!["-ay".to_string()])
                .with_description("Activate LVM volume groups")
                .optional(),

            Hook::new("cryptsetup-luks", HookPoint::PreMount, "cryptsetup")
                .with_args(vec!["luksOpen".to_string()])
                .with_description("Open LUKS encrypted devices")
                .optional(),

            // Mount hooks
            Hook::new("mount-root", HookPoint::Mount, "mount")
                .with_args(vec!["/sysroot".to_string()])
                .with_description("Mount root filesystem"),

            Hook::new("mount-sys", HookPoint::Mount, "mount")
                .with_args(vec!["-t".to_string(), "sysfs".to_string(), "sysfs".to_string(), "/sysroot/sys".to_string()])
                .with_description("Mount sysfs"),

            Hook::new("mount-proc", HookPoint::Mount, "mount")
                .with_args(vec!["-t".to_string(), "proc".to_string(), "proc".to_string(), "/sysroot/proc".to_string()])
                .with_description("Mount procfs"),

            Hook::new("mount-dev", HookPoint::Mount, "mount")
                .with_args(vec!["-t".to_string(), "devtmpfs".to_string(), "devtmpfs".to_string(), "/sysroot/dev".to_string()])
                .with_description("Mount devtmpfs"),

            Hook::new("mount-run", HookPoint::Mount, "mount")
                .with_args(vec!["-t".to_string(), "tmpfs".to_string(), "tmpfs".to_string(), "/sysroot/run".to_string()])
                .with_description("Mount run tmpfs"),

            // Cleanup hooks
            Hook::new("cleanup-udev", HookPoint::Cleanup, "udevadm")
                .with_args(vec!["control".to_string(), "--exit".to_string()])
                .with_description("Stop udev daemon"),

            Hook::new("cleanup-mdadm", HookPoint::Cleanup, "mdadm")
                .with_args(vec!["--stop".to_string(), "--scan".to_string()])
                .with_description("Stop RAID arrays")
                .optional(),

            Hook::new("cleanup-lvm", HookPoint::Cleanup, "vgchange")
                .with_args(vec!["-an".to_string()])
                .with_description("Deactivate LVM volume groups")
                .optional(),

            Hook::new("cleanup-crypt", HookPoint::Cleanup, "cryptsetup")
                .with_args(vec!["luksClose".to_string()])
                .with_description("Close LUKS devices")
                .optional(),

            Hook::new("unmount-all", HookPoint::Cleanup, "umount")
                .with_args(vec!["-a".to_string(), "-r".to_string()])
                .with_description("Unmount all filesystems read-only"),
        ]
    }

    pub fn get_minimal_hooks() -> Vec<Hook> {
        vec![
            Hook::new("mount-root", HookPoint::Mount, "mount")
                .with_args(vec!["/sysroot".to_string()])
                .with_description("Mount root filesystem"),
        ]
    }
}

// Hook script generator for embedding in initramfs
pub struct HookScriptGenerator {
    hooks: Vec<Hook>,
}

impl HookScriptGenerator {
    pub fn new(hooks: Vec<Hook>) -> Self {
        Self { hooks }
    }

    pub fn generate_init_script(&self) -> String {
        let mut script = String::new();
        
        script.push_str("#!/bin/sh\n");
        script.push_str("# Auto-generated init script with hooks\n\n");
        
        script.push_str("run_hooks() {\n");
        script.push_str("    local point=\"$1\"\n");
        script.push_str("    shift\n");
        script.push_str("    for hook in /etc/initramfs/hooks/${point}/*.sh; do\n");
        script.push_str("        [ -x \"$hook\" ] || continue\n");
        script.push_str("        echo \"Running hook: $hook\"\n");
        script.push_str("        \"$hook\" \"$@\" || {\n");
        script.push_str("            echo \"Hook $hook failed\"\n");
        script.push_str("            return 1\n");
        script.push_str("        }\n");
        script.push_str("    done\n");
        script.push_str("}\n\n");

        // Group hooks by point
        let mut by_point: HashMap<HookPoint, Vec<&Hook>> = HashMap::new();
        for hook in &self.hooks {
            by_point.entry(hook.point.clone()).or_default().push(hook);
        }

        for (point, hooks) in by_point {
            script.push_str(&format!("# {} hooks\n", point.as_str()));
            for hook in hooks {
                script.push_str(&format!(
                    "{} {}\n",
                    hook.command,
                    hook.args.join(" ")
                ));
            }
            script.push_str("\n");
        }

        script
    }

    pub fn generate_hook_scripts(&self, output_dir: &Path) -> Result<()> {
        let mut by_point: HashMap<HookPoint, Vec<&Hook>> = HashMap::new();
        for hook in &self.hooks {
            by_point.entry(hook.point.clone()).or_default().push(hook);
        }

        for (point, hooks) in by_point {
            let point_dir = output_dir.join("etc/initramfs/hooks").join(point.as_str());
            std::fs::create_dir_all(&point_dir)?;

            for hook in hooks {
                let script_path = point_dir.join(format!("{}.sh", hook.name));
                let mut script = String::new();
                
                script.push_str("#!/bin/sh\n");
                script.push_str(&format!("# Hook: {}\n", hook.name));
                script.push_str(&format!("# Point: {}\n", hook.point.as_str()));
                if !hook.description.is_empty() {
                    script.push_str(&format!("# Description: {}\n", hook.description));
                }
                script.push_str("\n");

                // Export environment
                for (key, value) in &hook.environment {
                    script.push_str(&format!("export {}={}\n", key, value));
                }

                script.push_str(&format!(
                    "exec {} {}\n",
                    hook.command,
                    hook.args.join(" ")
                ));

                std::fs::write(&script_path, script)?;
                
                // Make executable
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = std::fs::metadata(&script_path)?.permissions();
                    perms.set_mode(0o755);
                    std::fs::set_permissions(&script_path, perms)?;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hook_creation() {
        let hook = Hook::new("test-hook", HookPoint::PreMount, "echo")
            .with_args(vec!["hello".to_string()])
            .with_env("TEST", "value")
            .with_timeout(10)
            .optional()
            .with_description("Test hook");

        assert_eq!(hook.name, "test-hook");
        assert_eq!(hook.point, HookPoint::PreMount);
        assert_eq!(hook.command, "echo");
        assert_eq!(hook.args, vec!["hello"]);
        assert_eq!(hook.environment.get("TEST"), Some(&"value".to_string()));
        assert_eq!(hook.timeout, Some(10));
        assert!(!hook.required);
        assert_eq!(hook.description, "Test hook");
    }

    #[test]
    fn test_hook_manager() {
        let mut manager = HookManager::new();
        let (command, args) = noop_command();
        manager.add_hook(Hook::new("hook1", HookPoint::PreMount, command)
            .with_args(args.iter().map(|arg| arg.to_string()).collect()));
        manager.add_hook(Hook::new("hook2", HookPoint::Mount, command)
            .with_args(args.iter().map(|arg| arg.to_string()).collect()));

        let context = HookContext::new(Path::new("/tmp"), "6.5.0");
        manager.execute_hooks(HookPoint::PreMount, &context).unwrap();
        manager.execute_hooks(HookPoint::Mount, &context).unwrap();
    }

    #[test]
    fn test_builtin_hooks() {
        let hooks = builtin::get_default_hooks();
        assert!(!hooks.is_empty());
        
        let pre_mount: Vec<_> = hooks.iter().filter(|h| h.point == HookPoint::PreMount).collect();
        let mount: Vec<_> = hooks.iter().filter(|h| h.point == HookPoint::Mount).collect();
        let cleanup: Vec<_> = hooks.iter().filter(|h| h.point == HookPoint::Cleanup).collect();
        
        assert!(!pre_mount.is_empty());
        assert!(!mount.is_empty());
        assert!(!cleanup.is_empty());
    }
}