use anyhow::{Context, Result};
use dashmap::DashMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, info, warn};

use crate::template::{Template, TemplateParser, TemplateParserConfig, Source};
use crate::chroot::{Chroot, ChrootConfig};
use crate::repo::{Repository, RepoConfig};
use crate::lint::{Linter, LintConfig};

/// Build configuration
#[derive(Debug, Clone)]
pub struct BuildConfig {
    pub templates_dir: PathBuf,
    pub build_dir: PathBuf,
    pub host_dir: PathBuf,
    pub repo_dir: PathBuf,
    pub jobs: usize,
    pub target: Option<String>,
    pub arch: Option<String>,
    pub lint: bool,
    pub keep_build_dir: bool,
}

/// Build result
#[derive(Debug, Clone, PartialEq)]
pub enum BuildResult {
    Success,
    Skipped,
    Failed(String),
}

/// Package build state
#[derive(Debug, Clone, PartialEq)]
enum BuildState {
    Pending,
    Building,
    Built,
    Failed,
    Skipped,
}

/// Dependency graph node
#[derive(Debug, Clone)]
struct DepNode {
    pkgname: String,
    template: Template,
    deps: Vec<String>,
    revdeps: Vec<String>,
    state: BuildState,
}

/// Main builder struct
pub struct Builder {
    config: BuildConfig,
    parser: TemplateParser,
    templates: DashMap<String, Template>,
    dep_graph: DashMap<String, DepNode>,
    semaphore: Arc<Semaphore>,
}

impl Builder {
    /// Create a new builder
    pub async fn new(config: BuildConfig) -> Result<Self> {
        // Create directories
        std::fs::create_dir_all(&config.build_dir)?;
        std::fs::create_dir_all(&config.host_dir)?;
        std::fs::create_dir_all(&config.repo_dir)?;

        let parser = TemplateParser::new(TemplateParserConfig {
            templates_dir: config.templates_dir.clone(),
        });

        let semaphore = Arc::new(Semaphore::new(config.jobs));

        Ok(Self {
            config,
            parser,
            templates: DashMap::new(),
            dep_graph: DashMap::new(),
            semaphore,
        })
    }

    /// Load a template by package name (async version)
    pub async fn load_template(&self, name: &str) -> Result<Template> {
        // Check cache first
        if let Some(template) = self.templates.get(name) {
            return Ok(template.clone());
        }

        let template = self.parser.load_by_name(name)
            .with_context(|| format!("Failed to load template for {}", name))?;

        self.templates.insert(name.to_string(), template.clone());
        Ok(template)
    }

    /// Load a template by package name (sync version for non-async contexts)
    fn load_template_sync(&self, name: &str) -> Result<Template> {
        // Check cache first
        if let Some(template) = self.templates.get(name) {
            return Ok(template.clone());
        }

        let template = self.parser.load_by_name(name)
            .with_context(|| format!("Failed to load template for {}", name))?;

        self.templates.insert(name.to_string(), template.clone());
        Ok(template)
    }

    /// Build a single package
    pub async fn build_package(
        &self,
        name: &str,
        force: bool,
        ignore_deps: bool,
        deps_only: bool,
    ) -> Result<BuildResult> {
        info!("Building package: {}", name);

        let template = self.load_template(name).await?;

        // Lint if enabled
        if self.config.lint {
            let linter = Linter::new(LintConfig { fix: false });
            let issues = linter.lint(&template)?;
            if !issues.is_empty() {
                warn!("Linting issues for {}:", name);
                for issue in issues {
                    warn!("  {}", issue);
                }
            }
        }

        // Check if already built
        if !force && self.is_package_built(name).await? {
            info!("Package {} already built, skipping", name);
            return Ok(BuildResult::Skipped);
        }

        // Build dependencies first
        if !ignore_deps && !deps_only {
            Box::pin(self.build_dependencies(&template)).await?;
        }

        if deps_only {
            return Ok(BuildResult::Success);
        }

        // Build the package
        self.do_build(&template).await?;

        Ok(BuildResult::Success)
    }

