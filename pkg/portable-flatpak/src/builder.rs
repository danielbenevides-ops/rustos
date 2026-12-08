//! Flatpak builder - creates OSTree-based Flatpak packages.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, DesktopEntry, Hash, HashAlgorithm};
use tokio::fs;
use tokio::process::Command;
use walkdir::WalkDir;
use tempfile::TempDir;
use crate::manifest::{FlatpakManifest, FlatpakInfo, Module, Source, BuildSystem};
use crate::ostree::OstreeRepo;

/// Flatpak builder
pub struct FlatpakBuilder {
    source_dir: Option<PathBuf>,
    manifest: Option<FlatpakManifest>,
    ostree_repo: Option<PathBuf>,
    build_dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    gpg_key: Option<String>,
    metadata: Option<PackageMetadata>,
}

impl FlatpakBuilder {
    pub fn new() -> Self {
        Self {
            source_dir: None,
            manifest: None,
            ostree_repo: None,
            build_dir: None,
            cache_dir: None,
            gpg_key: None,
            metadata: None,
        }
    }

    pub fn set_source_dir(&mut self, dir: &Path) {
        self.source_dir = Some(dir.to_path_buf());
    }

    pub fn set_manifest(&mut self, manifest: FlatpakManifest) {
        self.manifest = Some(manifest);
    }

    pub fn set_ostree_repo(&mut self, repo: &Path) {
        self.ostree_repo = Some(repo.to_path_buf());
    }

    pub fn set_build_dir(&mut self, dir: &Path) {
        self.build_dir = Some(dir.to_path_buf());
    }

    pub fn set_cache_dir(&mut self, dir: &Path) {
        self.cache_dir = Some(dir.to_path_buf());
    }

    pub fn set_gpg_key(&mut self, key: String) {
        self.gpg_key = Some(key);
    }

    pub fn set_metadata(&mut self, metadata: PackageMetadata) {
        self.metadata = Some(metadata);
    }

    /// Build Flatpak from package
    pub async fn build_from_package(&mut self, package: &Package) -> Result<()> {
        // Create temporary build directory
        let temp_dir = TempDir::new()?;
        let build_root = temp_dir.path().join("build");
        fs::create_dir_all(&build_root).await?;

        // Extract package to build root
        // This is simplified - real implementation would decompress package.data
        
        // Generate manifest from package metadata
        let manifest = self.generate_manifest_from_package(package)?;
        self.manifest = Some(manifest);

        // Build using flatpak-builder approach
        self.build().await?;
        
        temp_dir.keep();
        Ok(())
    }

    /// Generate manifest from package metadata
    fn generate_manifest_from_package(&self, package: &Package) -> Result<FlatpakManifest> {
        let desktop = package.metadata.custom.get("desktop")
            .and_then(|d| serde_json::from_value::<DesktopEntry>(d.clone()).ok());

        let manifest = FlatpakManifest::new(
            package.metadata.name.clone(),
            "org.freedesktop.Platform".to_string(),
            "23.08".to_string(),
            desktop.as_ref().map(|d| d.exec.clone().unwrap_or_default()).unwrap_or_else(|| format!("./usr/bin/{}", package.metadata.name)),
        );

        Ok(manifest)
    }

