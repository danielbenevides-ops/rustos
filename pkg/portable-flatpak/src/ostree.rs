//! OSTree repository operations for Flatpak.

use std::path::{Path, PathBuf};
use std::process::Command;
use portable_core::{Error, Result};
use tokio::process::Command as TokioCommand;

/// OSTree repository
pub struct OstreeRepo {
    path: PathBuf,
    mode: OstreeMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OstreeMode {
    Bare,
    Archive,
    BareUser,
}

impl OstreeRepo {
    /// Initialize a new OSTree repository
    pub async fn init(path: &Path) -> Result<Self> {
        let repo = Self {
            path: path.to_path_buf(),
            mode: OstreeMode::Bare,
        };
        
        let output = TokioCommand::new("ostree")
            .args(["init", "--mode=bare", "--repo", path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to init OSTree repo: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Internal(format!("OSTree init failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        Ok(repo)
    }

    /// Open existing repository
    pub fn open(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            mode: OstreeMode::Bare,
        }
    }

    /// Commit a directory tree
    pub async fn commit(&self, tree_path: &Path) -> Result<String> {
        let output = TokioCommand::new("ostree")
            .args([
                "commit",
                "--repo", self.path.to_str().unwrap(),
                "--branch", "app/com.example.App/x86_64/stable",
                "--subject", "Build commit",
                "--body", "Automated build",
                "--tree", &format!("dir={}", tree_path.to_str().unwrap()),
            ])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to commit: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Commit failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Extract commit hash from output
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if line.starts_with("Commit: ") {
                return Ok(line["Commit: ".len()..].trim().to_string());
            }
        }

        Err(Error::Internal("Failed to get commit hash".into()))
    }

    /// Create a bundle (single file)
    pub async fn create_bundle(&self, branch: &str, output: &Path) -> Result<()> {
        let output = TokioCommand::new("ostree")
            .args([
                "create-bundle",
                "--repo", self.path.to_str().unwrap(),
                output.to_str().unwrap(),
                branch,
            ])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to create bundle: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Bundle creation failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Pull from remote
    pub async fn pull(&self, remote: &str, branch: &str) -> Result<()> {
        let output = TokioCommand::new("ostree")
            .args([
                "pull",
                "--repo", self.path.to_str().unwrap(),
                remote,
                branch,
            ])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to pull: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Pull failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Push to remote
    pub async fn push(&self, remote: &str, branch: &str) -> Result<()> {
        let output = TokioCommand::new("ostree")
            .args([
                "push",
                "--repo", self.path.to_str().unwrap(),
                remote,
                branch,
            ])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to push: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Push failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// List refs
    pub async fn list_refs(&self) -> Result<Vec<String>> {
        let output = TokioCommand::new("ostree")
            .args(["refs", "--repo", self.path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to list refs: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("List refs failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout.lines().map(|s| s.trim().to_string()).collect())
    }

    /// Show commit metadata
    pub async fn show_commit(&self, commit: &str) -> Result<OstreeCommit> {
        let output = TokioCommand::new("ostree")
            .args(["show", "--repo", self.path.to_str().unwrap(), commit])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to show commit: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Show commit failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Parse commit info
        Ok(OstreeCommit::parse(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Verify repository
    pub async fn verify(&self) -> Result<bool> {
        let output = TokioCommand::new("ostree")
            .args(["fsck", "--repo", self.path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to verify repo: {}", e)))?;

        Ok(output.status.success())
    }

    /// Prune old commits
    pub async fn prune(&self, depth: u32) -> Result<()> {
        let output = TokioCommand::new("ostree")
            .args([
                "prune",
                "--repo", self.path.to_str().unwrap(),
                "--depth", &depth.to_string(),
            ])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to prune: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Prune failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Get repository path
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// OSTree commit metadata
#[derive(Debug, Clone)]
pub struct OstreeCommit {
    pub commit: String,
    pub parent: Option<String>,
    pub subject: String,
    pub body: String,
    pub date: String,
    pub version: String,
    pub checksum: String,
}

impl OstreeCommit {
    fn parse(output: &str) -> Self {
        let mut commit = String::new();
        let mut parent = None;
        let mut subject = String::new();
        let mut body = String::new();
        let mut date = String::new();
        let mut version = String::new();
        let mut checksum = String::new();

        for line in output.lines() {
            if line.starts_with("Commit: ") {
                commit = line["Commit: ".len()..].trim().to_string();
            } else if line.starts_with("Parent: ") {
                parent = Some(line["Parent: ".len()..].trim().to_string());
            } else if line.starts_with("Subject: ") {
                subject = line["Subject: ".len()..].trim().to_string();
            } else if line.starts_with("Body: ") {
                body = line["Body: ".len()..].trim().to_string();
            } else if line.starts_with("Date: ") {
                date = line["Date: ".len()..].trim().to_string();
            } else if line.starts_with("Version: ") {
                version = line["Version: ".len()..].trim().to_string();
            } else if line.starts_with("Checksum: ") {
                checksum = line["Checksum: ".len()..].trim().to_string();
            }
        }

        Self {
            commit,
            parent,
            subject,
            body,
            date,
            version,
            checksum,
        }
    }
}

/// OSTree remote
#[derive(Debug, Clone)]
pub struct OstreeRemote {
    pub name: String,
    pub url: String,
    pub gpg_key: Option<String>,
    pub branches: Vec<String>,
}

impl OstreeRemote {
    pub fn new(name: String, url: String) -> Self {
        Self {
            name,
            url,
            gpg_key: None,
            branches: Vec::new(),
        }
    }

    pub fn with_gpg_key(mut self, key: String) -> Self {
        self.gpg_key = Some(key);
        self
    }

    pub fn add_branch(&mut self, branch: String) {
        self.branches.push(branch);
    }
}

/// OSTree remote manager
pub struct OstreeRemoteManager {
    repo: OstreeRepo,
    remotes: Vec<OstreeRemote>,
}

impl OstreeRemoteManager {
    pub fn new(repo: OstreeRepo) -> Self {
        Self {
            repo,
            remotes: Vec::new(),
        }
    }

    pub async fn add_remote(&mut self, remote: OstreeRemote) -> Result<()> {
        let mut args = vec![
            "remote".to_string(),
            "add".to_string(),
            "--repo".to_string(),
            self.repo.path.to_str().unwrap().to_string(),
            remote.name.clone(),
            remote.url.clone(),
        ];

        if let Some(key) = &remote.gpg_key {
            args.push("--gpg-import".to_string());
            args.push(key.clone());
        }

        let output = TokioCommand::new("ostree")
            .args(&args)
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to add remote: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Add remote failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.remotes.push(remote);
        Ok(())
    }

    pub async fn remove_remote(&mut self, name: &str) -> Result<()> {
        let output = TokioCommand::new("ostree")
            .args([
                "remote", "delete",
                "--repo", self.repo.path.to_str().unwrap(),
                name,
            ])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to remove remote: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Remove remote failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        self.remotes.retain(|r| r.name != name);
        Ok(())
    }

    pub async fn list_remotes(&self) -> Result<Vec<OstreeRemote>> {
        let output = TokioCommand::new("ostree")
            .args(["remote", "list", "--repo", self.repo.path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to list remotes: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("List remotes failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Parse output
        Ok(self.remotes.clone())
    }
}