    /// Build all dependencies for a template
    async fn build_dependencies(&self, template: &Template) -> Result<()> {
        let mut all_deps = Vec::new();
        all_deps.extend(template.hostmakedepends.clone());
        all_deps.extend(template.makedepends.clone());

        for dep in all_deps {
            // Skip virtual packages and system packages
            if self.is_virtual_package(&dep) {
                continue;
            }

            // Check if already built
            if self.is_package_built(&dep).await? {
                continue;
            }

            info!("Building dependency: {}", dep);
            Box::pin(self.build_package(&dep, false, false, false)).await?;
        }

        Ok(())
    }

    /// Check if a package is virtual (provided by system)
    fn is_virtual_package(&self, name: &str) -> bool {
        // Common virtual packages
        let virtual_pkgs = [
            "base-files", "base-system", "filesystem", "glibc", "linux-headers",
            "musl", "gcc", "binutils", "make", "pkg-config", "perl", "python3",
        ];
        virtual_pkgs.contains(&name)
    }

    /// Check if package is already built
    async fn is_package_built(&self, name: &str) -> Result<bool> {
        let template = self.load_template(name).await?;
        let pkg_file = self.config.repo_dir.join(format!("{}-{}-{}.xbps", template.pkgname, template.version, template.revision));
        Ok(pkg_file.exists())
    }

    /// Execute the actual build
    async fn do_build(&self, template: &Template) -> Result<()> {
        let build_dir = self.config.build_dir.join(&template.pkgname);
        std::fs::create_dir_all(&build_dir)?;

        // Create chroot configuration
        let chroot_config = ChrootConfig {
            build_dir: build_dir.clone(),
            host_dir: self.config.host_dir.clone(),
            repo_dir: self.config.repo_dir.clone(),
            target: self.config.target.clone(),
            arch: self.config.arch.clone(),
            template: template.clone(),
        };

        let chroot = Chroot::new(chroot_config).await?;

        // Prepare sources
        self.prepare_sources(&chroot, template).await?;

        // Run pre-build
        if let Some(ref script) = template.pre_build {
            chroot.run_script(script).await?;
        }

        // Run build
        if let Some(ref script) = template.build_script {
            chroot.run_script(script).await?;
        } else {
            // Use build style
            self.run_build_style(&chroot, template).await?;
        }

        // Run post-build
        if let Some(ref script) = template.post_build {
            chroot.run_script(script).await?;
        }

        // Create package
        self.create_package(&chroot, template).await?;

        // Clean up if not keeping build dir
        if !self.config.keep_build_dir {
            std::fs::remove_dir_all(&build_dir).ok();
        }

        Ok(())
    }

    /// Prepare sources (download, verify, extract)
    async fn prepare_sources(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        for source in &template.sources {
            let url = &source.url;
            let filename = source.filename.as_deref().unwrap_or_else(|| {
                url.split('/').last().unwrap_or("source")
            });

            let dest = self.config.host_dir.join("sources").join(filename);
            std::fs::create_dir_all(dest.parent().unwrap())?;

            if !dest.exists() {
                info!("Downloading {}", url);
                self.download_file(url, &dest).await?;

                // Verify checksum
                if let Some(ref checksum) = source.checksum {
                    self.verify_checksum(&dest, checksum)?;
                }
            }

            // Extract if needed
            if self.is_archive(filename) {
                self.extract_archive(&dest, &chroot.config.build_dir).await?;
            } else {
                // Copy to build dir
                let target = chroot.config.build_dir.join(filename);
                std::fs::copy(&dest, &target)?;
            }
        }

        Ok(())
    }

    /// Download a file
    async fn download_file(&self, url: &str, dest: &Path) -> Result<()> {
        let client = reqwest::Client::new();
        let response = client.get(url).send().await?;
        let bytes = response.bytes().await?;
        std::fs::write(dest, bytes)?;
        Ok(())
    }