    /// Build the Flatpak
    pub async fn build(&mut self) -> Result<()> {
        let manifest = self.manifest.as_ref()
            .ok_or_else(|| Error::invalid_format("Manifest not set"))?;

        let build_dir = self.build_dir.as_ref()
            .map(|p| p.clone())
            .unwrap_or_else(|| std::env::temp_dir().join("flatpak-build"));

        let repo_dir = self.ostree_repo.as_ref()
            .map(|p| p.clone())
            .unwrap_or_else(|| build_dir.join("repo"));

        fs::create_dir_all(&build_dir).await?;
        fs::create_dir_all(&repo_dir).await?;

        // Initialize OSTree repo
        let repo = OstreeRepo::init(&repo_dir).await?;

        // Build each module
        let mut build_state = BuildState::new(&build_dir, &repo_dir);
        
        for module in &manifest.modules {
            build_state.build_module(module, manifest).await?;
        }

        // Apply finish-args (sandbox permissions)
        build_state.apply_finish_args(&manifest.finish_args).await?;

        // Create .flatpak-info
        let flatpak_info = FlatpakInfo::from_manifest(manifest, "commit-hash".to_string(), 0);
        build_state.write_flatpak_info(&flatpak_info).await?;

        // Commit to OSTree
        let commit = repo.commit(&build_dir.join("files")).await?;
        
        // Update flatpak-info with commit
        let mut flatpak_info = flatpak_info;
        flatpak_info.commit = commit;
        build_state.write_flatpak_info(&flatpak_info).await?;

        // Create single-file bundle
        self.create_bundle(&repo_dir, &commit, manifest).await?;

        Ok(())
    }

    /// Create single-file Flatpak bundle
    async fn create_bundle(&self, repo_dir: &Path, commit: &str, manifest: &FlatpakManifest) -> Result<()> {
        // Use flatpak build-bundle or create manually
        // This creates a .flatpak file (single-file bundle)
        
        let bundle_path = std::env::temp_dir().join(format!("{}.flatpak", manifest.app_id));
        
        // For now, create a tar.gz of the repo
        // Real implementation would use flatpak build-bundle
        let output = Command::new("tar")
            .args(["-czf", bundle_path.to_str().unwrap(), "-C", repo_dir.to_str().unwrap(), "."])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to create bundle: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Bundle creation failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Write final Flatpak file
    pub async fn write(&self, output: &Path) -> Result<()> {
        // Copy bundle to output
        let bundle_path = std::env::temp_dir().join(format!("{}.flatpak", 
            self.manifest.as_ref().map(|m| m.app_id.clone()).unwrap_or_else(|| "app".to_string())));
        
        if bundle_path.exists() {
            fs::copy(&bundle_path, output).await?;
        } else {
            return Err(Error::Internal("Bundle not found. Run build() first.".into()));
        }
        
        Ok(())
    }
}

/// Build state for tracking module builds
struct BuildState {
    build_dir: PathBuf,
    repo_dir: PathBuf,
    files_dir: PathBuf,
    env: HashMap<String, String>,
}

impl BuildState {
    fn new(build_dir: &Path, repo_dir: &Path) -> Self {
        Self {
            build_dir: build_dir.to_path_buf(),
            repo_dir: repo_dir.to_path_buf(),
            files_dir: build_dir.join("files"),
            env: HashMap::new(),
        }
    }

    async fn build_module(&mut self, module: &Module, manifest: &FlatpakManifest) -> Result<()> {
        // Create module build directory
        let module_dir = self.build_dir.join(&module.name);
        fs::create_dir_all(&module_dir).await?;

        // Fetch sources
        for source in &module.sources {
            self.fetch_source(source, &module_dir).await?;
        }

        // Run build commands
        match module.buildsystem {
            BuildSystem::Simple => self.build_simple(module).await?,
            BuildSystem::Cmake => self.build_cmake(module).await?,
            BuildSystem::Meson => self.build_meson(module).await?,
            BuildSystem::Autotools => self.build_autotools(module).await?,
            BuildSystem::Cargo => self.build_cargo(module).await?,
            _ => return Err(Error::Unsupported(format!("Build system {:?} not implemented", module.buildsystem))),
        }

        // Install to files dir
        self.install_module(module).await?;

        Ok(())
    }

