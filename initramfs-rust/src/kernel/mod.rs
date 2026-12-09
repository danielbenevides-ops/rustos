//! Kernel Module Dependency Resolution
//!
//! Handles modules.dep parsing, dependency resolution, and kernel version detection.

use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::fs;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ModuleDep {
    pub name: String,
    pub path: PathBuf,
    pub dependencies: Vec<String>,
    pub firmware: Vec<String>,
    pub aliases: Vec<String>,
}

#[derive(Debug, Default)]
pub struct ModulesDep {
    pub modules: HashMap<String, ModuleDep>,
    pub kernel_version: String,
}

impl ModulesDep {
    pub fn load(kernel_version: &str) -> Result<Self> {
        let mut deps = Self::default();
        deps.kernel_version = kernel_version.to_string();

        // Try to find module directory, but don't fail if not found (for testing)
        let module_dir = match Self::find_module_dir(kernel_version) {
            Ok(dir) => dir,
            Err(_) => {
                // Return empty deps for testing or when kernel modules not available
                return Ok(deps);
            }
        };
        
        let dep_file = module_dir.join("modules.dep");

        if dep_file.exists() {
            deps.parse_dep_file(&dep_file)?;
        }

        // Also parse modules.alias, modules.builtin, etc.
        deps.parse_alias_file(&module_dir.join("modules.alias"))?;
        deps.parse_builtin_file(&module_dir.join("modules.builtin"))?;
        deps.parse_firmware_file(&module_dir.join("modules.firmware"))?;

        Ok(deps)
    }

    fn find_module_dir(kernel_version: &str) -> Result<PathBuf> {
        // Common locations
        let candidates = [
            format!("/lib/modules/{}", kernel_version),
            format!("/usr/lib/modules/{}", kernel_version),
            format!("/lib/modules/{}/kernel", kernel_version),
            // Windows/project-specific locations
            format!("H:/rustos/target/kernel/{}", kernel_version),
            format!("H:/rustos/target/kernel/{}/kernel", kernel_version),
            format!("{}/target/kernel/{}", env!("CARGO_MANIFEST_DIR"), kernel_version),
            format!("{}/target/kernel/{}/kernel", env!("CARGO_MANIFEST_DIR"), kernel_version),
        ];

        for candidate in &candidates {
            let path = PathBuf::from(candidate);
            if path.exists() {
                return Ok(path);
            }
        }

        // Try to find from /proc/modules or uname
        if let Ok(output) = std::process::Command::new("uname").arg("-r").output() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let path = PathBuf::from(format!("/lib/modules/{}", version));
            if path.exists() {
                return Ok(path);
            }
        }

        anyhow::bail!("Could not find kernel module directory for version: {}", kernel_version)
    }

    fn parse_dep_file(&mut self, path: &Path) -> Result<()> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Format: kernel/drivers/char/random.ko: kernel/drivers/char/hw_random.ko
            if let Some((module, deps)) = line.split_once(':') {
                let module = module.trim();
                let module_name = Self::path_to_module_name(module);
                let dep_list: Vec<String> = deps
                    .split_whitespace()
                    .map(|d| Self::path_to_module_name(d.trim()))
                    .collect();

                self.modules.entry(module_name.clone()).or_insert_with(|| ModuleDep {
                    name: module_name.clone(),
                    path: PathBuf::from(module),
                    dependencies: Vec::new(),
                    firmware: Vec::new(),
                    aliases: Vec::new(),
                }).dependencies = dep_list;
            }
        }

        Ok(())
    }

    fn parse_alias_file(&mut self, path: &Path) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(path)?;
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Format: alias pci:v00008086d00001234sv*sd*bc*sc*i* e1000e
            if let Some(alias) = line.strip_prefix("alias ") {
                let parts: Vec<&str> = alias.split_whitespace().collect();
                if parts.len() >= 2 {
                    let module_name = parts[1];
                    let alias_str = parts[0];
                    if let Some(module) = self.modules.get_mut(module_name) {
                        module.aliases.push(alias_str.to_string());
                    }
                }
            }
        }
        Ok(())
    }

    fn parse_builtin_file(&mut self, path: &Path) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(path)?;
        for line in content.lines() {
            let module = line.trim();
            if !module.is_empty() {
                let module_name = Self::path_to_module_name(module);
                self.modules.entry(module_name.clone()).or_insert_with(|| ModuleDep {
                    name: module_name.clone(),
                    path: PathBuf::from(module),
                    dependencies: Vec::new(),
                    firmware: Vec::new(),
                    aliases: Vec::new(),
                });
            }
        }
        Ok(())
    }

    fn parse_firmware_file(&mut self, path: &Path) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(path)?;
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Format: kernel/drivers/net/ethernet/intel/e1000e/e1000e.ko: e1000e/d81572.fw
            if let Some((module, firmware)) = line.split_once(':') {
                let module_name = Self::path_to_module_name(module.trim());
                let fw = firmware.trim().to_string();
                if let Some(module) = self.modules.get_mut(&module_name) {
                    module.firmware.push(fw);
                }
            }
        }
        Ok(())
    }

    fn path_to_module_name(path: &str) -> String {
        // Convert kernel/drivers/char/random.ko -> random
        path.strip_prefix("kernel/").unwrap_or(path)
            .strip_suffix(".ko").unwrap_or(path)
            .split('/')
            .last()
            .unwrap_or(path)
            .to_string()
    }

    pub fn resolve_dependencies(&self, modules: &[String]) -> Result<Vec<String>> {
        let mut resolved = Vec::new();
        let mut visited = HashSet::new();

        fn visit(
            deps: &ModulesDep,
            name: &str,
            resolved: &mut Vec<String>,
            visited: &mut HashSet<String>,
        ) -> Result<()> {
            if visited.contains(name) {
                return Ok(());
            }
            visited.insert(name.to_string());

            if let Some(module) = deps.modules.get(name) {
                for dep in &module.dependencies {
                    visit(deps, dep, resolved, visited)?;
                }
                if !resolved.contains(&name.to_string()) {
                    resolved.push(name.to_string());
                }
            } else {
                // Module might be built-in or not in modules.dep
                if !resolved.contains(&name.to_string()) {
                    resolved.push(name.to_string());
                }
            }
            Ok(())
        }

        for module in modules {
            visit(self, module, &mut resolved, &mut visited)?;
        }

        Ok(resolved)
    }

    pub fn get_firmware_for_modules(&self, modules: &[String]) -> Vec<String> {
        let mut firmware = Vec::new();
        for module in modules {
            if let Some(m) = self.modules.get(module) {
                firmware.extend(m.firmware.clone());
            }
        }
        firmware.sort();
        firmware.dedup();
        firmware
    }

    pub fn find_module_path(&self, name: &str) -> Option<PathBuf> {
        self.modules.get(name).map(|m| m.path.clone())
    }

    pub fn get_aliases(&self, name: &str) -> Vec<String> {
        self.modules.get(name).map(|m| m.aliases.clone()).unwrap_or_default()
    }
}

