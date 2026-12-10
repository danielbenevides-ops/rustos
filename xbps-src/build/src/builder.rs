use anyhow::{Context, Result};
use dashmap::DashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{info, warn};

use crate::chroot::{Chroot, ChrootConfig};
use crate::lint::{LintConfig, Linter};
use crate::template::{Template, TemplateParser, TemplateParserConfig};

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

        let template = self
            .parser
            .load_by_name(name)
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

        let template = self
            .parser
            .load_by_name(name)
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

        // Build dependencies first. `deps_only` still resolves and builds the
        // dependency closure; it only skips building the requested package
        // itself.
        if !ignore_deps {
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

    /// Check if a package is virtual (provided by the build host).
    fn is_virtual_package(&self, name: &str) -> bool {
        // Only host-provided toolchain packages and conventional virtual names
        // belong here. Target packages such as `musl`, `glibc`, `base-files`,
        // `base-system` and `linux-headers` are intentionally NOT listed:
        // treating them as virtual silently dropped them from the minimal
        // x86_64 closure (e.g. `base-files -> musl` was reduced to `base-files`
        // alone).
        let virtual_pkgs = [
            "filesystem",
            "gcc",
            "binutils",
            "make",
            "pkg-config",
            "perl",
            "python3",
        ];
        virtual_pkgs.contains(&name)
    }

    /// Check if package is already built
    async fn is_package_built(&self, name: &str) -> Result<bool> {
        let template = self.load_template(name).await?;
        let pkgver = format!(
            "{}-{}_{}",
            template.pkgname, template.version, template.revision
        );
        let arch = if template.noarch {
            "noarch".to_string()
        } else {
            self.config
                .arch
                .clone()
                .unwrap_or_else(|| "x86_64".to_string())
        };
        let pkg_file = self.config.repo_dir.join(format!("{pkgver}.{arch}.xbps"));
        Ok(pkg_file.exists())
    }

    /// Returns true when XBPS_SRC_HOST_BUILD=1 (opt-in host build, no chroot).
    fn is_host_build(&self) -> bool {
        std::env::var("XBPS_SRC_HOST_BUILD")
            .ok()
            .map(|v| v == "1")
            .unwrap_or(false)
    }

    /// Build the environment block exported to every build phase.
    /// Includes DESTDIR, FILESDIR, JOBS/MAKEFLAGS and the template's
    /// configure_args/make_*_args (stored in template.env by the parser).
    fn build_env(
        &self,
        template: &Template,
        destdir: &Path,
        filesdir: &Path,
    ) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = Vec::new();
        env.push(("DESTDIR".to_string(), destdir.to_string_lossy().to_string()));
        env.push((
            "FILESDIR".to_string(),
            filesdir.to_string_lossy().to_string(),
        ));
        env.push(("JOBS".to_string(), self.config.jobs.to_string()));
        env.push(("MAKEFLAGS".to_string(), format!("-j{}", self.config.jobs)));
        // xbps-src compatibility: templates invoke `${MAKE} ${MAKEJOBS}`
        // directly (e.g. grub). The parser preserves these runtime references,
        // so the phase environment must provide them.
        env.push(("MAKE".to_string(), "make".to_string()));
        env.push(("MAKEJOBS".to_string(), format!("-j{}", self.config.jobs)));
        env.push((
            "PATH".to_string(),
            "/usr/bin:/bin:/usr/sbin:/sbin".to_string(),
        ));
        env.push(("TERM".to_string(), "dumb".to_string()));
        if let Some(ref target) = self.config.target {
            env.push(("CHOST".to_string(), target.clone()));
            env.push(("CBUILD".to_string(), target.clone()));
        }
        // configure_args / make_build_args / make_install_args live in template.env
        // (the parser does not know them as dedicated fields).
        for key in ["configure_args", "make_build_args", "make_install_args"] {
            if let Some(v) = template.env.get(key) {
                env.push((key.to_string(), v.clone()));
            }
        }
        // Carry over the rest of the template env.
        for (k, v) in &template.env {
            if !env.iter().any(|(k2, _)| k2 == k) {
                env.push((k.clone(), v.clone()));
            }
        }
        env
    }

    /// Turn a parsed shell function definition into an executable phase script.
    /// Merely passing `do_install() { ...; }` to `sh -c` defines the function
    /// and exits without running it.
    fn phase_script(name: &str, definition: &str) -> String {
        format!("{definition}\n{name}")
    }

    /// Execute the actual build (chroot path, default).
    async fn do_build_chroot(
        &self,
        chroot: &mut Chroot,
        template: &Template,
        destdir: &Path,
        filesdir: &Path,
    ) -> Result<()> {
        let env = self.build_env(template, destdir, filesdir);
        for (k, v) in &env {
            chroot.set_env(k, v);
        }

        // Prepare sources (download/verify/extract into the chroot build dir).
        self.prepare_sources(chroot, template).await?;
        let src_dir = Self::source_dir(&chroot.config.build_dir, template);
        chroot.set_workdir(&src_dir);

        // Run pre-build
        if let Some(ref script) = template.pre_build {
            chroot
                .run_script(&Self::phase_script("pre_build", script))
                .await?;
        }

        // Phase 1: do_configure (overrides build-style configure)
        if let Some(ref script) = template.env.get("func_do_configure") {
            chroot
                .run_script(&Self::phase_script("do_configure", script))
                .await?;
        } else {
            self.run_build_style_configure(chroot, template, &src_dir)
                .await?;
        }

        // Phase 2: do_build (overrides build-style build)
        if let Some(ref script) = template.env.get("func_do_build") {
            chroot
                .run_script(&Self::phase_script("do_build", script))
                .await?;
        } else {
            self.run_build_style_build(chroot, template, &src_dir)
                .await?;
        }

        // Phase 3: do_install (overrides build-style install)
        if let Some(ref script) = template.env.get("func_do_install") {
            chroot
                .run_script(&Self::phase_script("do_install", script))
                .await?;
        } else {
            self.run_build_style_install(chroot, template, &src_dir)
                .await?;
        }

        // Phase 4: post_install (preserved as template.post_install by the parser).
        if let Some(ref script) = template.post_install {
            chroot
                .run_script(&Self::phase_script("post_install", script))
                .await?;
        }

        // Run post-build
        if let Some(ref script) = template.post_build {
            chroot
                .run_script(&Self::phase_script("post_build", script))
                .await?;
        }

        Ok(())
    }

    /// Diretório de trabalho das fases de build. Respeita `build_dir`/`wrksrc`
    /// do template quando definido; caso contrário usa o único diretório
    /// extraído ou o próprio build_dir (ignorando destdir).
    fn source_dir(build_dir: &Path, template: &Template) -> PathBuf {
        if let Some(d) = template.env.get("build_dir").or(template.env.get("wrksrc")) {
            let joined = build_dir.join(d);
            if joined.exists() {
                return joined;
            }
        }

        let entries: Vec<_> = std::fs::read_dir(build_dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().ok().map(|t| t.is_dir()).unwrap_or(false))
            .filter(|e| e.file_name() != "destdir")
            .collect();

        if entries.len() == 1 {
            entries[0].path()
        } else {
            build_dir.to_path_buf()
        }
    }

    /// Execute the actual build on the host (no chroot). Opt-in via
    /// XBPS_SRC_HOST_BUILD=1. Runs scripts with cwd = source dir and
    /// DESTDIR/FILESDIR exported; intended for smoke tests on Ubuntu.
    async fn do_build_host(
        &self,
        template: &Template,
        build_dir: &Path,
        destdir: &Path,
        filesdir: &Path,
    ) -> Result<()> {
        let env = self.build_env(template, destdir, filesdir);

        // Download + extract sources directly on the host.
        for source in &template.sources {
            let filename = source
                .filename
                .as_deref()
                .unwrap_or_else(|| source.url.split('/').last().unwrap_or("source"));
            let dest = self.config.host_dir.join("sources").join(filename);
            std::fs::create_dir_all(dest.parent().unwrap())?;
            if !dest.exists() {
                info!("Downloading {} from {}", filename, source.url);
                self.download_file(&source.url, &dest).await?;
                if let Some(checksum) = &source.checksum {
                    self.verify_checksum(&dest, checksum)?;
                }
            }
            if self.is_archive(filename) {
                self.extract_archive_host(&dest, build_dir)?;
            } else {
                let target = build_dir.join(filename);
                std::fs::copy(&dest, &target)?;
            }
        }

        let src_dir = Self::source_dir(build_dir, template);
        let run = |cmd: &str| -> Result<()> {
            let mut command = std::process::Command::new("sh");
            command.arg("-c").arg(cmd).current_dir(&src_dir);
            for (k, v) in &env {
                command.env(k, v);
            }
            let output = command
                .output()
                .with_context(|| format!("Failed to spawn: {}", cmd))?;
            if !output.status.success() {
                anyhow::bail!(
                    "Host script failed: {}\nstdout: {}\nstderr: {}",
                    cmd,
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            Ok(())
        };

        if let Some(ref script) = template.pre_build {
            run(&Self::phase_script("pre_build", script))?;
        }
        if let Some(ref script) = template.env.get("func_do_configure") {
            run(&Self::phase_script("do_configure", script))?;
        } else {
            self.run_build_style_host_configure(template, &src_dir, &env)?;
        }
        if let Some(ref script) = template.env.get("func_do_build") {
            run(&Self::phase_script("do_build", script))?;
        } else {
            self.run_build_style_host_build(template, &src_dir, &env)?;
        }
        if let Some(ref script) = template.env.get("func_do_install") {
            run(&Self::phase_script("do_install", script))?;
        } else {
            self.run_build_style_host_install(template, &src_dir, destdir, &env)?;
        }
        // Phase 4: post_install (preserved as template.post_install by the parser).
        if let Some(ref script) = template.post_install {
            run(&Self::phase_script("post_install", script))?;
        }
        if let Some(ref script) = template.post_build {
            run(&Self::phase_script("post_build", script))?;
        }

        Ok(())
    }

    /// Extract an archive on the host using the system tar.
    fn extract_archive_host(&self, archive: &Path, dest: &Path) -> Result<()> {
        std::fs::create_dir_all(dest)?;
        let ext = archive.extension().and_then(|e| e.to_str()).unwrap_or("");
        let cmd = match ext {
            "gz" | "tgz" => format!("tar -xzf {} -C {}", archive.display(), dest.display()),
            "xz" | "txz" => format!("tar -xJf {} -C {}", archive.display(), dest.display()),
            "bz2" | "tbz2" => format!("tar -xjf {} -C {}", archive.display(), dest.display()),
            "zst" | "tzst" => format!("tar --zstd -xf {} -C {}", archive.display(), dest.display()),
            "tar" => format!("tar -xf {} -C {}", archive.display(), dest.display()),
            "zip" => format!("unzip -o {} -d {}", archive.display(), dest.display()),
            _ => anyhow::bail!("Unsupported archive format: {}", ext),
        };
        let mut command = std::process::Command::new("sh");
        command.arg("-c").arg(cmd.as_str());
        let output = command
            .output()
            .with_context(|| format!("Failed to extract {}", archive.display()))?;
        if !output.status.success() {
            anyhow::bail!(
                "Extract failed: {}\nstderr: {}",
                cmd,
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Ok(())
    }

    /// Execute the actual build, dispatching to host or chroot.
    async fn do_build(&self, template: &Template) -> Result<()> {
        let build_dir = self.config.build_dir.join(&template.pkgname);
        std::fs::create_dir_all(&build_dir)?;
        // Absolutize the build dir so that DESTDIR (exported to do_* scripts,
        // which run with cwd = src_dir) and the destdir argument passed to
        // xbps-create (which runs with cwd = repo_dir) both resolve to the same
        // real directory regardless of each child process's working directory.
        let build_dir = std::fs::canonicalize(&build_dir)
            .with_context(|| format!("failed to resolve build dir: {}", build_dir.display()))?;
        let destdir = build_dir.join("destdir");
        std::fs::create_dir_all(&destdir)?;
        let filesdir = template
            .file_path
            .parent()
            .unwrap_or(Path::new("."))
            .join("files");

        if self.is_host_build() {
            self.do_build_host(template, &build_dir, &destdir, &filesdir)
                .await?;
        } else {
            let chroot_config = ChrootConfig {
                build_dir: build_dir.clone(),
                host_dir: self.config.host_dir.clone(),
                repo_dir: self.config.repo_dir.clone(),
                target: self.config.target.clone(),
                arch: self.config.arch.clone(),
                template: template.clone(),
            };
            let mut chroot = Chroot::new(chroot_config).await?;
            self.do_build_chroot(&mut chroot, template, &destdir, &filesdir)
                .await?;
        }

        // Create package from destdir (host side).
        self.create_package_host(template, &destdir).await?;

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
            let filename = source
                .filename
                .as_deref()
                .unwrap_or_else(|| url.split('/').last().unwrap_or("source"));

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
                self.extract_archive(&dest, &chroot.config.build_dir)
                    .await?;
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
            anyhow::bail!(
                "Checksum mismatch for {}: expected {}, got {}",
                file.display(),
                expected,
                actual
            );
        }
        Ok(())
    }

    /// Check if file is an archive
    fn is_archive(&self, filename: &str) -> bool {
        filename.ends_with(".tar.gz")
            || filename.ends_with(".tgz")
            || filename.ends_with(".tar.xz")
            || filename.ends_with(".txz")
            || filename.ends_with(".tar.bz2")
            || filename.ends_with(".tbz2")
            || filename.ends_with(".tar.zst")
            || filename.ends_with(".tar")
            || filename.ends_with(".zip")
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

    /// Build-style: configure step only. No-op for styles that fold configure
    /// into the build step, for "meta" packages, and when a `do_*` override
    /// handles the phase.
    async fn run_build_style_configure(
        &self,
        chroot: &Chroot,
        template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");
        match style {
            "meta" => Ok(()),
            "gnu" | "gnu-configure" | "configure" => {
                let configure = template
                    .configure_script
                    .as_deref()
                    .unwrap_or("./configure");
                let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
                let mut args: Vec<String> = vec![
                    format!("--prefix={}", prefix),
                    "--sysconfdir=/etc".to_string(),
                    "--localstatedir=/var".to_string(),
                    "--disable-static".to_string(),
                ];
                if let Some(ref target) = self.config.target {
                    args.push(format!("--host={}", target));
                    args.push(format!("--build={}", target));
                }
                // configure_args from template.env (parser stores unknown fields there).
                if let Some(ca) = template.env.get("configure_args") {
                    for a in ca.split_whitespace() {
                        args.push(a.to_string());
                    }
                }
                let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                chroot.run_command(configure, &args_ref).await?;
                Ok(())
            }
            "meson" => {
                let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
                let bdir = chroot.config.build_dir.join("build");
                let mut args: Vec<String> = vec![
                    "setup".to_string(),
                    bdir.to_string_lossy().to_string(),
                    format!("--prefix={}", prefix),
                    "--libdir=lib".to_string(),
                    "--buildtype=release".to_string(),
                    src_dir.to_string_lossy().to_string(),
                ];
                if let Some(ca) = template.env.get("configure_args") {
                    for a in ca.split_whitespace() {
                        args.push(a.to_string());
                    }
                }
                let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                chroot.run_command("meson", &args_ref).await?;
                Ok(())
            }
            "cmake" => {
                let bdir = chroot.config.build_dir.join("build");
                let mut args = vec![
                    "-B".to_string(),
                    bdir.to_string_lossy().to_string(),
                    "-S".to_string(),
                    src_dir.to_string_lossy().to_string(),
                    format!(
                        "-DCMAKE_INSTALL_PREFIX={}",
                        template.build_prefix.as_deref().unwrap_or("/usr")
                    ),
                    "-DCMAKE_BUILD_TYPE=Release".to_string(),
                ];
                if let Some(ca) = template.env.get("configure_args") {
                    for a in ca.split_whitespace() {
                        args.push(a.to_string());
                    }
                }
                let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                chroot.run_command("cmake", &args_ref).await?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Build-style: compile step only.
    async fn run_build_style_build(
        &self,
        chroot: &Chroot,
        template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");
        let jobs = self.config.jobs.to_string();
        match style {
            "meta" => Ok(()),
            "gnu" | "gnu-configure" | "configure" | "make" | "linux" | "custom" => {
                let target = template
                    .env
                    .get("make_build_target")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                // -j comes from MAKEFLAGS (build_env); make_build_args/make_build_target
                // are injected via template.env.
                let cmd = format!("make ${{make_build_args}} {}", target);
                chroot.run_shell(&cmd).await?;
                Ok(())
            }
            "meson" => {
                let bdir = chroot.config.build_dir.join("build");
                chroot
                    .run_command("ninja", &["-C", bdir.to_str().unwrap(), "-j", &jobs])
                    .await?;
                Ok(())
            }
            "cmake" => self.run_cmake_build(chroot, template, src_dir).await,
            "cargo" => self.run_cargo_build(chroot, template, src_dir).await,
            "go" => self.run_go_build(chroot, template, src_dir).await,
            "python" | "python3" => self.run_python_build(chroot, template, src_dir).await,
            "perl" => self.run_perl_build(chroot, template, src_dir).await,
            _ => Ok(()),
        }
    }

    /// Build-style: install step into DESTDIR.
    async fn run_build_style_install(
        &self,
        chroot: &Chroot,
        template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");
        match style {
            "meta" => Ok(()),
            "gnu" | "gnu-configure" | "configure" | "make" | "linux" | "custom" => {
                if let Some(ref mic) = template.make_install_cmd {
                    chroot.run_shell(mic).await?;
                } else {
                    let target = template
                        .env
                        .get("make_install_target")
                        .map(|s| s.as_str())
                        .unwrap_or("install");
                    let cmd = format!("make ${{make_install_args}} {}", target);
                    chroot.run_shell(&cmd).await?;
                }
                Ok(())
            }
            "meson" => {
                let bdir = chroot.config.build_dir.join("build");
                chroot
                    .run_command("ninja", &["-C", bdir.to_str().unwrap(), "install"])
                    .await?;
                Ok(())
            }
            "cmake" => self.run_cmake_install(chroot, template, src_dir).await,
            "cargo" => self.run_cargo_install(chroot, template, src_dir).await,
            "go" => self.run_go_install(chroot, template, src_dir).await,
            "python" | "python3" => self.run_python_install(chroot, template, src_dir).await,
            "perl" => self.run_perl_install(chroot, template, src_dir).await,
            _ => Ok(()),
        }
    }

    /// Host build-style: configure step (opt-in host path, no chroot).
    fn run_build_style_host_configure(
        &self,
        template: &Template,
        src_dir: &Path,
        env: &[(String, String)],
    ) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");
        match style {
            "meta" => Ok(()),
            "gnu" | "gnu-configure" | "configure" => {
                let configure = template
                    .configure_script
                    .as_deref()
                    .unwrap_or("./configure");
                let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
                let mut args: Vec<String> = vec![
                    format!("--prefix={}", prefix),
                    "--sysconfdir=/etc".to_string(),
                    "--localstatedir=/var".to_string(),
                    "--disable-static".to_string(),
                ];
                if let Some(ca) = template.env.get("configure_args") {
                    for a in ca.split_whitespace() {
                        args.push(a.to_string());
                    }
                }
                Self::host_run(&format!("{} {}", configure, args.join(" ")), src_dir, env)
            }
            "meson" => {
                let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
                let mut args: Vec<String> = vec![
                    "setup".to_string(),
                    format!("--prefix={}", prefix),
                    "--libdir=lib".to_string(),
                    "--buildtype=release".to_string(),
                ];
                if let Some(ca) = template.env.get("configure_args") {
                    for a in ca.split_whitespace() {
                        args.push(a.to_string());
                    }
                }
                Self::host_run(&format!("meson {}", args.join(" ")), src_dir, env)
            }
            _ => Ok(()),
        }
    }

    /// Host build-style: compile step (opt-in host path, no chroot).
    fn run_build_style_host_build(
        &self,
        template: &Template,
        src_dir: &Path,
        env: &[(String, String)],
    ) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");
        match style {
            "meta" => Ok(()),
            "gnu" | "gnu-configure" | "configure" | "make" | "linux" | "custom" => {
                let target = template
                    .env
                    .get("make_build_target")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let cmd = format!("make ${{make_build_args}} {}", target);
                Self::host_run(&cmd, src_dir, env)
            }
            "meson" => Self::host_run("ninja", src_dir, env),
            "cmake" | "cargo" | "go" | "python" | "python3" | "perl" => {
                // Not implemented for the smoke host path; do_* overrides cover it.
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Host build-style: install step into DESTDIR (opt-in host path).
    fn run_build_style_host_install(
        &self,
        template: &Template,
        src_dir: &Path,
        _destdir: &Path,
        env: &[(String, String)],
    ) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");
        match style {
            "meta" => Ok(()),
            "gnu" | "gnu-configure" | "configure" | "make" | "linux" | "custom" => {
                let cmd = if let Some(ref mic) = template.make_install_cmd {
                    mic.clone()
                } else {
                    let target = template
                        .env
                        .get("make_install_target")
                        .map(|s| s.as_str())
                        .unwrap_or("install");
                    format!("make ${{make_install_args}} {}", target)
                };
                Self::host_run(&cmd, src_dir, env)
            }
            "meson" => Self::host_run("ninja install", src_dir, env),
            "cmake" | "cargo" | "go" | "python" | "python3" | "perl" => Ok(()),
            _ => Ok(()),
        }
    }

    /// Run a command on the host with cwd = src_dir and the build env exported.
    fn host_run(cmd: &str, cwd: &Path, env: &[(String, String)]) -> Result<()> {
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg(cmd).current_dir(cwd);
        for (k, v) in env {
            c.env(k, v);
        }
        let out = c
            .output()
            .with_context(|| format!("host command failed to spawn: {}", cmd))?;
        if !out.status.success() {
            anyhow::bail!(
                "host command failed: {}\nstderr: {}",
                cmd,
                String::from_utf8_lossy(&out.stderr)
            );
        }
        Ok(())
    }

    /// Run CMake build (configure is handled by run_build_style_configure).
    async fn run_cmake_build(
        &self,
        chroot: &Chroot,
        _template: &Template,
        _src_dir: &Path,
    ) -> Result<()> {
        let build_dir = chroot.config.build_dir.join("build");
        chroot
            .run_command(
                "cmake",
                &[
                    "--build",
                    build_dir.to_str().unwrap(),
                    "--",
                    "-j",
                    &self.config.jobs.to_string(),
                ],
            )
            .await?;
        Ok(())
    }

    /// Run CMake install into DESTDIR.
    async fn run_cmake_install(
        &self,
        chroot: &Chroot,
        _template: &Template,
        _src_dir: &Path,
    ) -> Result<()> {
        let build_dir = chroot.config.build_dir.join("build");
        chroot
            .run_command("cmake", &["--install", build_dir.to_str().unwrap()])
            .await?;
        Ok(())
    }

    /// Run Cargo build (Rust)
    async fn run_cargo_build(
        &self,
        chroot: &Chroot,
        _template: &Template,
        _src_dir: &Path,
    ) -> Result<()> {
        let profile = if chroot
            .config
            .template
            .options
            .contains(&"debug".to_string())
        {
            "dev"
        } else {
            "release"
        };
        chroot
            .run_command("cargo", &["build", "--locked", "--profile", profile])
            .await?;
        Ok(())
    }

    /// Run Cargo install into DESTDIR.
    async fn run_cargo_install(
        &self,
        chroot: &Chroot,
        _template: &Template,
        _src_dir: &Path,
    ) -> Result<()> {
        let destdir = chroot.config.build_dir.join("destdir");
        let install_cmd = format!(
            "cargo install --locked --root {} --path .",
            destdir.display()
        );
        chroot.run_shell(&install_cmd).await?;
        Ok(())
    }

    /// Run Go build
    async fn run_go_build(
        &self,
        chroot: &Chroot,
        _template: &Template,
        _src_dir: &Path,
    ) -> Result<()> {
        chroot.run_command("go", &["build", "-v", "./..."]).await?;
        Ok(())
    }

    /// Run Go install into DESTDIR/usr/bin.
    async fn run_go_install(
        &self,
        chroot: &Chroot,
        _template: &Template,
        _src_dir: &Path,
    ) -> Result<()> {
        let destdir = chroot.config.build_dir.join("destdir");
        let gobin = destdir.join("usr/bin");
        chroot
            .run_shell(&format!(
                "mkdir -p {} && GOBIN={} go install -v ./...",
                gobin.display(),
                gobin.display()
            ))
            .await?;
        Ok(())
    }

    /// Run Python build
    async fn run_python_build(
        &self,
        chroot: &Chroot,
        _template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        if src_dir.join("pyproject.toml").exists() {
            chroot
                .run_command(
                    "python3",
                    &[
                        "-m",
                        "pip",
                        "wheel",
                        "--no-build-isolation",
                        "--no-deps",
                        "-w",
                        "dist",
                        ".",
                    ],
                )
                .await?;
        } else if src_dir.join("setup.py").exists() {
            chroot
                .run_command("python3", &["setup.py", "build"])
                .await?;
        } else {
            anyhow::bail!("No Python build system found");
        }

        Ok(())
    }

    /// Run Python install into DESTDIR.
    async fn run_python_install(
        &self,
        chroot: &Chroot,
        _template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        let destdir = chroot.config.build_dir.join("destdir");
        if src_dir.join("pyproject.toml").exists() {
            chroot
                .run_command(
                    "python3",
                    &[
                        "-m",
                        "pip",
                        "install",
                        "--no-build-isolation",
                        "--no-deps",
                        "--root",
                        destdir.to_str().unwrap(),
                        "--prefix=/usr",
                        ".",
                    ],
                )
                .await?;
        } else if src_dir.join("setup.py").exists() {
            chroot
                .run_shell(&format!(
                    "python3 setup.py install --prefix=/usr --root={}",
                    destdir.display()
                ))
                .await?;
        } else {
            anyhow::bail!("No Python build system found");
        }

        Ok(())
    }

    /// Run Perl build
    async fn run_perl_build(
        &self,
        chroot: &Chroot,
        _template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        if src_dir.join("Makefile.PL").exists() {
            chroot
                .run_command("perl", &["Makefile.PL", "INSTALLDIRS=vendor"])
                .await?;
            chroot
                .run_command("make", &["-j", &self.config.jobs.to_string()])
                .await?;
        } else if src_dir.join("Build.PL").exists() {
            chroot
                .run_command("perl", &["Build.PL", "--installdirs=vendor"])
                .await?;
            chroot.run_command("./Build", &[]).await?;
        } else {
            anyhow::bail!("No Perl build system found");
        }

        Ok(())
    }

    /// Run Perl install into DESTDIR.
    async fn run_perl_install(
        &self,
        chroot: &Chroot,
        _template: &Template,
        src_dir: &Path,
    ) -> Result<()> {
        let destdir = chroot.config.build_dir.join("destdir");
        if src_dir.join("Makefile.PL").exists() {
            chroot
                .run_shell(&format!("make install DESTDIR={}", destdir.display()))
                .await?;
        } else if src_dir.join("Build.PL").exists() {
            chroot
                .run_shell(&format!("./Build install --destdir={}", destdir.display()))
                .await?;
        } else {
            anyhow::bail!("No Perl build system found");
        }

        Ok(())
    }

    /// Create binary package using xbps-create on the HOST (not inside the chroot).
    /// Architecture comes from config.arch, falling back to "noarch".
    async fn create_package_host(&self, template: &Template, destdir: &Path) -> Result<()> {
        // xbps-create expects a single pkgver (`name-version_revision`) and
        // writes `<pkgver>.<arch>.xbps` in its current directory.
        let arch = if template.noarch {
            "noarch"
        } else {
            self.config.arch.as_deref().unwrap_or("noarch")
        };
        let pkgver = format!(
            "{}-{}_{}",
            template.pkgname, template.version, template.revision
        );
        let mut args = vec![
            "-A".to_string(),
            arch.to_string(),
            "-s".to_string(),
            template.short_desc.clone(),
            "-n".to_string(),
            pkgver.clone(),
        ];

        if !template.depends.is_empty() {
            args.push("-D".to_string());
            args.push(template.depends.join(" "));
        }
        if let Some(ref homepage) = template.homepage {
            args.push("-H".to_string());
            args.push(homepage.clone());
        }
        if !template.license.is_empty() {
            args.push("-l".to_string());
            args.push(template.license.join(","));
        }
        if let Some(ref maintainer) = template.maintainer {
            args.push("-m".to_string());
            args.push(maintainer.clone());
        }
        if !template.provides.is_empty() {
            args.push("-P".to_string());
            args.push(template.provides.join(" "));
        }
        if !template.conflicts.is_empty() {
            args.push("-C".to_string());
            args.push(template.conflicts.join(" "));
        }
        if !template.replaces.is_empty() {
            args.push("-R".to_string());
            args.push(template.replaces.join(" "));
        }
        args.push(destdir.to_string_lossy().to_string());

        // Run xbps-create on the HOST; it writes `<pkgver>.<arch>.xbps` into
        // its current directory (the repo dir).
        std::fs::create_dir_all(&self.config.repo_dir)?;
        let output = std::process::Command::new("xbps-create")
            .args(&args)
            .current_dir(&self.config.repo_dir)
            .output()
            .with_context(|| "Failed to spawn host xbps-create")?;
        if !output.status.success() {
            anyhow::bail!(
                "host xbps-create failed:\nstdout: {}\nstderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let produced = self.config.repo_dir.join(format!("{pkgver}.{arch}.xbps"));
        if !produced.exists() {
            anyhow::bail!("xbps-create did not produce the expected package file");
        }

        info!("Created package: {}", produced.display());
        Ok(())
    }

    /// Build all packages in a category
    pub async fn build_category(&self, category: &str, force: bool) -> Result<()> {
        let templates = self.parser.find_templates()?;

        for template_path in templates {
            let template = self.parser.parse(&template_path)?;
            if template.category == category {
                self.build_package(&template.pkgname, force, false, false)
                    .await?;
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

    fn build_dep_graph_recursive(
        &self,
        template: &Template,
        visited: &mut HashSet<String>,
    ) -> Result<()> {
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

    fn build_json_node(
        &self,
        node: &DepNode,
        reverse: bool,
        output: &mut serde_json::Map<String, serde_json::Value>,
    ) {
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
        output.insert(
            "package".to_string(),
            serde_json::Value::String(node.pkgname.clone()),
        );
        output.insert(
            "dependencies".to_string(),
            serde_json::Value::Array(children),
        );
    }

    /// Update checksums for a package
    pub async fn update_checksums(&self, package: &str) -> Result<()> {
        let template = self.load_template(package).await?;

        // Download sources and compute checksums
        let mut new_checksums = Vec::new();
        for source in &template.sources {
            let filename = source
                .filename
                .as_deref()
                .unwrap_or_else(|| source.url.split('/').last().unwrap_or("source"));
            let dest = self.config.host_dir.join("sources").join(filename);

            if !dest.exists() {
                self.download_file(&source.url, &dest).await?;
            }

            let checksum = self.compute_sha256(&dest)?;
            new_checksums.push(checksum);
        }

        // Update template file
        self.update_template_checksums(&template, &new_checksums)
            .await?;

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
    async fn update_template_checksums(
        &self,
        template: &Template,
        checksums: &[String],
    ) -> Result<()> {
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
                // Runtime dependencies must precede the package that needs them,
                // otherwise a meta-package such as base-system/base-files could
                // be emitted before its runtime payload (musl, runit, ...).
                for dep in &template.depends {
                    if all_deps.contains(dep) {
                        visit(dep, all_deps, builder, order, temp, perm)?;
                    }
                }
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

        // Iterate in a deterministic (sorted) order: `all_deps` is a HashSet,
        // so iterating it directly made the emitted build order nondeterministic
        // for independent packages.
        let mut roots: Vec<&String> = all_deps.iter().collect();
        roots.sort();
        for pkg in roots {
            if !perm.contains(pkg) {
                visit(pkg, &all_deps, self, &mut order, &mut temp, &mut perm)?;
            }
        }

        Ok(order)
    }

    fn collect_dependencies(
        &self,
        package: &str,
        all_deps: &mut HashSet<String>,
        visited: &mut HashSet<String>,
    ) -> Result<()> {
        if visited.contains(package) {
            return Ok(());
        }
        visited.insert(package.to_string());
        all_deps.insert(package.to_string());

        let template = self.load_template_sync(package)?;
        // Runtime dependencies are part of the install/build closure too. Without
        // them `compute_build_order(["base-system"])` contained only the
        // meta-package itself and none of its runtime payload (base-files,
        // musl, runit, busybox, ...).
        for dep in &template.depends {
            if !self.is_virtual_package(dep) {
                self.collect_dependencies(dep, all_deps, visited)?;
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Hermetic template tree used to exercise the dependency graph without
    /// touching the host or the real srcpkgs directory.
    struct Fixture {
        root: PathBuf,
        config: BuildConfig,
    }

    impl Fixture {
        fn new(tag: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "xbps-src-builder-test-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let templates_dir = root.join("srcpkgs");
            fs::create_dir_all(&templates_dir).unwrap();
            let config = BuildConfig {
                templates_dir,
                build_dir: root.join("builddir"),
                host_dir: root.join("hostdir"),
                repo_dir: root.join("repo"),
                jobs: 1,
                target: None,
                arch: Some("x86_64".to_string()),
                lint: false,
                keep_build_dir: false,
            };
            Fixture { root, config }
        }

        fn add_template(&self, name: &str, extra: &str) {
            let dir = self.config.templates_dir.join(name);
            fs::create_dir_all(&dir).unwrap();
            let content = format!(
                "pkgname={name}\nversion=1.0\nrevision=1\nbuild_style=meta\nshort_desc=\"{name}\"\n{extra}"
            );
            fs::write(dir.join("template"), content).unwrap();
        }

        async fn builder(&self) -> Builder {
            Builder::new(self.config.clone()).await.unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[tokio::test]
    async fn build_order_includes_runtime_dependencies() {
        let fx = Fixture::new("runtime-deps");
        fx.add_template("app", "depends=\"libfoo libbar\"\n");
        fx.add_template("libfoo", "depends=\"libbase\"\n");
        fx.add_template("libbar", "");
        fx.add_template("libbase", "");
        let builder = fx.builder().await;
        let order = builder
            .compute_build_order(&["app".to_string()])
            .await
            .unwrap();
        assert_eq!(order, vec!["libbase", "libfoo", "libbar", "app"]);
    }

    #[tokio::test]
    async fn build_order_is_deterministic() {
        let fx = Fixture::new("deterministic");
        for name in ["a", "b", "c", "d"] {
            fx.add_template(name, "");
        }
        let builder = fx.builder().await;
        let packages: Vec<String> = ["d", "c", "b", "a"].iter().map(|s| s.to_string()).collect();
        let first = builder.compute_build_order(&packages).await.unwrap();
        let second = builder.compute_build_order(&packages).await.unwrap();
        assert_eq!(first, second);
        assert_eq!(first, vec!["a", "b", "c", "d"]);
    }

    #[tokio::test]
    async fn host_toolchain_dependencies_are_not_scheduled() {
        let fx = Fixture::new("host-tools");
        fx.add_template("app", "hostmakedepends=\"gcc make\"\n");
        let builder = fx.builder().await;
        let order = builder
            .compute_build_order(&["app".to_string()])
            .await
            .unwrap();
        assert_eq!(order, vec!["app"]);
    }

    #[tokio::test]
    async fn target_libc_and_base_packages_are_not_virtual() {
        let fx = Fixture::new("virtuals");
        let builder = fx.builder().await;
        for name in [
            "musl",
            "glibc",
            "base-files",
            "base-system",
            "linux-headers",
        ] {
            assert!(
                !builder.is_virtual_package(name),
                "{name} is a target package and must be buildable"
            );
        }
        for name in ["gcc", "make", "python3"] {
            assert!(builder.is_virtual_package(name), "{name} is host-provided");
        }
    }

    #[tokio::test]
    async fn circular_runtime_dependencies_are_detected() {
        let fx = Fixture::new("cycle");
        fx.add_template("a", "depends=\"b\"\n");
        fx.add_template("b", "depends=\"a\"\n");
        let builder = fx.builder().await;
        let err = builder
            .compute_build_order(&["a".to_string()])
            .await
            .unwrap_err();
        assert!(
            format!("{err:#}").contains("Circular dependency"),
            "{err:#}"
        );
    }

    #[tokio::test]
    async fn deps_only_still_processes_dependencies() {
        let fx = Fixture::new("deps-only");
        fx.add_template("app", "makedepends=\"missing-dep\"\n");
        let builder = fx.builder().await;
        // Previously `deps_only` returned before resolving dependencies, so this
        // used to succeed without ever noticing the missing build dependency.
        let err = builder
            .build_package("app", false, false, true)
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("missing-dep"), "{err:#}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn host_build_invokes_parsed_phase_functions() {
        let fx = Fixture::new("phase-invocation");
        fx.add_template(
            "app",
            concat!(
                "pre_build() {\n    printf pre > pre-build-ran\n}\n",
                "do_configure() {\n    printf configure > configure-ran\n}\n",
                "do_build() {\n    printf build > build-ran\n}\n",
                "do_install() {\n",
                "    install -d \"$DESTDIR/usr/bin\"\n",
                "    printf installed > \"$DESTDIR/usr/bin/app\"\n",
                "}\n",
                "post_install() {\n    printf post > \"$DESTDIR/post-install-ran\"\n}\n",
                "post_build() {\n    printf post > post-build-ran\n}\n",
            ),
        );
        let builder = fx.builder().await;
        let template = builder.load_template("app").await.unwrap();
        let build_dir = fx.config.build_dir.join("app");
        let destdir = build_dir.join("destdir");
        let filesdir = fx.config.templates_dir.join("app/files");
        fs::create_dir_all(&destdir).unwrap();

        builder
            .do_build_host(&template, &build_dir, &destdir, &filesdir)
            .await
            .unwrap();

        for marker in [
            "pre-build-ran",
            "configure-ran",
            "build-ran",
            "post-build-ran",
        ] {
            assert!(build_dir.join(marker).is_file(), "missing {marker}");
        }
        assert_eq!(
            fs::read_to_string(destdir.join("usr/bin/app")).unwrap(),
            "installed"
        );
        assert_eq!(
            fs::read_to_string(destdir.join("post-install-ran")).unwrap(),
            "post"
        );
    }

    #[tokio::test]
    async fn phase_environment_exports_make_and_runtime_vars() {
        let fx = Fixture::new("build-env");
        let builder = fx.builder().await;
        let template = Template::default();
        let env = builder.build_env(
            &template,
            Path::new("/tmp/destdir"),
            Path::new("/tmp/filesdir"),
        );
        let get = |key: &str| env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        assert_eq!(get("MAKE"), Some("make"));
        assert_eq!(get("MAKEJOBS"), Some("-j1"));
        assert_eq!(get("MAKEFLAGS"), Some("-j1"));
        assert_eq!(get("JOBS"), Some("1"));
        assert_eq!(get("DESTDIR"), Some("/tmp/destdir"));
        assert_eq!(get("FILESDIR"), Some("/tmp/filesdir"));
    }
}
