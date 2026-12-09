use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::{debug, info, warn};

/// Repository configuration
#[derive(Debug, Clone)]
pub struct RepoConfig {
    pub repo_dir: PathBuf,
    pub sign: bool,
}

/// Binary package repository manager
pub struct Repository {
    config: RepoConfig,
    index: HashMap<String, PackageIndexEntry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct PackageIndexEntry {
    pkgname: String,
    version: String,
    revision: String,
    arch: String,
    short_desc: String,
    long_desc: Option<String>,
    homepage: Option<String>,
    license: Vec<String>,
    maintainer: Option<String>,
    depends: Vec<String>,
    provides: Vec<String>,
    conflicts: Vec<String>,
    replaces: Vec<String>,
    build_options: Vec<String>,
    filename: String,
    size: u64,
    sha256: String,
    installed_size: u64,
    build_date: i64,
    build_options_raw: String,
}

impl Repository {
    /// Create a new repository manager
    pub fn new(config: RepoConfig) -> Self {
        Self {
            config,
            index: HashMap::new(),
        }
    }

    /// Generate repository index
    pub async fn generate_index(&self) -> Result<()> {
        info!("Generating repository index in {}", self.config.repo_dir.display());

        // Create repo dir if not exists
        fs::create_dir_all(&self.config.repo_dir)?;

        // Find all .xbps packages
        let packages = self.find_packages()?;
        if packages.is_empty() {
            warn!("No packages found in repository");
            return Ok(());
        }

        // Generate index files
        self.write_index_files(&packages).await?;

        // Sign if requested
        if self.config.sign {
            self.sign_repo().await?;
        }

        info!("Repository index generated successfully");
        Ok(())
    }

    /// Find all .xbps packages in repo directory
    fn find_packages(&self) -> Result<Vec<PathBuf>> {
        let mut packages = Vec::new();
        for entry in fs::read_dir(&self.config.repo_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("xbps") {
                packages.push(path);
            }
        }
        packages.sort();
        Ok(packages)
    }

    /// Write index files (repodata, packages.db, etc.)
    async fn write_index_files(&self, packages: &[PathBuf]) -> Result<()> {
        // Read package metadata using xbps-query
        let mut entries = Vec::new();

        for pkg_path in packages {
            match self.read_package_metadata(pkg_path).await {
                Ok(entry) => entries.push(entry),
                Err(e) => warn!("Failed to read package {}: {}", pkg_path.display(), e),
            }
        }

        // Write packages.plist (property list format)
        self.write_packages_plist(&entries).await?;

        // Write packages.db (sqlite database)
        self.write_packages_db(&entries).await?;

        // Write repodata (JSON)
        self.write_repodata_json(&entries).await?;

        Ok(())
    }

