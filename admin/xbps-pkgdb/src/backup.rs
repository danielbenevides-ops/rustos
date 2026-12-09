use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use flate2::Compression as GzipCompression;
use flate2::write::GzEncoder;
use rusqlite::{Connection, OpenFlags};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use tar::Builder;
use tracing::info;
use uuid::Uuid;
use zstd::stream::write::Encoder as ZstdEncoder;

use super::Compression;

pub struct Backup {
    db_path: PathBuf,
    output_file: PathBuf,
    compression: Compression,
    include_files: bool,
}

impl Backup {
    pub fn new(db_path: PathBuf, output_file: PathBuf, compression: Compression, include_files: bool) -> Self {
        Self {
            db_path,
            output_file,
            compression,
            include_files,
        }
    }

    pub async fn run(&self) -> Result<()> {
        let db_file = self.db_path.join("xbps.sqlite");
        if !db_file.exists() {
            anyhow::bail!("Database file not found: {}", db_file.display());
        }

        info!("Opening database: {}", db_file.display());
        let conn = Connection::open_with_flags(&db_file, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .context("Failed to open database")?;

        let mut archive = self.create_archive()?;

        // Backup metadata
        self.backup_metadata(&mut archive)?;

        // Backup packages table
        self.backup_packages(&conn, &mut archive)?;

        // Backup package files if requested
        if self.include_files {
            self.backup_package_files(&conn, &mut archive)?;
        }

        // Backup configuration
        self.backup_config(&mut archive)?;

        archive.finish().context("Failed to finish archive")?;
        info!("Backup completed: {}", self.output_file.display());

        Ok(())
    }

    fn create_archive(&self) -> Result<Builder<Box<dyn Write + Send>>> {
        let file = File::create(&self.output_file)
            .context("Failed to create output file")?;

        let writer: Box<dyn Write + Send> = match self.compression {
            Compression::None => Box::new(BufWriter::new(file)),
            Compression::Gzip => Box::new(BufWriter::new(GzEncoder::new(file, GzipCompression::default()))),
            Compression::Zstd => {
                let encoder = ZstdEncoder::new(file, 3).context("Failed to create zstd encoder")?;
                Box::new(BufWriter::new(encoder))
            }
        };

        Ok(Builder::new(writer))
    }

    fn backup_metadata(&self, archive: &mut Builder<Box<dyn Write + Send>>) -> Result<()> {
        let metadata = serde_json::json!({
            "version": 1,
            "timestamp": Local::now().to_rfc3339(),
            "uuid": Uuid::new_v4().to_string(),
            "db_path": self.db_path.to_string_lossy(),
        });

        let data = serde_json::to_vec_pretty(&metadata)?;
        let mut header = tar::Header::new_gnu();
        header.set_path("metadata.json")?;
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive.append(&header, &data[..])?;

        Ok(())
    }

    fn backup_packages(&self, conn: &Connection, archive: &mut Builder<Box<dyn Write + Send>>) -> Result<()> {
        let mut stmt = conn.prepare(
            "SELECT pkgname, version, revision, arch, build_date, install_date, 
             maintainer, short_desc, long_desc, homepage, license, 
             provides, requires, conflicts, replaces, suggests, 
             run_depends, build_depends, test_depends,
             preserve, conffiles, files, symlinks, directories,
             state, auto_installed, repo, pkgver
             FROM packages"
        )?;

        let packages = stmt.query_map([], |row| {
            Ok(PackageRow {
                pkgname: row.get(0)?,
                version: row.get(1)?,
                revision: row.get(2)?,
                arch: row.get(3)?,
                build_date: row.get(4)?,
                install_date: row.get(5)?,
                maintainer: row.get(6)?,
                short_desc: row.get(7)?,
                long_desc: row.get(8)?,
                homepage: row.get(9)?,
                license: row.get(10)?,
                provides: row.get(11)?,
                requires: row.get(12)?,
                conflicts: row.get(13)?,
                replaces: row.get(14)?,
                suggests: row.get(15)?,
                run_depends: row.get(16)?,
                build_depends: row.get(17)?,
                test_depends: row.get(18)?,
                preserve: row.get(19)?,
                conffiles: row.get(20)?,
                files: row.get(21)?,
                symlinks: row.get(22)?,
                directories: row.get(23)?,
                state: row.get(24)?,
                auto_installed: row.get(25)?,
                repo: row.get(26)?,
                pkgver: row.get(27)?,
            })
        })?;

        let mut packages_json = Vec::new();
        for pkg in packages {
            packages_json.push(pkg?);
        }

        let data = serde_json::to_vec_pretty(&packages_json)?;
        let mut header = tar::Header::new_gnu();
        header.set_path("packages.json")?;
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive.append(&header, &data[..])?;

        info!("Backed up {} packages", packages_json.len());
        Ok(())
    }

    fn backup_package_files(&self, conn: &Connection, archive: &mut Builder<Box<dyn Write + Send>>) -> Result<()> {
        let mut stmt = conn.prepare("SELECT pkgname, files FROM packages WHERE files IS NOT NULL AND files != ''")?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;

        for row in rows {
            let (pkgname, files_json) = row?;
            let files: Vec<FileEntry> = serde_json::from_str(&files_json)?;
            
            for file_entry in files {
                let src_path = self.db_path.join("..").join(&file_entry.path).strip_prefix("/")?;
                if src_path.exists() {
                    let mut header = tar::Header::new_gnu();
                    let rel_path = format!("files/{}/{}", pkgname, file_entry.path.strip_prefix('/').unwrap_or(&file_entry.path));
                    header.set_path(&rel_path)?;
                    header.set_size(file_entry.size as u64);
                    header.set_mode(file_entry.mode);
                    header.set_mtime(file_entry.mtime as u64);
                    header.set_cksum();
                    
                    let mut file = File::open(&src_path)?;
                    archive.append(&header, &mut file)?;
                }
            }
        }

        Ok(())
    }

    fn backup_config(&self, archive: &mut Builder<Box<dyn Write + Send>>) -> Result<()> {
        let config_dir = self.db_path.join("..");
        
        for config_file in ["repositories.conf", "xbps.conf", "00-repositories.conf"] {
            let path = config_dir.join(config_file);
            if path.exists() {
                let mut header = tar::Header::new_gnu();
                header.set_path(&format!("config/{}", config_file))?;
                let metadata = path.metadata()?;
                header.set_size(metadata.len());
                header.set_mode(0o644);
                header.set_mtime(metadata.modified()?.elapsed()?.as_secs());
                header.set_cksum();
                
                let mut file = File::open(&path)?;
                archive.append(&header, &mut file)?;
            }
        }

        Ok(())
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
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

#[derive(serde::Serialize, serde::Deserialize)]
struct FileEntry {
    path: String,
    size: u64,
    mode: u32,
    mtime: i64,
    sha256: String,
}

pub async fn verify_backup(backup_file: &Path, compression: Compression) -> Result<()> {
    info!("Verifying backup: {}", backup_file.display());
    
    let file = File::open(backup_file)?;
    let reader: Box<dyn std::io::Read> = match compression {
        Compression::None => Box::new(file),
        Compression::Gzip => Box::new(flate2::read::GzDecoder::new(file)),
        Compression::Zstd => Box::new(zstd::stream::read::Decoder::new(file)?),
    };

    let mut archive = tar::Archive::new(reader);
    let mut entries = archive.entries()?;
    
    let mut has_metadata = false;
    let mut has_packages = false;
    
    while let Some(entry) = entries.next() {
        let mut entry = entry?;
        let path = entry.path()?;
        
        if path.ends_with("metadata.json") {
            has_metadata = true;
            let mut content = String::new();
            entry.read_to_string(&mut content)?;
            let metadata: serde_json::Value = serde_json::from_str(&content)?;
            info!("Backup metadata: {}", serde_json::to_string_pretty(&metadata)?);
        } else if path.ends_with("packages.json") {
            has_packages = true;
            let mut content = String::new();
            entry.read_to_string(&mut content)?;
            let packages: Vec<PackageRow> = serde_json::from_str(&content)?;
            info!("Found {} packages in backup", packages.len());
        }
    }
    
    if !has_metadata {
        anyhow::bail!("Backup missing metadata.json");
    }
    if !has_packages {
        anyhow::bail!("Backup missing packages.json");
    }
    
    info!("Backup verification successful");
    Ok(())
}

pub async fn list_packages(backup_file: &Path, compression: Compression) -> Result<()> {
    let file = File::open(backup_file)?;
    let reader: Box<dyn std::io::Read> = match compression {
        Compression::None => Box::new(file),
        Compression::Gzip => Box::new(flate2::read::GzDecoder::new(file)),
        Compression::Zstd => Box::new(zstd::stream::read::Decoder::new(file)?),
    };

    let mut archive = tar::Archive::new(reader);
    let mut entries = archive.entries()?;
    
    while let Some(entry) = entries.next() {
        let mut entry = entry?;
        let path = entry.path()?;
        
        if path.ends_with("packages.json") {
            let mut content = String::new();
            entry.read_to_string(&mut content)?;
            let packages: Vec<PackageRow> = serde_json::from_str(&content)?;
            
            println!("{:<40} {:<20} {:<10} {}", "Package", "Version", "Arch", "Repository");
            println!("{}", "-".repeat(90));
            
            for pkg in packages {
                println!("{:<40} {:<20} {:<10} {}", 
                    pkg.pkgname, pkg.pkgver, pkg.arch, pkg.repo);
            }
            return Ok(());
        }
    }
    
    anyhow::bail!("packages.json not found in backup");
    Ok(())
}