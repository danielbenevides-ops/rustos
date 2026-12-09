// Windows-compatible package builder
// Runs build steps directly without chroot

use anyhow::{bail, Context, Result};
use bzip2::read::BzDecoder;
use flate2::read::GzDecoder;
use hex;
use reqwest::blocking::Client;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tar::Archive;
use tracing::{error, info, warn};
use xz2::read::XzDecoder;
use zstd::stream::read::Decoder as ZstdDecoder;

#[derive(Debug, Clone)]
struct Template {
    pkgname: String,
    version: String,
    revision: String,
    build_style: Option<String>,
    configure_script: Option<String>,
    configure_args: Vec<String>,
    make_build_args: Vec<String>,
    make_install_cmd: Option<String>,
    build_prefix: Option<String>,
    sources: Vec<Source>,
    patches: Vec<Patch>,
    hostmakedepends: Vec<String>,
    makedepends: Vec<String>,
    depends: Vec<String>,
    pre_build: Option<String>,
    build_script: Option<String>,
    post_build: Option<String>,
    build_dir: Option<String>,
    license: String,
    short_desc: String,
    maintainer: String,
    homepage: String,
}

#[derive(Debug, Clone)]
struct Source {
    url: String,
    filename: Option<String>,
    checksum: Option<String>,
}

#[derive(Debug, Clone)]
struct Patch {
    filename: String,
    checksum: Option<String>,
    strip: u32,
}

#[derive(Debug, Clone)]
struct BuildConfig {
    templates_dir: PathBuf,
    build_dir: PathBuf,
    host_dir: PathBuf,
    repo_dir: PathBuf,
    distfiles_dir: PathBuf,
    jobs: usize,
    target: Option<String>,
    arch: Option<String>,
    lint: bool,
    keep_build_dir: bool,
    cross_build: bool,
    host_triplet: Option<String>,
    target_triplet: Option<String>,
}

struct PackageBuilder {
    config: BuildConfig,
    templates: HashMap<String, Template>,
    client: Client,
}

impl PackageBuilder {
    fn new(config: BuildConfig) -> Result<Self> {
        fs::create_dir_all(&config.build_dir)?;
        fs::create_dir_all(&config.host_dir)?;
        fs::create_dir_all(&config.repo_dir)?;
        fs::create_dir_all(&config.distfiles_dir)?;

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()?;

        Ok(Self {
            config,
            templates: HashMap::new(),
            client,
        })
    }

    fn load_template(&mut self, name: &str) -> Result<Template> {
        if let Some(t) = self.templates.get(name) {
            return Ok(t.clone());
        }

        let template_path = self.config.templates_dir.join(name).join("template");
        let content = fs::read_to_string(&template_path)
            .context(format!("Failed to read template for {}", name))?;

        let template = self.parse_template(&content)?;
        self.templates.insert(name.to_string(), template.clone());
        Ok(template)
    }