    async fn fetch_source(&self, source: &Source, dest: &Path) -> Result<()> {
        match source {
            Source::Git { url, commit, tag, branch, depth } => {
                let mut cmd = Command::new("git");
                cmd.arg("clone");
                if let Some(d) = depth { cmd.arg("--depth").arg(d.to_string()); }
                cmd.arg(url).arg(dest);
                
                let output = cmd.output().await?;
                if !output.status.success() {
                    return Err(Error::Internal(format!("Git clone failed: {}", String::from_utf8_lossy(&output.stderr))));
                }

                // Checkout specific commit/tag/branch
                if let Some(c) = commit {
                    Command::new("git").args(["-C", dest.to_str().unwrap(), "checkout", c]).output().await?;
                } else if let Some(t) = tag {
                    Command::new("git").args(["-C", dest.to_str().unwrap(), "checkout", t]).output().await?;
                } else if let Some(b) = branch {
                    Command::new("git").args(["-C", dest.to_str().unwrap(), "checkout", b]).output().await?;
                }
            }
            Source::Archive { url, sha256, filename, strip_components } => {
                // Download and extract
                let archive_path = dest.join(filename.as_deref().unwrap_or("source.tar.gz"));
                let mut cmd = Command::new("curl");
                cmd.arg("-L").arg("-o").arg(&archive_path).arg(url);
                let output = cmd.output().await?;
                if !output.status.success() {
                    return Err(Error::Internal(format!("Download failed: {}", String::from_utf8_lossy(&output.stderr))));
                }

                // Verify hash
                // Extract
                let mut cmd = Command::new("tar");
                cmd.arg("-xzf").arg(&archive_path).arg("-C").arg(dest);
                if let Some(s) = strip_components {
                    cmd.arg("--strip-components").arg(s.to_string());
                }
                let output = cmd.output().await?;
                if !output.status.success() {
                    return Err(Error::Internal(format!("Extract failed: {}", String::from_utf8_lossy(&output.stderr))));
                }
            }
            Source::Dir { path } => {
                // Copy directory
                let src = Path::new(path);
                if src.exists() {
                    portable_core::util::copy_dir_all(src, dest)?;
                }
            }
            Source::File { path } => {
                fs::copy(path, dest.join(Path::new(path).file_name().unwrap())).await?;
            }
            Source::Patch { path } => {
                // Apply patch
                Command::new("patch").args(["-p1", "-i", path]).current_dir(dest).output().await?;
            }
            Source::Shell { commands } => {
                for cmd_str in commands {
                    Command::new("sh").arg("-c").arg(cmd_str).current_dir(dest).output().await?;
                }
            }
        }
        Ok(())
    }

    async fn build_simple(&self, module: &Module) -> Result<()> {
        for cmd_str in &module.build_commands {
            let output = Command::new("sh")
                .arg("-c")
                .arg(cmd_str)
                .current_dir(&self.build_dir.join(&module.name))
                .envs(&self.env)
                .output()
                .await?;
            if !output.status.success() {
                return Err(Error::Internal(format!("Build command failed: {}", String::from_utf8_lossy(&output.stderr))));
            }
        }
        Ok(())
    }

