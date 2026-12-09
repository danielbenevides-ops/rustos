use anyhow::{Context, Result};
use chrono::Local;
use flate2::read::GzDecoder;
use rusqlite::{Connection, OpenFlags};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use tar::Archive;
use tracing::info;
use zstd::stream::read::Decoder as ZstdDecoder;

use super::Compression;
use crate::schema::SCHEMA_SQL;

pub struct Restore {
    db_path: PathBuf,
    backup_file: PathBuf,
    force: bool,
}

impl Restore {
    pub fn new(db_path: PathBuf, backup_file: PathBuf, force: bool) -> Self {
        Self {
            db_path,
            backup_file,
            force,
        }
    }

    pub async fn run(&self) -> Result<()> {
        if !self.backup_file.exists() {
            anyhow::bail!("Backup file not found: {}", self.backup_file.display());
        }

        let db_file = self.db_path.join("xbps.sqlite");
        if db_file.exists() && !self.force {
            anyhow::bail!("Database already exists at {}. Use --force to overwrite.", db_file.display());
        }

        // Create backup of existing database
        if db_file.exists() {
            let backup_name = format!("xbps.sqlite.backup-{}", Local::now().format("%Y%m%d-%H%M%S"));
            let backup_path = self.db_path.join(backup_name);
            std::fs::copy(&db_file, &backup_path)
                .context("Failed to backup existing database")?;
            info!("Existing database backed up to: {}", backup_path.display());
        }

        info!("Restoring from: {}", self.backup_file.display());
        
        let file = File::open(&self.backup_file)?;
        let reader: Box<dyn Read> = match self.get_compression() {
            Compression::None => Box::new(file),
            Compression::Gzip => Box::new(GzDecoder::new(file)),
            Compression::Zstd => Box::new(ZstdDecoder::new(file)?),
        };

        let mut archive = Archive::new(reader);
        let mut entries = archive.entries()?;

        // First pass: extract metadata and packages.json
        let mut packages_json = None;
        let mut metadata_json = None;

        for entry in entries.by_ref() {
            let mut entry = entry?;
            let path = entry.path()?;
            
            if path.ends_with("packages.json") {
                let mut content = String::new();
                entry.read_to_string(&mut content)?;
                packages_json = Some(content);
            } else if path.ends_with("metadata.json") {
                let mut content = String::new();
                entry.read_to_string(&mut content)?;
                metadata_json = Some(content);
            }
        }

        let packages_json = packages_json.context("packages.json not found in backup")?;
        let packages: Vec<PackageRow> = serde_json::from_str(&packages_json)?;

        // Create new database
        std::fs::create_dir_all(&self.db_path)?;
        let conn = Connection::open(&db_file)?;
        self.init_schema(&conn)?;
        self.restore_packages(&conn, &packages)?;

        // Second pass: extract config files
        let file = File::open(&self.backup_file)?;
        let reader: Box<dyn Read> = match self.get_compression() {
            Compression::None => Box::new(file),
            Compression::Gzip => Box::new(GzDecoder::new(file)),
            Compression::Zstd => Box::new(ZstdDecoder::new(file)?),
        };

        let mut archive = Archive::new(reader);
        let entries = archive.entries()?;

        for entry in entries {
            let mut entry = entry?;
            let path = entry.path()?.to_path_buf();
            
            if path.starts_with("config/") {
                let config_name = path.strip_prefix("config/")?;
                let dest = self.db_path.join("..").join(config_name);
                std::fs::create_dir_all(dest.parent().unwrap())?;
                entry.unpack(&dest)?;
                info!("Restored config: {}", config_name.display());
            }
        }

        info!("Restore completed successfully. {} packages restored.", packages.len());
        Ok(())
    }

    fn get_compression(&self) -> Compression {
        let ext = self.backup_file.extension().and_then(|s| s.to_str()).unwrap_or("");
        if ext == "zst" || self.backup_file.to_string_lossy().ends_with(".tar.zst") {
            Compression::Zstd
        } else if ext == "gz" || self.backup_file.to_string_lossy().ends_with(".tar.gz") {
            Compression::Gzip
        } else {
            Compression::None
        }
    }

    fn init_schema(&self, conn: &Connection) -> Result<()> {
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(())
    }

    fn restore_packages(&self, conn: &Connection, packages: &[PackageRow]) -> Result<()> {
        let tx = conn.transaction()?;
        
        for pkg in packages {
            tx.execute(
                "INSERT INTO packages (
                    pkgname, version, revision, arch, build_date, install_date,
                    maintainer, short_desc, long_desc, homepage, license,
                    provides, requires, conflicts, replaces, suggests,
                    run_depends, build_depends, test_depends,
                    preserve, conffiles, files, symlinks, directories,
                    state, auto_installed, repo, pkgver
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28)",
                rusqlite::params![
                    pkg.pkgname, pkg.version, pkg.revision, pkg.arch,
                    pkg.build_date, pkg.install_date,
                    pkg.maintainer, pkg.short_desc, pkg.long_desc, pkg.homepage, pkg.license,
                    pkg.provides, pkg.requires, pkg.conflicts, pkg.replaces, pkg.suggests,
                    pkg.run_depends, pkg.build_depends, pkg.test_depends,
                    pkg.preserve, pkg.conffiles, pkg.files, pkg.symlinks, pkg.directories,
                    pkg.state, pkg.auto_installed, pkg.repo, pkg.pkgver
                ],
            )?;
        }
        
        tx.commit()?;
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct PackageRow {
    pkgname: String,
    version: String,
    revision: String,
    arch: String,
    build_date: i64,
    install_date: i64,
    maintainer: String,
    short_desc: String,
    long_desc: String,
    homepage: String,
    license: String,
    provides: String,
    requires: String,
    conflicts: String,
    replaces: String,
    suggests: String,
    run_depends: String,
    build_depends: String,
    test_depends: String,
    preserve: String,
    conffiles: String,
    files: String,
    symlinks: String,
    directories: String,
    state: String,
    auto_installed: i32,
    repo: String,
    pkgver: String,
}