    fn parse_template(&self, content: &str) -> Result<Template> {
        let mut template = Template {
            pkgname: String::new(),
            version: String::new(),
            revision: "1".to_string(),
            build_style: None,
            configure_script: None,
            configure_args: Vec::new(),
            make_build_args: Vec::new(),
            make_install_cmd: None,
            build_prefix: None,
            sources: Vec::new(),
            patches: Vec::new(),
            hostmakedepends: Vec::new(),
            makedepends: Vec::new(),
            depends: Vec::new(),
            pre_build: None,
            build_script: None,
            post_build: None,
            build_dir: None,
            license: String::new(),
            short_desc: String::new(),
            maintainer: String::new(),
            homepage: String::new(),
        };

        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let value = line[eq_pos + 1..].trim().trim_matches('"');
                match key {
                    "pkgname" => template.pkgname = value.to_string(),
                    "version" => template.version = value.to_string(),
                    "revision" => template.revision = value.to_string(),
                    "build_style" => template.build_style = Some(value.to_string()),
                    "configure_script" => template.configure_script = Some(value.to_string()),
                    "configure_args" => {
                        template.configure_args = value.split_whitespace().map(|s| s.to_string()).collect()
                    }
                    "make_build_args" => {
                        template.make_build_args = value.split_whitespace().map(|s| s.to_string()).collect()
                    }
                    "make_install_cmd" => template.make_install_cmd = Some(value.to_string()),
                    "build_prefix" => template.build_prefix = Some(value.to_string()),
                    "hostmakedepends" => {
                        template.hostmakedepends = value.split_whitespace().map(|s| s.to_string()).collect()
                    }
                    "makedepends" => template.makedepends = value.split_whitespace().map(|s| s.to_string()).collect(),
                    "depends" => template.depends = value.split_whitespace().map(|s| s.to_string()).collect(),
                    "license" => template.license = value.to_string(),
                    "short_desc" => template.short_desc = value.to_string(),
                    "maintainer" => template.maintainer = value.to_string(),
                    "homepage" => template.homepage = value.to_string(),
                    "distfiles" => {
                        for url in value.split_whitespace() {
                            template.sources.push(Source {
                                url: url.to_string(),
                                filename: None,
                                checksum: None,
                            });
                        }
                    }
                    "checksum" => {
                        if let Some(last) = template.sources.last_mut() {
                            last.checksum = Some(value.to_string());
                        }
                    }
                    "patches" => {
                        for patch in value.split_whitespace() {
                            template.patches.push(Patch {
                                filename: patch.to_string(),
                                checksum: None,
                                strip: 1,
                            });
                        }
                    }
                    "patch_strip" => {
                        if let Some(last) = template.patches.last_mut() {
                            last.strip = value.parse().unwrap_or(1);
                        }
                    }
                    "patch_checksum" => {
                        if let Some(last) = template.patches.last_mut() {
                            last.checksum = Some(value.to_string());
                        }
                    }
                    "pre_build" => template.pre_build = Some(value.to_string()),
                    "build_script" => template.build_script = Some(value.to_string()),
                    "post_build" => template.post_build = Some(value.to_string()),
                    "build_dir" => template.build_dir = Some(value.to_string()),
                    _ => {}
                }
            }
        }

        Ok(template)
    }

    fn build_package(&mut self, name: &str, force: bool) -> Result<()> {
        info!("Building package: {}", name);

        let template = self.load_template(name)?;

        if !force && self.is_package_built(name)? {
            info!("Package {} already built, skipping", name);
            return Ok(());
        }

        // Build dependencies first
        self.build_dependencies(&template)?;

        // Download and verify sources
        self.download_sources(&template)?;

        // Extract sources
        let src_dir = self.extract_sources(&template)?;

        // Apply patches
        self.apply_patches(&template, &src_dir)?;

        // Build the package
        self.do_build(&template, &src_dir)?;

        info!("Successfully built: {}", name);
        Ok(())
    }

    fn build_dependencies(&mut self, template: &Template) -> Result<()> {
        let mut all_deps = Vec::new();
        all_deps.extend(template.hostmakedepends.clone());
        all_deps.extend(template.makedepends.clone());

        for dep in all_deps {
            // Skip virtual packages
            if self.is_virtual_package(&dep) {
                continue;
            }
            if self.is_package_built(&dep)? {
                continue;
            }
            info!("Building dependency: {}", dep);
            self.build_package(&dep, false)?;
        }
        Ok(())
    }

    fn is_virtual_package(&self, name: &str) -> bool {
        let virtual_pkgs = [
            "base-files", "base-system", "filesystem", "glibc", "linux-headers",
            "musl", "gcc", "binutils", "make", "pkg-config", "perl", "python3",
        ];
        virtual_pkgs.contains(&name)
    }

    fn is_package_built(&mut self, name: &str) -> Result<bool> {
        let template = self.load_template(name)?;
        let pkg_file = self.config.repo_dir.join(format!("{}-{}-{}.xbps", template.pkgname, template.version, template.revision));
        Ok(pkg_file.exists())
    }

    fn substitute_vars(&self, template: &Template, s: &str) -> String {
        s.replace("${version}", &template.version)
         .replace("${pkgname}", &template.pkgname)
         .replace("${revision}", &template.revision)
    }

    fn download_sources(&self, template: &Template) -> Result<()> {
        for source in &template.sources {
            let url = self.substitute_vars(template, &source.url);
            let filename = source.filename.clone().unwrap_or_else(|| {
                url.split('/').last().unwrap_or("source").to_string()
            });
            let dest = self.config.distfiles_dir.join(&filename);

            if dest.exists() {
                if let Some(checksum) = &source.checksum {
                    if self.verify_checksum(&dest, checksum)? {
                        info!("Source {} already exists and checksum matches", filename);
                        continue;
                    } else {
                        warn!("Source {} exists but checksum mismatch, re-downloading", filename);
                        fs::remove_file(&dest)?;
                    }
                } else {
                    info!("Source {} already exists, skipping", filename);
                    continue;
                }
            }

            info!("Downloading {} from {}", filename, url);
            info!("Template version: {}, pkgname: {}", template.version, template.pkgname);
            let mut response = self.client.get(&url).send()
                .context(format!("Failed to download {}", url))?;

            if !response.status().is_success() {
                bail!("Failed to download {}: HTTP {}", url, response.status());
            }

            let mut file = fs::File::create(&dest)?;
            let mut content = Vec::new();
            response.read_to_end(&mut content)?;
            file.write_all(&content)?;

            if let Some(checksum) = &source.checksum {
                if !self.verify_checksum(&dest, checksum)? {
                    fs::remove_file(&dest)?;
                    bail!("Checksum mismatch for {}", filename);
                }
            }
        }

        // Download patches
        for patch in &template.patches {
            let dest = self.config.distfiles_dir.join(&patch.filename);
            if dest.exists() {
                if let Some(checksum) = &patch.checksum {
                    if self.verify_checksum(&dest, checksum)? {
                        continue;
                    } else {
                        fs::remove_file(&dest)?;
                    }
                } else {
                    continue;
                }
            }

            // Try to find patch in template directory
            let patch_path = self.config.templates_dir.join(&template.pkgname).join(&patch.filename);
            if patch_path.exists() {
                fs::copy(&patch_path, &dest)?;
            } else {
                // Try downloading from common patch URLs
                let urls = [
                    format!("https://git.voidlinux.org/void-packages/raw/commit/{}/{}", template.pkgname, patch.filename),
                    format!("https://github.com/void-linux/void-packages/raw/master/srcpkgs/{}/{}", template.pkgname, patch.filename),
                ];
                let mut downloaded = false;
                for url in &urls {
                    info!("Trying to download patch from {}", url);
                    if let Ok(mut resp) = self.client.get(url).send() {
                        if resp.status().is_success() {
                            let mut file = fs::File::create(&dest)?;
                            let mut content = Vec::new();
                            resp.read_to_end(&mut content)?;
                            file.write_all(&content)?;
                            downloaded = true;
                            break;
                        }
                    }
                }
                if !downloaded {
                    bail!("Could not find patch: {}", patch.filename);
                }
            }

            if let Some(checksum) = &patch.checksum {
                if !self.verify_checksum(&dest, checksum)? {
                    fs::remove_file(&dest)?;
                    bail!("Patch checksum mismatch: {}", patch.filename);
                }
            }
        }

        Ok(())
    }

    fn verify_checksum(&self, file: &Path, expected: &str) -> Result<bool> {
        let mut file = fs::File::open(file)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0; 8192];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 { break; }
            hasher.update(&buffer[..n]);
        }
        let hash = hasher.finalize();
        let actual = hex::encode(hash);
        Ok(actual.eq_ignore_ascii_case(expected))
    }

    fn extract_sources(&self, template: &Template) -> Result<PathBuf> {
        let build_dir = self.config.build_dir.join(&template.pkgname);
        if build_dir.exists() {
            fs::remove_dir_all(&build_dir)?;
        }
        fs::create_dir_all(&build_dir)?;

        let mut extracted_dirs = Vec::new();

        for source in &template.sources {
            let filename = source.filename.clone().unwrap_or_else(|| {
                source.url.split('/').last().unwrap_or("source").to_string()
            });
            let archive_path = self.config.distfiles_dir.join(&filename);

            info!("Extracting {}", filename);
            let file = fs::File::open(&archive_path)?;
            let mut reader: Box<dyn Read> = Box::new(BufReader::new(file));

            // Determine compression type and create appropriate decoder
            let filename_lower = filename.to_lowercase();
            if filename_lower.ends_with(".tar.gz") || filename_lower.ends_with(".tgz") {
                reader = Box::new(GzDecoder::new(reader));
            } else if filename_lower.ends_with(".tar.bz2") || filename_lower.ends_with(".tbz2") {
                reader = Box::new(BzDecoder::new(reader));
            } else if filename_lower.ends_with(".tar.xz") || filename_lower.ends_with(".txz") {
                reader = Box::new(XzDecoder::new(reader));
            } else if filename_lower.ends_with(".tar.zst") || filename_lower.ends_with(".tzst") {
                reader = Box::new(ZstdDecoder::new(reader)?);
            } else if filename_lower.ends_with(".tar") {
                // No compression
            } else if filename_lower.ends_with(".gz") {
                reader = Box::new(GzDecoder::new(reader));
            } else if filename_lower.ends_with(".bz2") {
                reader = Box::new(BzDecoder::new(reader));
            } else if filename_lower.ends_with(".xz") {
                reader = Box::new(XzDecoder::new(reader));
            } else if filename_lower.ends_with(".zst") {
                reader = Box::new(ZstdDecoder::new(reader)?);
            } else if filename_lower.ends_with(".zip") {
                self.extract_zip(&archive_path, &build_dir)?;
                continue;
            }

            let mut archive = Archive::new(reader);
            archive.unpack(&build_dir)?;

            // Track extracted directories
            for entry in fs::read_dir(&build_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    extracted_dirs.push(entry.path());
                }
            }
        }

        // If there's only one extracted directory, use it as source dir
        // Otherwise use the build dir itself
        let src_dir = if extracted_dirs.len() == 1 {
            extracted_dirs[0].clone()
        } else if let Some(ref build_dir_name) = template.build_dir {
            build_dir.join(build_dir_name)
        } else {
            build_dir
        };

        Ok(src_dir)
    }

    fn extract_zip(&self, archive_path: &Path, dest: &Path) -> Result<()> {
        let file = fs::File::open(archive_path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let outpath = dest.join(file.name());
            if file.name().ends_with('/') {
                fs::create_dir_all(&outpath)?;
            } else {
                if let Some(parent) = outpath.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut outfile = fs::File::create(&outpath)?;
                std::io::copy(&mut file, &mut outfile)?;
            }
        }
        Ok(())
    }

    fn apply_patches(&self, template: &Template, src_dir: &Path) -> Result<()> {
        for patch in &template.patches {
            let patch_path = self.config.distfiles_dir.join(&patch.filename);
            if !patch_path.exists() {
                warn!("Patch file not found: {}", patch.filename);
                continue;
            }

            info!("Applying patch: {}", patch.filename);
            let output = Command::new("patch")
                .args(["-p", &patch.strip.to_string(), "-i", patch_path.to_str().unwrap()])
                .current_dir(src_dir)
                .output()?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                bail!("Failed to apply patch {}: {}", patch.filename, stderr);
            }
        }
        Ok(())
    }

    fn do_build(&mut self, template: &Template, src_dir: &Path) -> Result<()> {
        // Run pre-build script
        if let Some(ref script) = template.pre_build {
            self.run_script(src_dir, script)?;
        }

        // Run build
        if let Some(ref script) = template.build_script {
            self.run_script(src_dir, script)?;
        } else {
            self.run_build_style(src_dir, template)?;
        }

        // Run post-build script
        if let Some(ref script) = template.post_build {
            self.run_script(src_dir, script)?;
        }

        // Create package
        self.create_package(template, src_dir)?;

        Ok(())
    }

    fn run_script(&self, build_dir: &Path, script: &str) -> Result<()> {
        info!("Running script: {}", script);
        let output = Command::new("cmd")
            .args(["/C", script])
            .current_dir(build_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("Script failed with exit code: {:?}", output.status.code());
        }
        Ok(())
    }

    fn run_build_style(&self, src_dir: &Path, template: &Template) -> Result<()> {
        let style = template.build_style.as_deref().unwrap_or("custom");

        match style {
            "meta" => {
                self.run_do_install(src_dir, template)?;
            }
            "gnu" | "gnu-configure" => {
                self.run_gnu_build(src_dir, template)?;
            }
            "meson" => {
                self.run_meson_build(src_dir, template)?;
            }
            "make" => {
                self.run_make_build(src_dir, template)?;
            }
            "cargo" => {
                self.run_cargo_build(src_dir, template)?;
            }
            "cmake" => {
                self.run_cmake_build(src_dir, template)?;
            }
            _ => {
                // Custom - just run make
                self.run_make_build(src_dir, template)?;
            }
        }
        Ok(())
    }

    fn run_do_install(&self, _src_dir: &Path, _template: &Template) -> Result<()> {
        info!("Meta package - creating package structure");
        Ok(())
    }

    fn run_gnu_build(&self, src_dir: &Path, template: &Template) -> Result<()> {
        let configure = template.configure_script.as_deref().unwrap_or("./configure");
        let prefix = template.build_prefix.as_deref().unwrap_or("/usr");

        let mut args = vec![
            format!("--prefix={}", prefix),
            "--sysconfdir=/etc".to_string(),
            "--localstatedir=/var".to_string(),
            "--disable-static".to_string(),
        ];

        // Add cross-compilation flags if needed
        if self.config.cross_build {
            if let Some(host) = &self.config.host_triplet {
                args.push(format!("--host={}", host));
            }
            if let Some(target) = &self.config.target_triplet {
                args.push(format!("--target={}", target));
            }
        }

        args.extend(template.configure_args.clone());

        info!("Running configure with args: {:?}", args);
        let output = Command::new("cmd")
            .args(["/C", configure])
            .args(&args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("configure failed with exit code: {:?}", output.status.code());
        }

        // Run make
        let jobs_str = self.config.jobs.to_string();
        let make_args: Vec<&str> = if template.make_build_args.is_empty() {
            vec!["-j", &jobs_str]
        } else {
            template.make_build_args.iter().map(|s| s.as_str()).collect()
        };
        info!("Running make with args: {:?}", make_args);
        let output = Command::new("make")
            .args(&make_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("make failed with exit code: {:?}", output.status.code());
        }

        // Run make install
        let make_install = template.make_install_cmd.as_deref().unwrap_or("make install");
        info!("Running make install: {}", make_install);
        let output = Command::new("cmd")
            .args(["/C", make_install])
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("make install failed with exit code: {:?}", output.status.code());
        }

        Ok(())
    }

    fn run_meson_build(&self, src_dir: &Path, template: &Template) -> Result<()> {
        let build_dir = src_dir.join("builddir");
        let prefix = template.build_prefix.as_deref().unwrap_or("/usr");

        let mut setup_args = vec![
            "setup".to_string(),
            build_dir.to_str().unwrap().to_string(),
            format!("--prefix={}", prefix),
            "--sysconfdir=/etc".to_string(),
            "--localstatedir=/var".to_string(),
        ];

        // Add cross-compilation file if needed
        if self.config.cross_build {
            if let Some(target) = &self.config.target_triplet {
                // Create a cross file for meson
                let cross_file = src_dir.join("cross_file.meson");
                let cross_content = format!(
                    "[binaries]\nc = ['{}-gcc']\ncpp = ['{}-g++']\nar = ['{}-ar']\nstrip = ['{}-strip']\npkgconfig = ['{}-pkg-config']\n\n[host_machine]\nsystem = 'linux'\ncpu_family = 'x86_64'\ncpu = 'x86_64'\nendian = 'little'\n\n[build_machine]\nsystem = 'windows'\ncpu_family = 'x86_64'\ncpu = 'x86_64'\nendian = 'little'",
                    target, target, target, target, target
                );
                fs::write(&cross_file, cross_content)?;
                setup_args.push(format!("--cross-file={}", cross_file.display()));
            }
        }

        setup_args.extend(template.configure_args.iter().cloned());

        info!("Running meson setup with args: {:?}", setup_args);
        let output = Command::new("meson")
            .args(&setup_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("meson setup failed with exit code: {:?}", output.status.code());
        }

        let jobs_str = self.config.jobs.to_string();
        let compile_args = vec!["compile", "-C", build_dir.to_str().unwrap(), "-j", &jobs_str];
        info!("Running meson compile with args: {:?}", compile_args);
        let output = Command::new("meson")
            .args(&compile_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("meson compile failed with exit code: {:?}", output.status.code());
        }

        // Install to destdir (staging area)
        let destdir = self.config.build_dir.join(&template.pkgname).join("destdir");
        fs::create_dir_all(&destdir)?;
        let install_args = vec!["install", "-C", build_dir.to_str().unwrap(), "--destdir", destdir.to_str().unwrap()];
        info!("Running meson install with args: {:?}", install_args);
        let output = Command::new("meson")
            .args(&install_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("meson install failed with exit code: {:?}", output.status.code());
        }

        Ok(())
    }

    fn run_make_build(&self, src_dir: &Path, template: &Template) -> Result<()> {
        let jobs_str = self.config.jobs.to_string();
        let make_args: Vec<&str> = if template.make_build_args.is_empty() {
            vec!["-j", &jobs_str]
        } else {
            template.make_build_args.iter().map(|s| s.as_str()).collect()
        };
        info!("Running make with args: {:?}", make_args);
        let output = Command::new("make")
            .args(&make_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("make failed with exit code: {:?}", output.status.code());
        }

        let make_install = template.make_install_cmd.as_deref().unwrap_or("make install");
        info!("Running make install: {}", make_install);
        let output = Command::new("cmd")
            .args(["/C", make_install])
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("make install failed with exit code: {:?}", output.status.code());
        }

        Ok(())
    }

    fn run_cargo_build(&self, src_dir: &Path, template: &Template) -> Result<()> {
        let mut args = vec!["build", "--release"];
        
        if self.config.cross_build {
            if let Some(target) = &self.config.target_triplet {
                args.push("--target");
                args.push(target);
            }
        }

        args.extend(template.make_build_args.iter().map(|s| s.as_str()));

        info!("Running cargo with args: {:?}", args);
        let output = Command::new("cargo")
            .args(&args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("cargo build failed with exit code: {:?}", output.status.code());
        }

        // For cargo, we need a custom install step
        // This is a simplified version - in reality you'd need to copy binaries
        info!("Cargo build completed");
        Ok(())
    }

    fn run_cmake_build(&self, src_dir: &Path, template: &Template) -> Result<()> {
        let build_dir = src_dir.join("build");
        fs::create_dir_all(&build_dir)?;

        let prefix = template.build_prefix.as_deref().unwrap_or("/usr");
        let mut args = vec![
            "-S".to_string(),
            src_dir.to_str().unwrap().to_string(),
            "-B".to_string(),
            build_dir.to_str().unwrap().to_string(),
            format!("-DCMAKE_INSTALL_PREFIX={}", prefix),
            "-DCMAKE_BUILD_TYPE=Release".to_string(),
        ];

        if self.config.cross_build {
            if let Some(_target) = &self.config.target_triplet {
                args.push(format!("-DCMAKE_CROSSCOMPILING=ON"));
                args.push(format!("-DCMAKE_SYSTEM_NAME=Linux"));
            }
        }

        args.extend(template.configure_args.iter().cloned());

        info!("Running cmake with args: {:?}", args);
        let output = Command::new("cmake")
            .args(&args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("cmake configure failed with exit code: {:?}", output.status.code());
        }

        let jobs_str = self.config.jobs.to_string();
        let build_args = vec!["--build", build_dir.to_str().unwrap(), "-j", &jobs_str];
        info!("Running cmake build with args: {:?}", build_args);
        let output = Command::new("cmake")
            .args(&build_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("cmake build failed with exit code: {:?}", output.status.code());
        }

        let destdir = self.config.build_dir.join(&template.pkgname).join("destdir");
        fs::create_dir_all(&destdir)?;
        let install_args = vec!["--install", build_dir.to_str().unwrap(), "--prefix", prefix, "--destdir", destdir.to_str().unwrap()];
        info!("Running cmake install with args: {:?}", install_args);
        let output = Command::new("cmake")
            .args(&install_args)
            .current_dir(src_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            bail!("cmake install failed with exit code: {:?}", output.status.code());
        }

        Ok(())
    }

    fn create_package(&mut self, template: &Template, _src_dir: &Path) -> Result<()> {
        let pkg_name = format!("{}-{}-{}", template.pkgname, template.version, template.revision);
        info!("Creating package: {}", pkg_name);

        let destdir = self.config.build_dir.join(&template.pkgname).join("destdir");
        
        // If destdir doesn't exist, create a minimal one
        if !destdir.exists() {
            fs::create_dir_all(&destdir)?;
            // For meta packages or packages without DESTDIR support,
            // we create a minimal structure
            if template.build_style.as_deref() == Some("meta") {
                // Meta package - just create empty structure
            }
        }

        let pkg_file = self.config.repo_dir.join(format!("{}.xbps", pkg_name));
        
        // Create the xbps package using tar + zstd compression
        // xbps packages are tar.zst archives with metadata
        let tar_zst = self.config.repo_dir.join(format!("{}.tar.zst", pkg_name));
        
        // Create tar.zst archive
        let tar_file = fs::File::create(&tar_zst)?;
        let zstd_encoder = zstd::stream::write::Encoder::new(tar_file, 3)?;
        let mut tar_builder = tar::Builder::new(zstd_encoder);
        
        // Add files from destdir
        if destdir.exists() {
            let mut entries = Vec::new();
            self.collect_files(&destdir, &mut entries)?;
            
            for (path, rel_path) in entries {
                let mut file = fs::File::open(&path)?;
                let mut header = tar::Header::new_gnu();
                let metadata = file.metadata()?;
                header.set_size(metadata.len());
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    header.set_mode(metadata.mode());
                }
                #[cfg(windows)]
                {
                    header.set_mode(0o644);
                }
                header.set_mtime(metadata.modified()?.elapsed()?.as_secs());
                
                if rel_path.ends_with('/') {
                    header.set_entry_type(tar::EntryType::Directory);
                } else {
                    header.set_entry_type(tar::EntryType::Regular);
                }
                
                tar_builder.append_data(&mut header, &rel_path, &mut file)?;
            }
        }
        
        let zstd_encoder = tar_builder.into_inner()?;
        zstd_encoder.finish()?;

        // Create the .xbps file (which is just the tar.zst with a different extension)
        fs::rename(&tar_zst, &pkg_file)?;

        // Create package metadata (plist)
        self.create_package_metadata(template, &pkg_file)?;

        info!("Created package: {}", pkg_file.display());
        Ok(())
    }

    fn collect_files(&self, dir: &Path, entries: &mut Vec<(PathBuf, String)>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let rel_path = path.strip_prefix(dir)?.to_string_lossy().to_string();
            
            if entry.file_type()?.is_dir() {
                entries.push((path.clone(), format!("{}/", rel_path)));
                self.collect_files(&path, entries)?;
            } else {
                entries.push((path, rel_path));
            }
        }
        Ok(())
    }

    fn create_package_metadata(&self, template: &Template, pkg_file: &Path) -> Result<()> {
        // Create a simple metadata file for the package
        let meta_file = pkg_file.with_extension("xbps.metadata");
        let metadata = format!(
            "pkgname={}\nversion={}\nrevision={}\narch=x86_64\nbuild_style={}\nlicense={}\nshort_desc={}\nmaintainer={}\nhomepage={}\ndepends={}\n",
            template.pkgname,
            template.version,
            template.revision,
            template.build_style.as_deref().unwrap_or("custom"),
            template.license,
            template.short_desc,
            template.maintainer,
            template.homepage,
            template.depends.join(" ")
        );
        fs::write(meta_file, metadata)?;
        Ok(())
    }
}