    /// Verify SHA256 checksum
    fn verify_checksum(&self, file: &Path, expected: &str) -> Result<()> {
        use sha2::{Digest, Sha256};
        let content = std::fs::read(file)?;
        let mut hasher = Sha256::new();
        hasher.update(&content);
        let result = hasher.finalize();
        let actual = hex::encode(result);
        if actual != expected {
            anyhow::bail!("Checksum mismatch for {}: expected {}, got {}", file.display(), expected, actual);
        }
        Ok(())
    }

    /// Check if file is an archive
    fn is_archive(&self, filename: &str) -> bool {
        filename.ends_with(".tar.gz") ||
        filename.ends_with(".tgz") ||
        filename.ends_with(".tar.xz") ||
        filename.ends_with(".txz") ||
        filename.ends_with(".tar.bz2") ||
        filename.ends_with(".tbz2") ||
        filename.ends_with(".tar.zst") ||
        filename.ends_with(".tar") ||
        filename.ends_with(".zip")
    }

    /// Extract archive
    async fn extract_archive(&self, archive: &Path, dest: &Path) -> Result<()> {
        let file = std::fs::File::open(archive)?;
        let ext = archive.extension().and_then(|e| e.to_str()).unwrap_or("");

        match ext {
            "gz" | "tgz" => {
                let tar = flate2::read::GzDecoder::new(file);
                let mut archive = tar::Archive::new(tar);
                archive.unpack(dest)?;
            }
            "xz" | "txz" => {
                let tar = xz2::read::XzDecoder::new(file);
                let mut archive = tar::Archive::new(tar);
                archive.unpack(dest)?;
            }
            "bz2" | "tbz2" => {
                let tar = bzip2::read::BzDecoder::new(file);
                let mut archive = tar::Archive::new(tar);
                archive.unpack(dest)?;
            }
            "zst" => {
                let tar = zstd::stream::read::Decoder::new(file)?;
                let mut archive = tar::Archive::new(tar);
                archive.unpack(dest)?;
            }
            "tar" => {
                let mut archive = tar::Archive::new(file);
                archive.unpack(dest)?;
            }
            "zip" => {
                let file = std::fs::File::open(archive)?;
                let mut archive = zip::ZipArchive::new(file)?;
                archive.extract(dest)?;
            }
            _ => {
                anyhow::bail!("Unsupported archive format: {}", ext);
            }
        }

        Ok(())
    }

    /// Run build based on build_style
    async fn run_build_style(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");

        match style {
            "gnu" | "gnu-configure" => {
                self.run_gnu_build(chroot, template).await?;
            }
            "meson" => {
                self.run_meson_build(chroot, template).await?;
            }
            "cmake" => {
                self.run_cmake_build(chroot, template).await?;
            }
            "cargo" => {
                self.run_cargo_build(chroot, template).await?;
            }
            "go" => {
                self.run_go_build(chroot, template).await?;
            }
            "python" | "python3" => {
                self.run_python_build(chroot, template).await?;
            }
            "perl" => {
                self.run_perl_build(chroot, template).await?;
            }
            "make" => {
                self.run_make_build(chroot, template).await?;
            }
            _ => {
                // Custom build - just run make
                chroot.run_command("make", &[]).await?;
            }
        }

        Ok(())
    }

    /// Run GNU-style build (./configure && make)
    async fn run_gnu_build(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let configure = template.configure_script.as_deref().unwrap_or("./configure");
        let prefix = template.build_prefix.as_deref().unwrap_or("/usr");

        let mut args = vec![
            format!("--prefix={}", prefix),
            "--sysconfdir=/etc".to_string(),
            "--localstatedir=/var".to_string(),
            "--disable-static".to_string(),
        ];

        // Add cross-compilation flags if needed
        if let Some(ref target) = self.config.target {
            args.push(format!("--host={}", target));
            args.push(format!("--build={}", target));
        }

        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        chroot.run_command(configure, &args_ref).await?;
        chroot.run_command("make", &["-j", &self.config.jobs.to_string()]).await?;

        let make_install = template.make_install_cmd.as_deref().unwrap_or("make install");
        chroot.run_shell(make_install).await?;

        Ok(())
    }

