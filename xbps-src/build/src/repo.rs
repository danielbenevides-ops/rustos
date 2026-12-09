use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::{info, warn};

/// Name of the package index inside an `<arch>-repodata` archive.
const REPODATA_INDEX: &str = "index.plist";
/// Name of the staged package index inside an `<arch>-repodata` archive.
const REPODATA_STAGE: &str = "stage.plist";
/// Name of the repository metadata inside an `<arch>-repodata` archive.
const REPODATA_META: &str = "index-meta.plist";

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
    /// Canonical `name-version_revision`, used as the XBPS index key.
    #[serde(skip)]
    pkgver: String,
    /// Original package properties, retained for lossless repodata generation.
    #[serde(skip)]
    repodata: plist::Dictionary,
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
        info!(
            "Generating repository index in {}",
            self.config.repo_dir.display()
        );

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
        // A missing or malformed package must fail the whole operation. Writing a
        // partial index would make install/query silently resolve the wrong set.
        let mut entries = Vec::with_capacity(packages.len());
        for pkg_path in packages {
            let entry = self
                .read_package_metadata(pkg_path)
                .await
                .with_context(|| format!("failed to index package {}", pkg_path.display()))?;
            entries.push(entry);
        }
        entries.sort_by(|a, b| a.pkgver.cmp(&b.pkgver));

        // Native XBPS repository data consumed by xbps-install/xbps-query.
        self.write_arch_repodata(&entries)?;

        // Auxiliary formats kept for compatibility with existing users.
        self.write_packages_plist(&entries).await?;
        self.write_packages_db(&entries).await?;
        self.write_repodata_json(&entries).await?;

        Ok(())
    }

    /// Read package metadata directly from the .xbps tar archive
    /// (embedded ./props.plist XML). No external xbps-query dependency.
    async fn read_package_metadata(&self, pkg_path: &Path) -> Result<PackageIndexEntry> {
        let data =
            fs::read(pkg_path).with_context(|| format!("cannot read {}", pkg_path.display()))?;
        let tar_data = Self::decompress_xbps_pkg(&data)
            .with_context(|| format!("cannot decompress {}", pkg_path.display()))?;

        let cursor = std::io::Cursor::new(tar_data);
        let mut archive = tar::Archive::new(cursor);
        let mut props_dict = None;

        for item in archive.entries().context("invalid package tar archive")? {
            let mut item = item.context("invalid package tar entry")?;
            let path = item.path().context("invalid package entry path")?;
            let is_props = path.as_ref() == Path::new("props.plist")
                || path.as_ref() == Path::new("./props.plist");
            if !is_props {
                continue;
            }

            let mut buf = Vec::new();
            item.read_to_end(&mut buf)
                .context("cannot read props.plist")?;
            let value = plist::Value::from_reader_xml(std::io::Cursor::new(&buf))
                .context("failed to parse props.plist XML")?;
            match value {
                plist::Value::Dictionary(dict) => props_dict = Some(dict),
                _ => bail!("props.plist root must be a dictionary"),
            }
            break;
        }

        let props = props_dict.ok_or_else(|| anyhow::anyhow!("props.plist not found"))?;
        let required = |key: &str| -> Result<String> {
            Self::prop_str(&props, key)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| anyhow::anyhow!("missing or empty required property `{key}`"))
        };

        let filename = pkg_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| anyhow::anyhow!("package filename is not valid UTF-8"))?
            .to_string();
        let arch = required("architecture")?;
        let short_desc = required("short_desc")?;

        // xbps-create normally writes pkgver. Accept older/local fixtures that
        // omit it by using <pkgver>[.<arch>].xbps, but never guess its name/version.
        let stem = filename
            .strip_suffix(".xbps")
            .ok_or_else(|| anyhow::anyhow!("package filename does not end in .xbps"))?;
        let arch_suffix = format!(".{arch}");
        let filename_pkgver = stem.strip_suffix(&arch_suffix).unwrap_or(stem);
        let pkgver = match Self::prop_str(&props, "pkgver") {
            Some(value) if !value.is_empty() => value,
            _ => filename_pkgver.to_string(),
        };

        let (canonical_name, full_version) = pkgver
            .rsplit_once('-')
            .filter(|(name, version)| !name.is_empty() && !version.is_empty())
            .ok_or_else(|| anyhow::anyhow!("invalid pkgver `{pkgver}`"))?;
        let (base_version, revision) = full_version
            .rsplit_once('_')
            .filter(|(version, revision)| !version.is_empty() && !revision.is_empty())
            .ok_or_else(|| anyhow::anyhow!("pkgver `{pkgver}` lacks version_revision"))?;

        // Some existing fixtures incorrectly store the full pkgver in pkgname.
        // Normalize that known representation, but reject other inconsistencies.
        let raw_pkgname = required("pkgname")?;
        if raw_pkgname != canonical_name && raw_pkgname != pkgver {
            bail!(
                "pkgname `{raw_pkgname}` does not match pkgver `{pkgver}` (expected `{canonical_name}`)"
            );
        }
        if let Some(prop_version) = Self::prop_str(&props, "version") {
            if prop_version != full_version && prop_version != base_version {
                bail!("version `{prop_version}` does not match pkgver `{pkgver}`");
            }
        }

        let mut entry = PackageIndexEntry {
            pkgname: canonical_name.to_string(),
            version: base_version.to_string(),
            revision: revision.to_string(),
            arch,
            short_desc,
            long_desc: Self::prop_str(&props, "long_desc"),
            homepage: Self::prop_str(&props, "homepage"),
            license: Self::prop_strings(&props, "license")?.unwrap_or_default(),
            maintainer: Self::prop_str(&props, "maintainer"),
            depends: match Self::prop_strings(&props, "run_depends")? {
                Some(depends) => depends,
                None => Self::prop_strings(&props, "depends")?.unwrap_or_default(),
            },
            provides: Self::prop_strings(&props, "provides")?.unwrap_or_default(),
            conflicts: Self::prop_strings(&props, "conflicts")?.unwrap_or_default(),
            replaces: Self::prop_strings(&props, "replaces")?.unwrap_or_default(),
            build_options: Self::prop_strings(&props, "build_options")?.unwrap_or_default(),
            filename,
            size: pkg_path.metadata()?.len(),
            sha256: self.compute_sha256(pkg_path)?,
            installed_size: Self::prop_u64(&props, "installed_size").unwrap_or(0),
            build_date: Self::prop_i64(&props, "build_date").unwrap_or(0),
            build_options_raw: String::new(),
            pkgver,
            repodata: props,
        };

        entry
            .repodata
            .insert("pkgver".into(), plist::Value::String(entry.pkgver.clone()));
        entry.repodata.insert(
            "pkgname".into(),
            plist::Value::String(entry.pkgname.clone()),
        );
        Ok(entry)
    }

    /// Compute SHA256 of file
    fn compute_sha256(&self, path: &Path) -> Result<String> {
        let content = fs::read(path)?;
        let mut hasher = Sha256::new();
        hasher.update(&content);
        Ok(hex::encode(hasher.finalize()))
    }

    /// Read a string plist value for `key` from the dictionary.
    fn prop_str(dict: &plist::Dictionary, key: &str) -> Option<String> {
        dict.get(key)
            .and_then(|v| v.as_string())
            .map(|s| s.to_string())
    }

    /// Read an array of strings, or the comma-separated legacy representation.
    fn prop_strings(dict: &plist::Dictionary, key: &str) -> Result<Option<Vec<String>>> {
        let Some(value) = dict.get(key) else {
            return Ok(None);
        };
        match value {
            plist::Value::Array(array) => array
                .iter()
                .map(|item| {
                    item.as_string().map(str::to_string).ok_or_else(|| {
                        anyhow::anyhow!("property `{key}` contains a non-string array item")
                    })
                })
                .collect::<Result<Vec<_>>>()
                .map(Some),
            plist::Value::String(string) => Ok(Some(
                string
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_string)
                    .collect(),
            )),
            _ => bail!("property `{key}` must be a string or an array of strings"),
        }
    }

    /// Read an unsigned integer plist value (some old fixtures used strings).
    fn prop_u64(dict: &plist::Dictionary, key: &str) -> Option<u64> {
        let value = dict.get(key)?;
        value
            .as_unsigned_integer()
            .or_else(|| {
                value
                    .as_signed_integer()
                    .and_then(|v| u64::try_from(v).ok())
            })
            .or_else(|| value.as_string().and_then(|v| v.parse().ok()))
    }

    /// Read a signed integer plist value (some old fixtures used strings).
    fn prop_i64(dict: &plist::Dictionary, key: &str) -> Option<i64> {
        let value = dict.get(key)?;
        value
            .as_signed_integer()
            .or_else(|| {
                value
                    .as_unsigned_integer()
                    .and_then(|v| i64::try_from(v).ok())
            })
            .or_else(|| value.as_string().and_then(|v| v.parse().ok()))
    }

    /// Detect compression format of an .xbps file from its magic bytes.
    fn detect_compression(data: &[u8]) -> &str {
        if data.len() >= 4 && data[0..4] == [0x28, 0xb5, 0x2f, 0xfd] {
            "zstd"
        } else if data.len() >= 2 && data[0..2] == [0x1f, 0x8b] {
            "gzip"
        } else if data.len() >= 2 && data[0..2] == [0x42, 0x5a] {
            "bzip2"
        } else if data.len() >= 6 && &data[0..6] == b"\xfd7zXZ\x00" {
            "xz"
        } else if data.len() >= 4 && data[0..4] == [0x04, 0x22, 0x4d, 0x18] {
            "lz4"
        } else {
            "none"
        }
    }

    /// Decompress an .xbps package payload into raw tar bytes.
    fn decompress_xbps_pkg(data: &[u8]) -> Result<Vec<u8>> {
        let compression = Self::detect_compression(data);
        let body = match compression {
            "zstd" => {
                let mut decoder = zstd::stream::read::Decoder::new(std::io::Cursor::new(data))?;
                let mut out = Vec::new();
                decoder.read_to_end(&mut out)?;
                out
            }
            "gzip" => {
                let mut decoder = flate2::read::GzDecoder::new(std::io::Cursor::new(data));
                let mut out = Vec::new();
                decoder.read_to_end(&mut out)?;
                out
            }
            "bzip2" => {
                let mut decoder = bzip2::read::BzDecoder::new(std::io::Cursor::new(data));
                let mut out = Vec::new();
                decoder.read_to_end(&mut out)?;
                out
            }
            "xz" => {
                let mut decoder = xz2::read::XzDecoder::new(std::io::Cursor::new(data));
                let mut out = Vec::new();
                decoder.read_to_end(&mut out)?;
                out
            }
            "lz4" => bail!("lz4-compressed .xbps packages are not supported"),
            _ => data.to_vec(),
        };
        Ok(body)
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
            plist.push_str(&format!(
                "    <key>version</key><string>{}</string>\n",
                entry.version
            ));
            plist.push_str(&format!(
                "    <key>revision</key><string>{}</string>\n",
                entry.revision
            ));
            plist.push_str(&format!(
                "    <key>architecture</key><string>{}</string>\n",
                entry.arch
            ));
            plist.push_str(&format!(
                "    <key>short_desc</key><string>{}</string>\n",
                xml_escape(&entry.short_desc)
            ));
            if let Some(ref desc) = entry.long_desc {
                plist.push_str(&format!(
                    "    <key>long_desc</key><string>{}</string>\n",
                    xml_escape(desc)
                ));
            }
            if let Some(ref hp) = entry.homepage {
                plist.push_str(&format!(
                    "    <key>homepage</key><string>{}</string>\n",
                    xml_escape(hp)
                ));
            }
            plist.push_str(&format!(
                "    <key>license</key><string>{}</string>\n",
                entry.license.join(",")
            ));
            if let Some(ref maint) = entry.maintainer {
                plist.push_str(&format!(
                    "    <key>maintainer</key><string>{}</string>\n",
                    xml_escape(maint)
                ));
            }
            plist.push_str(&format!(
                "    <key>depends</key><string>{}</string>\n",
                entry.depends.join(",")
            ));
            plist.push_str(&format!(
                "    <key>provides</key><string>{}</string>\n",
                entry.provides.join(",")
            ));
            plist.push_str(&format!(
                "    <key>conflicts</key><string>{}</string>\n",
                entry.conflicts.join(",")
            ));
            plist.push_str(&format!(
                "    <key>replaces</key><string>{}</string>\n",
                entry.replaces.join(",")
            ));
            plist.push_str(&format!(
                "    <key>build_options</key><string>{}</string>\n",
                entry.build_options.join(",")
            ));
            plist.push_str(&format!(
                "    <key>filename</key><string>{}</string>\n",
                entry.filename
            ));
            plist.push_str(&format!(
                "    <key>size</key><integer>{}</integer>\n",
                entry.size
            ));
            plist.push_str(&format!(
                "    <key>sha256</key><string>{}</string>\n",
                entry.sha256
            ));
            plist.push_str(&format!(
                "    <key>installed_size</key><integer>{}</integer>\n",
                entry.installed_size
            ));
            plist.push_str(&format!(
                "    <key>build_date</key><integer>{}</integer>\n",
                entry.build_date
            ));
            plist.push_str("  </dict>\n");
        }

        plist.push_str("</dict>\n");
        plist.push_str("</plist>\n");

        fs::write(plist_path, plist)?;
        Ok(())
    }

    /// Write packages.db (SQLite database) directly with rusqlite.
    /// No external xbps-rindex dependency.
    async fn write_packages_db(&self, entries: &[PackageIndexEntry]) -> Result<()> {
        let db_path = self.config.repo_dir.join("packages.db");
        self.create_minimal_db(entries, &db_path).await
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

    /// Write native XBPS `<arch>-repodata` archives (tar + zstd) plus the loose
    /// `index.plist`/`stage.plist`/`index-meta.plist` files read by `xbps-query`.
    ///
    /// The layout mirrors `repodata_flush` from `xbps-rindex`: the archive holds
    /// an `index.plist` keyed by pkgver, an empty `stage.plist`, and an empty
    /// `index-meta.plist`. Packages are grouped by architecture so a repository
    /// directory containing multiple arches yields one archive per arch.
    fn write_arch_repodata(&self, entries: &[PackageIndexEntry]) -> Result<()> {
        // Group packages by architecture (deterministic order via BTreeMap).
        let mut by_arch: BTreeMap<&str, Vec<&PackageIndexEntry>> = BTreeMap::new();
        for entry in entries {
            by_arch.entry(entry.arch.as_str()).or_default().push(entry);
        }

        for (arch, arch_entries) in &by_arch {
            let mut index = plist::Dictionary::new();
            for entry in arch_entries {
                index.insert(
                    entry.pkgver.clone(),
                    plist::Value::Dictionary(Self::repodata_package_dict(entry)),
                );
            }
            let stage = plist::Dictionary::new();
            let meta = plist::Dictionary::new();

            let archive_name = format!("{arch}-repodata");
            self.write_repodata_archive(&archive_name, &index, &stage, &meta)
                .with_context(|| format!("failed to write {archive_name}"))?;

            // Loose plists for the xbps-query consumer (single-arch repos are the
            // norm; with multiple arches the lexicographically-first one wins).
            if by_arch.keys().next() == Some(arch) {
                self.write_loose_plist(REPODATA_INDEX, &index)?;
                self.write_loose_plist(REPODATA_STAGE, &stage)?;
                self.write_loose_plist(REPODATA_META, &meta)?;
            }
        }

        Ok(())
    }

    /// Build the index dictionary for a single package: original props plus the
    /// field-name aliases the reconstructed consumers expect.
    fn repodata_package_dict(entry: &PackageIndexEntry) -> plist::Dictionary {
        let mut dict = entry.repodata.clone();
        let string = |value: &str| plist::Value::String(value.to_string());
        let array =
            |items: &[String]| plist::Value::Array(items.iter().map(|i| string(i)).collect());

        dict.insert("pkgname".into(), string(&entry.pkgname));
        dict.insert("pkgver".into(), string(&entry.pkgver));
        dict.insert("version".into(), string(&entry.version));
        dict.insert("architecture".into(), string(&entry.arch));

        // `description` (consumer) alongside the original `short_desc`.
        dict.insert("short_desc".into(), string(&entry.short_desc));
        dict.insert("description".into(), string(&entry.short_desc));

        dict.insert("size".into(), plist::Value::Integer(entry.size.into()));
        dict.insert(
            "installed-size".into(),
            plist::Value::Integer(entry.installed_size.into()),
        );
        dict.insert(
            "installed_size".into(),
            plist::Value::Integer(entry.installed_size.into()),
        );
        dict.insert("sha256".into(), string(&entry.sha256));
        dict.insert("filename".into(), string(&entry.filename));
        dict.insert("filename-sha256".into(), string(&entry.sha256));
        dict.insert(
            "filename-size".into(),
            plist::Value::Integer(entry.size.into()),
        );
        dict.insert("build-date".into(), string(&entry.build_date.to_string()));
        dict.insert(
            "build_date".into(),
            plist::Value::Integer(entry.build_date.into()),
        );

        // `license` is read as a string by the consumer; normalize to a string.
        dict.insert("license".into(), string(&entry.license.join(", ")));
        if let Some(homepage) = &entry.homepage {
            dict.insert("homepage".into(), string(homepage));
        }
        if let Some(maintainer) = &entry.maintainer {
            dict.insert("maintainer".into(), string(maintainer));
        }

        dict.insert("depends".into(), array(&entry.depends));
        dict.insert("run-depends".into(), array(&entry.depends));
        dict.insert("run_depends".into(), array(&entry.depends));
        dict.insert("provides".into(), array(&entry.provides));
        dict.insert("conflicts".into(), array(&entry.conflicts));
        dict.insert("replaces".into(), array(&entry.replaces));

        dict
    }

    /// Serialize three plists into a tar archive, compress with zstd, and
    /// atomically rename into place (mirrors `repodata_flush`).
    fn write_repodata_archive(
        &self,
        archive_name: &str,
        index: &plist::Dictionary,
        stage: &plist::Dictionary,
        meta: &plist::Dictionary,
    ) -> Result<()> {
        let mut tar_buffer = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buffer);
            Self::append_plist_to_tar(&mut builder, REPODATA_INDEX, index)?;
            Self::append_plist_to_tar(&mut builder, REPODATA_META, meta)?;
            Self::append_plist_to_tar(&mut builder, REPODATA_STAGE, stage)?;
            builder
                .into_inner()
                .context("failed to finish tar archive")?;
        }

        let final_path = self.config.repo_dir.join(archive_name);
        let tmp_path = self.config.repo_dir.join(format!(".{archive_name}.tmp"));

        let result = (|| -> Result<()> {
            let file = fs::File::create(&tmp_path)?;
            let mut encoder = zstd::stream::write::Encoder::new(file, 3)?;
            encoder.write_all(&tar_buffer)?;
            let mut file = encoder.finish()?;
            file.flush()?;
            Ok(())
        })();

        if let Err(err) = result {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }

        fs::rename(&tmp_path, &final_path).with_context(|| {
            format!(
                "failed to rename {} to {}",
                tmp_path.display(),
                final_path.display()
            )
        })?;
        info!("Wrote {}", final_path.display());
        Ok(())
    }

    /// Append a plist dictionary as a `0644 root:root` regular file to a tar.
    fn append_plist_to_tar<W: Write>(
        builder: &mut tar::Builder<W>,
        name: &str,
        dict: &plist::Dictionary,
    ) -> Result<()> {
        let mut data = Vec::new();
        plist::Value::Dictionary(dict.clone())
            .to_writer_xml(&mut data)
            .with_context(|| format!("failed to serialize {name}"))?;

        let mut header = tar::Header::new_gnu();
        header.set_path(name)?;
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_uid(0);
        header.set_gid(0);
        header.set_cksum();
        builder.append_data(&mut header, name, &data[..])?;
        Ok(())
    }

    /// Write a single loose plist XML file into the repository directory.
    fn write_loose_plist(&self, name: &str, dict: &plist::Dictionary) -> Result<()> {
        let path = self.config.repo_dir.join(name);
        let mut data = Vec::new();
        plist::Value::Dictionary(dict.clone())
            .to_writer_xml(&mut data)
            .with_context(|| format!("failed to serialize {name}"))?;
        fs::write(&path, data)?;
        Ok(())
    }

    /// Sign repository with GPG
    async fn sign_repo(&self) -> Result<()> {
        let plist_path = self.config.repo_dir.join("packages.plist");
        let sig_path = self.config.repo_dir.join("packages.plist.sig");

        let output = Command::new("gpg")
            .args([
                "--detach-sign",
                "--armor",
                "--output",
                sig_path.to_str().unwrap(),
                plist_path.to_str().unwrap(),
            ])
            .output()?;

        if !output.status.success() {
            warn!(
                "GPG signing failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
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

    /// Verify repository integrity by re-reading each package's props.plist.
    pub async fn verify(&self) -> Result<()> {
        info!("Verifying repository integrity");
        let packages = self.find_packages()?;

        for pkg_path in packages {
            match self.read_package_metadata(&pkg_path).await {
                Ok(_) => {}
                Err(e) => warn!("Package verification failed {}: {}", pkg_path.display(), e),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "xbps-src-repo-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Build a zstd-compressed tar `.xbps` containing a single `props.plist`.
    fn make_pkg(dir: &Path, filename: &str, props_xml: &str) -> PathBuf {
        let mut tar_buffer = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buffer);
            let data = props_xml.as_bytes();
            let mut header = tar::Header::new_gnu();
            header.set_path("./props.plist").unwrap();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, "./props.plist", data)
                .unwrap();
            builder.into_inner().unwrap();
        }
        let compressed = zstd::stream::encode_all(&tar_buffer[..], 3).unwrap();
        let path = dir.join(filename);
        fs::write(&path, compressed).unwrap();
        path
    }

    const PROPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>architecture</key><string>x86_64</string>
<key>pkgname</key><string>foo</string>
<key>pkgver</key><string>foo-1.0_1</string>
<key>version</key><string>1.0_1</string>
<key>short_desc</key><string>Foo &amp; bar &lt;package&gt;</string>
<key>homepage</key><string>https://example.org</string>
<key>maintainer</key><string>Tester &lt;t@example.org&gt;</string>
<key>license</key><string>MIT</string>
<key>run_depends</key><array><string>glibc&gt;=2.38_1</string><string>bar&gt;=1.0_1</string></array>
<key>installed_size</key><integer>4096</integer>
<key>build_date</key><integer>1700000000</integer>
</dict></plist>"#;

    /// Decode an `<arch>-repodata` back into its three plist dictionaries.
    fn read_repodata(path: &Path) -> (plist::Dictionary, plist::Dictionary, plist::Dictionary) {
        let data = fs::read(path).unwrap();
        let tar = zstd::stream::decode_all(&data[..]).unwrap();
        let mut archive = tar::Archive::new(std::io::Cursor::new(tar));
        let mut index = None;
        let mut stage = None;
        let mut meta = None;
        for item in archive.entries().unwrap() {
            let mut item = item.unwrap();
            let name = item.path().unwrap().to_string_lossy().to_string();
            let mut buf = Vec::new();
            item.read_to_end(&mut buf).unwrap();
            let dict = match plist::Value::from_reader_xml(std::io::Cursor::new(buf)).unwrap() {
                plist::Value::Dictionary(d) => d,
                _ => panic!("{name} is not a dictionary"),
            };
            match name.as_str() {
                "index.plist" => index = Some(dict),
                "stage.plist" => stage = Some(dict),
                "index-meta.plist" => meta = Some(dict),
                other => panic!("unexpected archive member {other}"),
            }
        }
        (index.unwrap(), stage.unwrap(), meta.unwrap())
    }

    #[tokio::test]
    async fn repodata_roundtrip() {
        let dir = temp_repo("roundtrip");
        make_pkg(&dir, "foo-1.0_1.x86_64.xbps", PROPS);
        let repo = Repository::new(RepoConfig {
            repo_dir: dir.clone(),
            sign: false,
        });
        repo.generate_index().await.unwrap();

        let repodata = dir.join("x86_64-repodata");
        assert!(repodata.exists(), "missing x86_64-repodata");
        let (index, stage, meta) = read_repodata(&repodata);
        assert!(stage.is_empty());
        assert!(meta.is_empty());

        let pkg = index
            .get("foo-1.0_1")
            .and_then(|v| v.as_dictionary())
            .unwrap();
        assert_eq!(pkg.get("pkgname").unwrap().as_string(), Some("foo"));
        assert_eq!(pkg.get("architecture").unwrap().as_string(), Some("x86_64"));
        assert_eq!(pkg.get("version").unwrap().as_string(), Some("1.0"));
        assert_eq!(
            pkg.get("description").unwrap().as_string(),
            Some("Foo & bar <package>")
        );
        assert_eq!(
            pkg.get("installed-size").unwrap().as_unsigned_integer(),
            Some(4096)
        );
        assert_eq!(pkg.get("license").unwrap().as_string(), Some("MIT"));
        let deps = pkg.get("depends").unwrap().as_array().unwrap();
        assert_eq!(deps.len(), 2);
        assert_eq!(pkg.get("run-depends").unwrap().as_array().unwrap().len(), 2);
        assert_eq!(pkg.get("sha256").unwrap().as_string().unwrap().len(), 64);
        assert_eq!(
            pkg.get("filename").unwrap().as_string(),
            Some("foo-1.0_1.x86_64.xbps")
        );
        let size = pkg.get("size").unwrap().as_unsigned_integer().unwrap();
        assert!(size > 0);
        // Native XBPS stores `filename-size` as an <integer> (pkgdb-0.38.plist
        // and xbps_dictionary_get_uint64 in xbps-install/xbps-rindex), not a
        // string. The reconstructed consumers read it as uint64.
        assert_eq!(
            pkg.get("filename-size").unwrap().as_unsigned_integer(),
            Some(size),
            "filename-size must be an integer equal to size"
        );
        assert_eq!(
            pkg.get("filename-size").unwrap().as_string(),
            None,
            "filename-size must not be a string"
        );

        // Loose plists for the xbps-query consumer.
        assert!(dir.join("index.plist").exists());
        let loose = match plist::Value::from_file(dir.join("index.plist")).unwrap() {
            plist::Value::Dictionary(d) => d,
            _ => panic!("loose index is not a dictionary"),
        };
        assert!(loose.contains_key("foo-1.0_1"));

        // Auxiliary artifacts still emitted.
        assert!(dir.join("packages.plist").exists());
        assert!(dir.join("packages.db").exists());
        assert!(dir.join("repodata.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn missing_required_field_fails_index() {
        let dir = temp_repo("invalid");
        let bad = PROPS.replace("<key>architecture</key><string>x86_64</string>", "");
        make_pkg(&dir, "foo-1.0_1.x86_64.xbps", &bad);
        let repo = Repository::new(RepoConfig {
            repo_dir: dir.clone(),
            sign: false,
        });
        let err = repo.generate_index().await.unwrap_err();
        assert!(
            format!("{err:#}").contains("architecture"),
            "unexpected: {err:#}"
        );
        assert!(!dir.join("x86_64-repodata").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prop_strings_rejects_wrong_type() {
        let mut dict = plist::Dictionary::new();
        dict.insert("run_depends".into(), plist::Value::Integer(5.into()));
        assert!(Repository::prop_strings(&dict, "run_depends").is_err());
        dict.insert(
            "provides".into(),
            plist::Value::Array(vec![plist::Value::String("a".into())]),
        );
        assert_eq!(
            Repository::prop_strings(&dict, "provides").unwrap(),
            Some(vec!["a".to_string()])
        );
    }
}