    /// Read package metadata using xbps-query
    async fn read_package_metadata(&self, pkg_path: &Path) -> Result<PackageIndexEntry> {
        let output = Command::new("xbps-query")
            .args(["-R", self.config.repo_dir.to_str().unwrap(), "-p", pkg_path.to_str().unwrap()])
            .output()?;

        if !output.status.success() {
            anyhow::bail!("xbps-query failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Parse xbps-query output
        let stdout = String::from_utf8_lossy(&output.stdout);
        let entry = self.parse_xbps_query_output(&stdout, pkg_path)?;

        Ok(entry)
    }

    /// Parse xbps-query output
    fn parse_xbps_query_output(&self, output: &str, pkg_path: &Path) -> Result<PackageIndexEntry> {
        let mut entry = PackageIndexEntry {
            pkgname: String::new(),
            version: String::new(),
            revision: String::new(),
            arch: String::new(),
            short_desc: String::new(),
            long_desc: None,
            homepage: None,
            license: Vec::new(),
            maintainer: None,
            depends: Vec::new(),
            provides: Vec::new(),
            conflicts: Vec::new(),
            replaces: Vec::new(),
            build_options: Vec::new(),
            filename: pkg_path.file_name().unwrap().to_string_lossy().to_string(),
            size: 0,
            sha256: String::new(),
            installed_size: 0,
            build_date: 0,
            build_options_raw: String::new(),
        };

        for line in output.lines() {
            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim();
                let value = value.trim();

                match key {
                    "pkgname" => entry.pkgname = value.to_string(),
                    "version" => {
                        // version includes revision
                        if let Some(idx) = value.rfind('_') {
                            entry.version = value[..idx].to_string();
                            entry.revision = value[idx+1..].to_string();
                        } else {
                            entry.version = value.to_string();
                        }
                    }
                    "architecture" => entry.arch = value.to_string(),
                    "short_desc" => entry.short_desc = value.to_string(),
                    "long_desc" => entry.long_desc = Some(value.to_string()),
                    "homepage" => entry.homepage = Some(value.to_string()),
                    "license" => entry.license = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "maintainer" => entry.maintainer = Some(value.to_string()),
                    "depends" => entry.depends = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "provides" => entry.provides = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "conflicts" => entry.conflicts = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "replaces" => entry.replaces = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "build_options" => entry.build_options = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "size" => entry.size = value.parse().unwrap_or(0),
                    "installed_size" => entry.installed_size = value.parse().unwrap_or(0),
                    "build_date" => entry.build_date = value.parse().unwrap_or(0),
                    _ => {}
                }
            }
        }

        // Compute SHA256
        entry.sha256 = self.compute_sha256(pkg_path)?;

        Ok(entry)
    }

    /// Compute SHA256 of file
    fn compute_sha256(&self, path: &Path) -> Result<String> {
        let content = fs::read(path)?;
        let mut hasher = Sha256::new();
        hasher.update(&content);
        Ok(hex::encode(hasher.finalize()))
    }

    /// Write packages.plist (Apple property list format used by xbps)
    async fn write_packages_plist(&self, entries: &[PackageIndexEntry]) -> Result<()> {
        let plist_path = self.config.repo_dir.join("packages.plist");
        let mut plist = String::new();

        plist.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        plist.push_str("<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n");
        plist.push_str("<plist version=\"1.0\">\n");
        plist.push_str("<dict>\n");

        for entry in entries {
            plist.push_str(&format!("  <key>{}</key>\n", entry.pkgname));
            plist.push_str("  <dict>\n");
            plist.push_str(&format!("    <key>version</key><string>{}</string>\n", entry.version));
            plist.push_str(&format!("    <key>revision</key><string>{}</string>\n", entry.revision));
            plist.push_str(&format!("    <key>architecture</key><string>{}</string>\n", entry.arch));
            plist.push_str(&format!("    <key>short_desc</key><string>{}</string>\n", xml_escape(&entry.short_desc)));
            if let Some(ref desc) = entry.long_desc {
                plist.push_str(&format!("    <key>long_desc</key><string>{}</string>\n", xml_escape(desc)));
            }
            if let Some(ref hp) = entry.homepage {
                plist.push_str(&format!("    <key>homepage</key><string>{}</string>\n", xml_escape(hp)));
            }
            plist.push_str(&format!("    <key>license</key><string>{}</string>\n", entry.license.join(",")));
            if let Some(ref maint) = entry.maintainer {
                plist.push_str(&format!("    <key>maintainer</key><string>{}</string>\n", xml_escape(maint)));
            }
            plist.push_str(&format!("    <key>depends</key><string>{}</string>\n", entry.depends.join(",")));
            plist.push_str(&format!("    <key>provides</key><string>{}</string>\n", entry.provides.join(",")));
            plist.push_str(&format!("    <key>conflicts</key><string>{}</string>\n", entry.conflicts.join(",")));
            plist.push_str(&format!("    <key>replaces</key><string>{}</string>\n", entry.replaces.join(",")));
            plist.push_str(&format!("    <key>build_options</key><string>{}</string>\n", entry.build_options.join(",")));
            plist.push_str(&format!("    <key>filename</key><string>{}</string>\n", entry.filename));
            plist.push_str(&format!("    <key>size</key><integer>{}</integer>\n", entry.size));
            plist.push_str(&format!("    <key>sha256</key><string>{}</string>\n", entry.sha256));
            plist.push_str(&format!("    <key>installed_size</key><integer>{}</integer>\n", entry.installed_size));
            plist.push_str(&format!("    <key>build_date</key><integer>{}</integer>\n", entry.build_date));
            plist.push_str("  </dict>\n");
        }

        plist.push_str("</dict>\n");
        plist.push_str("</plist>\n");

        fs::write(plist_path, plist)?;
        Ok(())
    }

    /// Write packages.db (SQLite database)
    async fn write_packages_db(&self, entries: &[PackageIndexEntry]) -> Result<()> {
        let db_path = self.config.repo_dir.join("packages.db");

        // Use xbps-rindex to create the database
        let pkg_files: Vec<String> = entries.iter()
            .map(|e| self.config.repo_dir.join(&e.filename).to_string_lossy().to_string())
            .collect();

        let mut cmd = Command::new("xbps-rindex");
        cmd.args(["-a", &db_path.to_string_lossy()]);
        cmd.args(&pkg_files);

        let output = cmd.output()?;
        if !output.status.success() {
            warn!("xbps-rindex failed: {}", String::from_utf8_lossy(&output.stderr));
            // Fallback: create minimal SQLite database
            self.create_minimal_db(&entries, &db_path).await?;
        }

        Ok(())
    }

    /// Create minimal SQLite database if xbps-rindex fails
    async fn create_minimal_db(&self, entries: &[PackageIndexEntry], db_path: &Path) -> Result<()> {
        use rusqlite::Connection;

        let conn = Connection::open(db_path)?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS packages (
                pkgname TEXT PRIMARY KEY,
                version TEXT,
                revision TEXT,
                architecture TEXT,
                short_desc TEXT,
                long_desc TEXT,
                homepage TEXT,
                license TEXT,
                maintainer TEXT,
                depends TEXT,
                provides TEXT,
                conflicts TEXT,
                replaces TEXT,
                build_options TEXT,
                filename TEXT,
                size INTEGER,
                sha256 TEXT,
                installed_size INTEGER,
                build_date INTEGER
            )",
            [],
        )?;

        for entry in entries {
            conn.execute(
                "INSERT OR REPLACE INTO packages VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    entry.pkgname,
                    entry.version,
                    entry.revision,
                    entry.arch,
                    entry.short_desc,
                    entry.long_desc.as_deref().unwrap_or(""),
                    entry.homepage.as_deref().unwrap_or(""),
                    entry.license.join(","),
                    entry.maintainer.as_deref().unwrap_or(""),
                    entry.depends.join(","),
                    entry.provides.join(","),
                    entry.conflicts.join(","),
                    entry.replaces.join(","),
                    entry.build_options.join(","),
                    entry.filename,
                    entry.size,
                    entry.sha256,
                    entry.installed_size,
                    entry.build_date,
                ],
            )?;
        }