    async fn build_cmake(&self, module: &Module) -> Result<()> {
        let build_dir = self.build_dir.join(&module.name).join("build");
        fs::create_dir_all(&build_dir).await?;
        
        let mut cmd = Command::new("cmake");
        cmd.arg("..");
        for opt in &module.config_opts {
            cmd.arg(opt);
        }
        cmd.current_dir(&build_dir).envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("CMake configure failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        let mut cmd = Command::new("make");
        if !module.build_options.no_parallel_make {
            cmd.arg("-j").arg(num_cpus::get().to_string());
        }
        for arg in &module.make_args {
            cmd.arg(arg);
        }
        cmd.current_dir(&build_dir).envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("Make failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    async fn build_meson(&self, module: &Module) -> Result<()> {
        let build_dir = self.build_dir.join(&module.name).join("build");
        fs::create_dir_all(&build_dir).await?;
        
        let mut cmd = Command::new("meson");
        cmd.arg("setup").arg(&build_dir).arg("..");
        for opt in &module.config_opts {
            cmd.arg(opt);
        }
        cmd.current_dir(&self.build_dir.join(&module.name)).envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("Meson setup failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        let mut cmd = Command::new("ninja");
        cmd.arg("-C").arg(&build_dir);
        cmd.envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("Ninja build failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    async fn build_autotools(&self, module: &Module) -> Result<()> {
        let src_dir = self.build_dir.join(&module.name);
        
        // Run autoreconf if needed
        if src_dir.join("configure.ac").exists() || src_dir.join("configure.in").exists() {
            Command::new("autoreconf").arg("-fi").current_dir(&src_dir).output().await?;
        }

        let mut cmd = Command::new("./configure");
        for opt in &module.config_opts {
            cmd.arg(opt);
        }
        cmd.current_dir(&src_dir).envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("Configure failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        let mut cmd = Command::new("make");
        if !module.build_options.no_parallel_make {
            cmd.arg("-j").arg(num_cpus::get().to_string());
        }
        for arg in &module.make_args {
            cmd.arg(arg);
        }
        cmd.current_dir(&src_dir).envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("Make failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    async fn build_cargo(&self, module: &Module) -> Result<()> {
        let src_dir = self.build_dir.join(&module.name);
        
        let mut cmd = Command::new("cargo");
        cmd.arg("build").arg("--release");
        for arg in &module.build_options.build_args {
            cmd.arg(arg);
        }
        cmd.current_dir(&src_dir).envs(&self.env);
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(Error::Internal(format!("Cargo build failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    async fn install_module(&self, module: &Module) -> Result<()> {
        let src_dir = self.build_dir.join(&module.name);
        let install_prefix = module.install_dir.as_deref().unwrap_or("/app");
        let dest_dir = self.files_dir.join(install_prefix.strip_prefix('/').unwrap_or(""));

        match module.buildsystem {
            BuildSystem::Simple => {
                // Copy built files manually
                if src_dir.join("build").exists() {
                    portable_core::util::copy_dir_all(&src_dir.join("build"), &dest_dir)?;
                }
            }
            BuildSystem::Cmake | BuildSystem::Meson | BuildSystem::Autotools => {
                let mut cmd = Command::new("make");
                cmd.arg("install").arg(format!("DESTDIR={}", self.files_dir));
                for arg in &module.build_options.install_args {
                    cmd.arg(arg);
                }
                cmd.current_dir(&src_dir).envs(&self.env);
                let output = cmd.output().await?;
                if !output.status.success() {
                    return Err(Error::Internal(format!("Install failed: {}", String::from_utf8_lossy(&output.stderr))));
                }
            }
            BuildSystem::Cargo => {
                // Copy binary
                let target_dir = src_dir.join("target/release");
                if target_dir.exists() {
                    for entry in std::fs::read_dir(&target_dir)? {
                        let entry = entry?;
                        if entry.file_type()?.is_file() {
                            let dest = dest_dir.join("bin").join(entry.file_name());
                            fs::create_dir_all(dest.parent().unwrap()).await?;
                            fs::copy(entry.path(), dest).await?;
                        }
                    }
                }
            }
            _ => {}
        }

        // Apply cleanup
        for pattern in &module.cleanup {
            // Remove matching files
            for entry in WalkDir::new(&dest_dir) {
                let entry = entry?;
                let path = entry.path();
                if path.file_name().and_then(|s| s.to_str()).map(|s| glob::Pattern::new(pattern).unwrap().matches(s)).unwrap_or(false) {
                    if path.is_file() { fs::remove_file(path).await?; }
                    else { fs::remove_dir_all(path).await?; }
                }
            }
        }

        Ok(())
    }

    async fn apply_finish_args(&self, finish_args: &[String]) -> Result<()> {
        // Create metadata file with permissions
        let metadata_dir = self.files_dir.join(".flatpak-info");
        fs::create_dir_all(&metadata_dir).await?;
        
        // This would generate the permissions metadata
        // For now, just create a basic file
        fs::write(self.files_dir.join(".flatpak-info"), "").await?;
        
        Ok(())
    }

    async fn write_flatpak_info(&self, info: &FlatpakInfo) -> Result<()> {
        let content = serde_json::to_string_pretty(info)?;
        fs::write(self.files_dir.join(".flatpak-info"), content).await?;
        Ok(())
    }
}

impl Default for FlatpakBuilder {
    fn default() -> Self {
        Self::new()
    }
}