    /// Run Meson build
    async fn run_meson_build(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
        let build_dir = chroot.config.build_dir.join("build");

        chroot.run_command("meson", &[
            "setup", build_dir.to_str().unwrap(),
            format!("--prefix={}", prefix).as_str(),
            "--libdir=lib",
            "--buildtype=release",
        ]).await?;

        chroot.run_command("ninja", &["-C", build_dir.to_str().unwrap(), "-j", &self.config.jobs.to_string()]).await?;
        chroot.run_command("ninja", &["-C", build_dir.to_str().unwrap(), "install"]).await?;

        Ok(())
    }

    /// Run CMake build
    async fn run_cmake_build(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
        let build_dir = chroot.config.build_dir.join("build");

        chroot.run_command("cmake", &[
            "-B", build_dir.to_str().unwrap(),
            format!("-DCMAKE_INSTALL_PREFIX={}", prefix).as_str(),
            "-DCMAKE_BUILD_TYPE=Release",
        ]).await?;

        chroot.run_command("cmake", &[
            "--build", build_dir.to_str().unwrap(),
            "--", "-j", &self.config.jobs.to_string()
        ]).await?;

        chroot.run_command("cmake", &[
            "--install", build_dir.to_str().unwrap()
        ]).await?;

        Ok(())
    }

    /// Run Cargo build (Rust)
    async fn run_cargo_build(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let profile = if template.options.contains(&"debug".to_string()) { "dev" } else { "release" };

        chroot.run_command("cargo", &[
            "build", "--locked", "--profile", profile
        ]).await?;

        // Install binaries
        let _target_dir = if let Some(ref target) = self.config.target {
            format!("target/{}/{}", target, profile)
        } else {
            format!("target/{}", profile)
        };

        // Find and install binaries
        let install_cmd = format!(
            "cargo install --locked --root {} --path .",
            chroot.config.build_dir.join("destdir").display()
        );
        chroot.run_shell(&install_cmd).await?;

        Ok(())
    }

    /// Run Go build
    async fn run_go_build(&self, chroot: &Chroot, _template: &Template) -> Result<()> {
        chroot.run_command("go", &["build", "-v", "./..."]).await?;

        // Install
        chroot.run_shell("go install -v ./...").await?;

        Ok(())
    }

    /// Run Python build
    async fn run_python_build(&self, chroot: &Chroot, _template: &Template) -> Result<()> {
        // Check for pyproject.toml or setup.py
        let has_pyproject = chroot.config.build_dir.join("pyproject.toml").exists();
        let has_setup = chroot.config.build_dir.join("setup.py").exists();

        if has_pyproject {
            chroot.run_command("pip", &["install", "--no-build-isolation", "."]).await?;
        } else if has_setup {
            chroot.run_command("python3", &["setup.py", "install", "--prefix=/usr"]).await?;
        } else {
            anyhow::bail!("No Python build system found");
        }

        Ok(())
    }

    /// Run Perl build
    async fn run_perl_build(&self, chroot: &Chroot, _template: &Template) -> Result<()> {
        if chroot.config.build_dir.join("Makefile.PL").exists() {
            chroot.run_command("perl", &["Makefile.PL", "INSTALLDIRS=vendor"]).await?;
            chroot.run_command("make", &["-j", &self.config.jobs.to_string()]).await?;
            chroot.run_command("make", &["install", "DESTDIR=/"]).await?;
        } else if chroot.config.build_dir.join("Build.PL").exists() {
            chroot.run_command("perl", &["Build.PL", "--installdirs=vendor"]).await?;
            chroot.run_command("./Build", &[]).await?;
            chroot.run_command("./Build", &["install", "--destdir=/"]).await?;
        } else {
            anyhow::bail!("No Perl build system found");
        }

        Ok(())
    }

