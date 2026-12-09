use crate::error::{RepoError, Result};
use blake3;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::fs;
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub revision: String,
    pub architecture: String,
    pub component: String,
    pub description: String,
    pub maintainer: String,
    pub license: String,
    pub homepage: String,
    pub build_date: DateTime<Utc>,
    pub install_date: Option<DateTime<Utc>>,
    pub size: u64,
    pub installed_size: u64,
    pub checksum: String,
    pub checksum_type: String,
    pub dependencies: Vec<Dependency>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub suggests: Vec<String>,
    pub files: Vec<PackageFile>,
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Dependency {
    pub name: String,
    pub version: Option<String>,
    pub relation: DependencyRelation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DependencyRelation {
    Equal,
    GreaterEqual,
    LessEqual,
    Greater,
    Less,
    Any,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageFile {
    pub path: String,
    pub size: u64,
    pub mode: u32,
    pub checksum: String,
    pub checksum_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryIndex {
    pub packages: HashMap<String, Vec<Package>>,
    pub last_updated: DateTime<Utc>,
    pub version: String,
    pub architecture: String,
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub packages: Vec<Package>,
    pub total: usize,
    pub query: String,
    pub page: usize,
    pub per_page: usize,
}

pub struct Repository {
    pub root_path: PathBuf,
    pub index_path: PathBuf,
    pub architectures: Vec<String>,
    pub components: Vec<String>,
}

impl Repository {
    pub fn new(root_path: PathBuf, index_path: PathBuf, architectures: Vec<String>, components: Vec<String>) -> Self {
        Self {
            root_path,
            index_path,
            architectures,
            components,
        }
    }

    pub async fn init(&self) -> Result<()> {
        fs::create_dir_all(&self.root_path).await?;
        fs::create_dir_all(&self.index_path).await?;
        
        for arch in &self.architectures {
            for comp in &self.components {
                let path = self.root_path.join(arch).join(comp);
                fs::create_dir_all(&path).await?;
            }
        }
        
        Ok(())
    }

    pub async fn add_package(&self, package_path: &Path, arch: &str, component: &str) -> Result<Package> {
        let package = self.parse_package(package_path).await?;
        let dest_dir = self.root_path.join(arch).join(component);
        fs::create_dir_all(&dest_dir).await?;
        
        let dest_path = dest_dir.join(package_path.file_name().unwrap());
        fs::copy(package_path, &dest_path).await?;
        
        self.update_index(arch, component).await?;
        
        Ok(package)
    }

    pub async fn remove_package(&self, name: &str, version: &str, arch: &str, component: &str) -> Result<()> {
        let package_dir = self.root_path.join(arch).join(component);
        let pattern = format!("{}-{}*", name, version);
        
        for entry in WalkDir::new(&package_dir).max_depth(1) {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with(&format!("{}-{}", name, version)) {
                fs::remove_file(entry.path()).await?;
            }
        }
        
        self.update_index(arch, component).await?;
        
        Ok(())
    }

    pub async fn get_package(&self, name: &str, version: Option<&str>, arch: &str, component: &str) -> Result<Package> {
        let index = self.load_index(arch, component).await?;
        
        if let Some(packages) = index.packages.get(name) {
            if let Some(ver) = version {
                packages.iter()
                    .find(|p| p.version == ver)
                    .cloned()
                    .ok_or_else(|| RepoError::PackageNotFound(format!("{}-{}", name, ver)))
            } else {
                packages.iter()
                    .max_by_key(|p| p.build_date)
                    .cloned()
                    .ok_or_else(|| RepoError::PackageNotFound(name.to_string()))
            }
        } else {
            Err(RepoError::PackageNotFound(name.to_string()))
        }
    }

    pub async fn search(&self, query: &str, arch: Option<&str>, component: Option<&str>, page: usize, per_page: usize) -> Result<SearchResult> {
        let mut all_packages = Vec::new();
        
        let arches = arch.map(|a| vec![a.to_string()]).unwrap_or_else(|| self.architectures.clone());
        let comps = component.map(|c| vec![c.to_string()]).unwrap_or_else(|| self.components.clone());
        
        for a in &arches {
            for c in &comps {
                let index = self.load_index(a, c).await?;
                for packages in index.packages.values() {
                    for pkg in packages {
                        if self.matches_query(pkg, query) {
                            all_packages.push(pkg.clone());
                        }
                    }
                }
            }
        }
        
        let total = all_packages.len();
        let start = page * per_page;
        let end = (start + per_page).min(total);
        let packages = all_packages[start..end].to_vec();
        
        Ok(SearchResult {
            packages,
            total,
            query: query.to_string(),
            page,
            per_page,
        })
    }

    pub async fn compare_versions(&self, name: &str, version1: &str, version2: &str, arch: &str, component: &str) -> Result<VersionComparison> {
        let pkg1 = self.get_package(name, Some(version1), arch, component).await?;
        let pkg2 = self.get_package(name, Some(version2), arch, component).await?;
        
        let version1 = pkg1.version.clone();
        let version2 = pkg2.version.clone();
        let cmp = self.compare_version_strings(&version1, &version2);
        
        Ok(VersionComparison {
            package: name.to_string(),
            version1,
            version2,
            comparison: cmp,
            differences: self.find_differences(&pkg1, &pkg2),
        })
    }

    pub async fn get_download_url(&self, name: &str, version: &str, arch: &str, component: &str) -> Result<String> {
        let pkg = self.get_package(name, Some(version), arch, component).await?;
        Ok(format!("/packages/{}/{}/{}-{}-{}.xbps", arch, component, name, version, arch))
    }

    async fn parse_package(&self, path: &Path) -> Result<Package> {
        let data = fs::read(path).await?;
        
        let package = Package {
            name: "example".to_string(),
            version: "1.0.0".to_string(),
            revision: "1".to_string(),
            architecture: "x86_64".to_string(),
            component: "base".to_string(),
            description: "Example package".to_string(),
            maintainer: "RustOS Team <team@rustos.org>".to_string(),
            license: "MIT".to_string(),
            homepage: "https://rustos.org".to_string(),
            build_date: Utc::now(),
            install_date: None,
            size: data.len() as u64,
            installed_size: data.len() as u64 * 2,
            checksum: hex::encode(blake3::hash(&data).as_bytes()),
            checksum_type: "blake3".to_string(),
            dependencies: vec![],
            provides: vec![],
            conflicts: vec![],
            replaces: vec![],
            suggests: vec![],
            files: vec![],
            signature: None,
        };
        
        Ok(package)
    }

    pub async fn load_index(&self, arch: &str, component: &str) -> Result<RepositoryIndex> {
        let index_file = self.index_path.join(arch).join(component).join("repodata.json.zst");
        
        if !index_file.exists() {
            return Ok(RepositoryIndex {
                packages: HashMap::new(),
                last_updated: Utc::now(),
                version: "1.0".to_string(),
                architecture: arch.to_string(),
                component: component.to_string(),
            });
        }
        
        let data = fs::read(&index_file).await?;
        let decompressed = zstd::decode_all(&data[..])?;
        let index: RepositoryIndex = serde_json::from_slice(&decompressed)?;
        
        Ok(index)
    }

    pub async fn update_index(&self, arch: &str, component: &str) -> Result<()> {
        let package_dir = self.root_path.join(arch).join(component);
        let mut packages = HashMap::new();
        
        for entry in WalkDir::new(&package_dir).max_depth(1) {
            let entry = entry?;
            if entry.path().extension().map_or(false, |ext| ext == "xbps") {
                let pkg = self.parse_package(entry.path()).await?;
                packages.entry(pkg.name.clone()).or_insert_with(Vec::new).push(pkg);
            }
        }
        
        let index = RepositoryIndex {
            packages,
            last_updated: Utc::now(),
            version: "1.0".to_string(),
            architecture: arch.to_string(),
            component: component.to_string(),
        };
        
        let index_dir = self.index_path.join(arch).join(component);
        fs::create_dir_all(&index_dir).await?;
        
        let json = serde_json::to_vec(&index)?;
        let compressed = zstd::encode_all(&json[..], 3)?;
        let index_file = index_dir.join("repodata.json.zst");
        fs::write(&index_file, compressed).await?;
        
        Ok(())
    }

    fn matches_query(&self, pkg: &Package, query: &str) -> bool {
        let query = query.to_lowercase();
        pkg.name.to_lowercase().contains(&query)
            || pkg.description.to_lowercase().contains(&query)
            || pkg.dependencies.iter().any(|d| d.name.to_lowercase().contains(&query))
    }

    fn compare_version_strings(&self, v1: &str, v2: &str) -> VersionOrdering {
        let v1_parts: Vec<&str> = v1.split('.').collect();
        let v2_parts: Vec<&str> = v2.split('.').collect();
        
        for (a, b) in v1_parts.iter().zip(v2_parts.iter()) {
            let a_num: u64 = a.parse().unwrap_or(0);
            let b_num: u64 = b.parse().unwrap_or(0);
            
            if a_num < b_num {
                return VersionOrdering::Less;
            } else if a_num > b_num {
                return VersionOrdering::Greater;
            }
        }
        
        if v1_parts.len() < v2_parts.len() {
            VersionOrdering::Less
        } else if v1_parts.len() > v2_parts.len() {
            VersionOrdering::Greater
        } else {
            VersionOrdering::Equal
        }
    }

    fn find_differences(&self, pkg1: &Package, pkg2: &Package) -> Vec<String> {
        let mut diffs = Vec::new();
        
        if pkg1.description != pkg2.description {
            diffs.push("Description changed".to_string());
        }
        if pkg1.dependencies != pkg2.dependencies {
            diffs.push("Dependencies changed".to_string());
        }
        if pkg1.size != pkg2.size {
            diffs.push(format!("Size changed: {} -> {}", pkg1.size, pkg2.size));
        }
        if pkg1.checksum != pkg2.checksum {
            diffs.push("Checksum changed (rebuild)".to_string());
        }
        
        diffs
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionComparison {
    pub package: String,
    pub version1: String,
    pub version2: String,
    pub comparison: VersionOrdering,
    pub differences: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum VersionOrdering {
    Less,
    Equal,
    Greater,
}

impl std::fmt::Display for VersionOrdering {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VersionOrdering::Less => write!(f, "<"),
            VersionOrdering::Equal => write!(f, "="),
            VersionOrdering::Greater => write!(f, ">"),
        }
    }
}