fn main() {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <package-name> [options]", args[0]);
        eprintln!("Options:");
        eprintln!("  --force          Force rebuild even if package exists");
        eprintln!("  --target TRIPLET Cross-compile target triplet");
        eprintln!("  --arch ARCH      Target architecture");
        eprintln!("  --jobs N         Number of parallel jobs");
        eprintln!("  --keep-build-dir Keep build directory after build");
        std::process::exit(1);
    }

    let package_name = &args[1];
    let mut force = false;
    let mut target = None;
    let mut arch = None;
    let mut jobs = num_cpus::get();
    let mut keep_build_dir = false;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--force" => force = true,
            "--target" => {
                if i + 1 < args.len() {
                    target = Some(args[i + 1].clone());
                    i += 1;
                }
            }
            "--arch" => {
                if i + 1 < args.len() {
                    arch = Some(args[i + 1].clone());
                    i += 1;
                }
            }
            "--jobs" => {
                if i + 1 < args.len() {
                    jobs = args[i + 1].parse().unwrap_or(num_cpus::get());
                    i += 1;
                }
            }
            "--keep-build-dir" => keep_build_dir = true,
            _ => {}
        }
        i += 1;
    }

    let cross_build = target.is_some();
    let host_triplet = if cross_build { Some("x86_64-w64-mingw32".to_string()) } else { None };
    let target_triplet = target.clone();

    let config = BuildConfig {
        templates_dir: PathBuf::from("templates"),
        build_dir: PathBuf::from("builddir"),
        host_dir: PathBuf::from("hostdir"),
        repo_dir: PathBuf::from("repo"),
        distfiles_dir: PathBuf::from("distfiles"),
        jobs,
        target,
        arch,
        lint: true,
        keep_build_dir,
        cross_build,
        host_triplet,
        target_triplet,
    };

    let mut builder = PackageBuilder::new(config).unwrap();
    if let Err(e) = builder.build_package(package_name, force) {
        error!("Build failed: {}", e);
        std::process::exit(1);
    }
}