    /// Run generic make build
    async fn run_make_build(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let make_cmd = template.make_cmd.as_deref().unwrap_or("make");
        let make_install = template.make_install_cmd.as_deref().unwrap_or("make install");

        chroot.run_command(make_cmd, &["-j", &self.config.jobs.to_string()]).await?;
        chroot.run_shell(make_install).await?;

        Ok(())
    }

    /// Create binary package using xbps-create
    async fn create_package(&self, chroot: &Chroot, template: &Template) -> Result<()> {
        let destdir = chroot.config.build_dir.join("destdir");
        let pkg_file = self.config.repo_dir.join(format!(
            "{}-{}-{}.xbps",
            template.pkgname, template.version, template.revision
        ));

        // Prepare xbps-create arguments
        let mut args = vec![
            "-A".to_string(), // Architecture
            "noarch".to_string(), // Will be overridden
            "-S".to_string(), // Short description
            template.short_desc.clone(),
            "-D".to_string(), // Dependencies
            template.depends.join(","),
            "-v".to_string(), // Version
            format!("{}-{}", template.version, template.revision),
            "-n".to_string(), // Package name
            template.pkgname.clone(),
        ];

        if let Some(ref homepage) = template.homepage {
            args.push("-H".to_string());
            args.push(homepage.clone());
        }

        if !template.license.is_empty() {
            args.push("-L".to_string());
            args.push(template.license.join(","));
        }

        if let Some(ref maintainer) = template.maintainer {
            args.push("-m".to_string());
            args.push(maintainer.clone());
        }

        // Add provides, conflicts, replaces
        if !template.provides.is_empty() {
            args.push("-p".to_string());
            args.push(template.provides.join(","));
        }
        if !template.conflicts.is_empty() {
            args.push("-c".to_string());
            args.push(template.conflicts.join(","));
        }
        if !template.replaces.is_empty() {
            args.push("-r".to_string());
            args.push(template.replaces.join(","));
        }

        // Add destdir
        args.push(destdir.to_string_lossy().to_string());
        args.push(pkg_file.to_string_lossy().to_string());

        // Run xbps-create
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        chroot.run_command("xbps-create", &args_ref).await?;

        info!("Created package: {}", pkg_file.display());
        Ok(())
    }

    /// Build all packages in a category
    pub async fn build_category(&self, category: &str, force: bool) -> Result<()> {
        let templates = self.parser.find_templates()?;

        for template_path in templates {
            let template = self.parser.parse(&template_path)?;
            if template.category == category {
                self.build_package(&template.pkgname, force, false, false).await?;
            }
        }

        Ok(())
    }

    /// Clean build artifacts
    pub async fn clean(&self, package: Option<&str>, all: bool) -> Result<()> {
        if let Some(pkg) = package {
            let build_dir = self.config.build_dir.join(pkg);
            if build_dir.exists() {
                std::fs::remove_dir_all(&build_dir)?;
                info!("Cleaned build directory for {}", pkg);
            }
        } else {
            // Clean all
            if self.config.build_dir.exists() {
                std::fs::remove_dir_all(&self.config.build_dir)?;
                std::fs::create_dir_all(&self.config.build_dir)?;
                info!("Cleaned all build directories");
            }
        }

        if all {
            let sources_dir = self.config.host_dir.join("sources");
            if sources_dir.exists() {
                std::fs::remove_dir_all(&sources_dir)?;
                info!("Cleaned source cache");
            }
        }

        Ok(())
    }

    /// Show dependency graph
    pub async fn show_dep_graph(&self, package: &str, reverse: bool, format: &str) -> Result<()> {
        self.build_dep_graph(package).await?;

        let node = self.dep_graph.get(package).unwrap();
        let node = node.value();

        match format {
            "dot" => self.print_dot_graph(node, reverse),
            "json" => self.print_json_graph(node, reverse),
            _ => self.print_text_graph(node, reverse, 0),
        }

        Ok(())
    }