        Ok(())
    }

    /// Write repodata.json (modern JSON format)
    async fn write_repodata_json(&self, entries: &[PackageIndexEntry]) -> Result<()> {
        let json_path = self.config.repo_dir.join("repodata.json");
        let json = serde_json::to_string_pretty(entries)?;
        fs::write(json_path, json)?;
        Ok(())
    }

    /// Sign repository with GPG
    async fn sign_repo(&self) -> Result<()> {
        let plist_path = self.config.repo_dir.join("packages.plist");
        let sig_path = self.config.repo_dir.join("packages.plist.sig");

        let output = Command::new("gpg")
            .args(["--detach-sign", "--armor", "--output", sig_path.to_str().unwrap(), plist_path.to_str().unwrap()])
            .output()?;

        if !output.status.success() {
            warn!("GPG signing failed: {}", String::from_utf8_lossy(&output.stderr));
        } else {
            info!("Repository signed successfully");
        }

        Ok(())
    }

    /// Add a package to the repository
    pub async fn add_package(&self, pkg_path: &Path) -> Result<()> {
        let dest = self.config.repo_dir.join(pkg_path.file_name().unwrap());
        fs::copy(pkg_path, &dest)?;
        self.generate_index().await?;
        Ok(())
    }

    /// Remove a package from the repository
    pub async fn remove_package(&self, pkgname: &str) -> Result<()> {
        for entry in fs::read_dir(&self.config.repo_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("xbps") {
                if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                    if name.starts_with(pkgname) {
                        fs::remove_file(&path)?;
                        info!("Removed package: {}", path.display());
                    }
                }
            }
        }
        self.generate_index().await?;
        Ok(())
    }

    /// Verify repository integrity
    pub async fn verify(&self) -> Result<()> {
        info!("Verifying repository integrity");
        let packages = self.find_packages()?;

        for pkg_path in packages {
            let output = Command::new("xbps-query")
                .args(["-R", self.config.repo_dir.to_str().unwrap(), "-p", pkg_path.to_str().unwrap()])
                .output()?;

            if !output.status.success() {
                warn!("Package verification failed: {}", pkg_path.display());
            }
        }

        info!("Repository verification complete");
        Ok(())
    }
}

/// XML escape function
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
     .replace('\'', "&apos;")
}