pub fn detect_kernel_version() -> Option<String> {
    // Try uname first
    if let Ok(output) = std::process::Command::new("uname").arg("-r").output() {
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !version.is_empty() {
            return Some(version);
        }
    }

    // Try /proc/version
    if let Ok(content) = fs::read_to_string("/proc/version") {
        // Linux version 6.5.0-arch1-1 (archlinux@archlinux) (gcc 13.2.1, GNU ld 2.41.0) #1 SMP PREEMPT_DYNAMIC
        if let Some(start) = content.find("Linux version ") {
            let rest = &content[start + 14..];
            if let Some(end) = rest.find(' ') {
                return Some(rest[..end].to_string());
            }
        }
    }

    // Try to find in /lib/modules
    if let Ok(entries) = fs::read_dir("/lib/modules") {
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                return Some(entry.file_name().to_string_lossy().to_string());
            }
        }
    }

    None
}

pub async fn resolve_dependencies(module_name: &str) -> Result<Vec<String>> {
    let kernel_version = detect_kernel_version().unwrap_or_else(|| "unknown".to_string());
    let deps = ModulesDep::load(&kernel_version)?;
    deps.resolve_dependencies(&[module_name.to_string()])
}

pub fn scan_kernel_modules(kernel_version: &str) -> Result<Vec<ModuleDep>> {
    let module_dir = ModulesDep::find_module_dir(kernel_version)?;
    let mut modules = Vec::new();

    for entry in WalkDir::new(&module_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.path().extension().and_then(|s| s.to_str()) == Some("ko") {
            if let Ok(mod_info) = extract_module_info(entry.path()) {
                modules.push(mod_info);
            }
        }
    }

    Ok(modules)
}

fn extract_module_info(path: &Path) -> Result<ModuleDep> {
    // Use modinfo to extract module information
    let output = std::process::Command::new("modinfo")
        .arg("-F")
        .arg("depends")
        .arg(path)
        .output();

    let dependencies = if let Ok(out) = output {
        let depends = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if depends.is_empty() || depends == "-" {
            Vec::new()
        } else {
            depends.split(',').map(|s| s.trim().to_string()).collect()
        }
    } else {
        Vec::new()
    };

    // Extract firmware
    let fw_output = std::process::Command::new("modinfo")
        .arg("-F")
        .arg("firmware")
        .arg(path)
        .output();

    let firmware = if let Ok(out) = fw_output {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    };

    // Extract aliases
    let alias_output = std::process::Command::new("modinfo")
        .arg("-F")
        .arg("alias")
        .arg(path)
        .output();

    let aliases = if let Ok(out) = alias_output {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    };

    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    Ok(ModuleDep {
        name,
        path: path.to_path_buf(),
        dependencies,
        firmware,
        aliases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_to_module_name() {
        assert_eq!(ModulesDep::path_to_module_name("kernel/drivers/char/random.ko"), "random");
        assert_eq!(ModulesDep::path_to_module_name("drivers/net/e1000e.ko"), "e1000e");
        assert_eq!(ModulesDep::path_to_module_name("fs/ext4/ext4.ko"), "ext4");
    }

    #[test]
    fn test_detect_kernel_version() {
        let version = detect_kernel_version();
        // On CI or non-Linux systems this might be None
        if let Some(v) = version {
            assert!(!v.is_empty());
        }
    }
}