    /// Build dependency graph for a package
    async fn build_dep_graph(&self, package: &str) -> Result<()> {
        let template = self.load_template(package).await?;
        let mut visited = HashSet::new();
        self.build_dep_graph_recursive(&template, &mut visited)?;
        Ok(())
    }

    fn build_dep_graph_recursive(&self, template: &Template, visited: &mut HashSet<String>) -> Result<()> {
        if visited.contains(&template.pkgname) {
            return Ok(());
        }
        visited.insert(template.pkgname.clone());

        let mut deps = Vec::new();
        deps.extend(template.hostmakedepends.clone());
        deps.extend(template.makedepends.clone());

        let node = DepNode {
            pkgname: template.pkgname.clone(),
            template: template.clone(),
            deps: deps.clone(),
            revdeps: Vec::new(),
            state: BuildState::Pending,
        };

        self.dep_graph.insert(template.pkgname.clone(), node);

        for dep in deps {
            if self.is_virtual_package(&dep) {
                continue;
            }
            let dep_template = self.load_template_sync(&dep)?;
            self.build_dep_graph_recursive(&dep_template, visited)?;

            // Add reverse dependency
            if let Some(mut dep_node) = self.dep_graph.get_mut(&dep) {
                dep_node.revdeps.push(template.pkgname.clone());
            }
        }

        Ok(())
    }

    fn print_text_graph(&self, node: &DepNode, reverse: bool, indent: usize) {
        let prefix = "  ".repeat(indent);
        let deps = if reverse { &node.revdeps } else { &node.deps };

        println!("{}{}", prefix, node.pkgname);

        for dep in deps {
            if let Some(dep_node) = self.dep_graph.get(dep) {
                self.print_text_graph(dep_node.value(), reverse, indent + 1);
            } else {
                println!("{}  {}", prefix, dep);
            }
        }
    }

    fn print_dot_graph(&self, node: &DepNode, reverse: bool) {
        println!("digraph deps {{");
        self.print_dot_node(node, reverse);
        println!("}}");
    }

    fn print_dot_node(&self, node: &DepNode, reverse: bool) {
        let deps = if reverse { &node.revdeps } else { &node.deps };
        for dep in deps {
            if reverse {
                println!("  \"{}\" -> \"{}\";", dep, node.pkgname);
            } else {
                println!("  \"{}\" -> \"{}\";", node.pkgname, dep);
            }
            if let Some(dep_node) = self.dep_graph.get(dep) {
                self.print_dot_node(dep_node.value(), reverse);
            }
        }
    }

    fn print_json_graph(&self, node: &DepNode, reverse: bool) {
        let mut output = serde_json::Map::new();
        self.build_json_node(node, reverse, &mut output);
        println!("{}", serde_json::to_string_pretty(&output).unwrap());
    }

    fn build_json_node(&self, node: &DepNode, reverse: bool, output: &mut serde_json::Map<String, serde_json::Value>) {
        let deps = if reverse { &node.revdeps } else { &node.deps };
        let mut children = Vec::new();
        for dep in deps {
            if let Some(dep_node) = self.dep_graph.get(dep) {
                let mut child = serde_json::Map::new();
                self.build_json_node(dep_node.value(), reverse, &mut child);
                children.push(serde_json::Value::Object(child));
            } else {
                children.push(serde_json::Value::String(dep.clone()));
            }
        }
        output.insert("package".to_string(), serde_json::Value::String(node.pkgname.clone()));
        output.insert("dependencies".to_string(), serde_json::Value::Array(children));
    }

    /// Update checksums for a package
    pub async fn update_checksums(&self, package: &str) -> Result<()> {
        let template = self.load_template(package).await?;

        // Download sources and compute checksums
        let mut new_checksums = Vec::new();
        for source in &template.sources {
            let filename = source.filename.as_deref().unwrap_or_else(|| {
                source.url.split('/').last().unwrap_or("source")
            });
            let dest = self.config.host_dir.join("sources").join(filename);

            if !dest.exists() {
                self.download_file(&source.url, &dest).await?;
            }

            let checksum = self.compute_sha256(&dest)?;
            new_checksums.push(checksum);
        }

        // Update template file
        self.update_template_checksums(&template, &new_checksums).await?;

        info!("Updated checksums for {}", package);
        Ok(())
    }

    /// Compute SHA256 of file
    fn compute_sha256(&self, file: &Path) -> Result<String> {
        use sha2::{Digest, Sha256};
        let content = std::fs::read(file)?;
        let mut hasher = Sha256::new();
        hasher.update(&content);
        Ok(hex::encode(hasher.finalize()))
    }

    /// Update template file with new checksums
    async fn update_template_checksums(&self, template: &Template, checksums: &[String]) -> Result<()> {
        let content = std::fs::read_to_string(&template.file_path)?;
        let lines: Vec<&str> = content.lines().collect();
        let mut new_lines = Vec::new();
        let mut in_checksums = false;
        let _checksum_idx = 0;

        for line in lines {
            let trimmed = line.trim();
            if trimmed.starts_with("checksums=") || trimmed.starts_with("sha256sums=") {
                in_checksums = true;
                new_lines.push(format!("checksums=\"{}\"", checksums.join(" ")));
                continue;
            }

            if in_checksums {
                if trimmed.ends_with(')') || trimmed.ends_with('"') {
                    in_checksums = false;
                }
                continue;
            }

            new_lines.push(line.to_string());
        }

        std::fs::write(&template.file_path, new_lines.join("\n"))?;
        Ok(())
    }

    /// Compute build order for packages
    pub async fn compute_build_order(&self, packages: &[String]) -> Result<Vec<String>> {
        let mut all_deps = HashSet::new();
        let mut visited = HashSet::new();

        for pkg in packages {
            self.collect_dependencies(pkg, &mut all_deps, &mut visited)?;
        }

        // Topological sort
        let mut order = Vec::new();
        let mut temp = HashSet::new();
        let mut perm = HashSet::new();

        fn visit(
            pkg: &str,
            all_deps: &HashSet<String>,
            builder: &Builder,
            order: &mut Vec<String>,
            temp: &mut HashSet<String>,
            perm: &mut HashSet<String>,
        ) -> Result<()> {
            if perm.contains(pkg) {
                return Ok(());
            }
            if temp.contains(pkg) {
                anyhow::bail!("Circular dependency detected involving {}", pkg);
            }
            temp.insert(pkg.to_string());

            if let Some(template) = builder.templates.get(pkg) {
                for dep in &template.makedepends {
                    if all_deps.contains(dep) {
                        visit(dep, all_deps, builder, order, temp, perm)?;
                    }
                }
                for dep in &template.hostmakedepends {
                    if all_deps.contains(dep) {
                        visit(dep, all_deps, builder, order, temp, perm)?;
                    }
                }
            }

            temp.remove(pkg);
            perm.insert(pkg.to_string());
            order.push(pkg.to_string());
            Ok(())
        }

        for pkg in &all_deps {
            if !perm.contains(pkg) {
                visit(pkg, &all_deps, self, &mut order, &mut temp, &mut perm)?;
            }
        }

        Ok(order)
    }

    fn collect_dependencies(&self, package: &str, all_deps: &mut HashSet<String>, visited: &mut HashSet<String>) -> Result<()> {
        if visited.contains(package) {
            return Ok(());
        }
        visited.insert(package.to_string());
        all_deps.insert(package.to_string());

        let template = self.load_template_sync(package)?;
        for dep in &template.makedepends {
            if !self.is_virtual_package(dep) {
                self.collect_dependencies(dep, all_deps, visited)?;
            }
        }
        for dep in &template.hostmakedepends {
            if !self.is_virtual_package(dep) {
                self.collect_dependencies(dep, all_deps, visited)?;
            }
        }

        Ok(())
    }
}