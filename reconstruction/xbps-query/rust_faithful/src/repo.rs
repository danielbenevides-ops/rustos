use std::collections::HashMap;
use std::path::PathBuf;

use crate::error::{Result, XbpsQueryError};
use crate::xbps::*;

pub struct Repository {
    pub uri: String,
    pub index: plist::Dictionary,
    pub staged: plist::Dictionary,
    pub meta: plist::Dictionary,
    pub is_signed: bool,
}

pub struct RepoPool {
    pub repositories: Vec<Repository>,
}

impl RepoPool {
    pub fn new(repositories: &[String], _rootdir: &str, _cachedir: &str, _flags: u32) -> Result<Self> {
        let mut repos = Vec::new();
        for uri in repositories {
            let repo = Self::load_repository(uri)?;
            repos.push(repo);
        }
        Ok(RepoPool { repositories: repos })
    }

    fn load_repository(uri: &str) -> Result<Repository> {
        let index_path = format!("{}/{}", uri.trim_end_matches('/'), "index.plist");
        let stage_path = format!("{}/{}", uri.trim_end_matches('/'), "stage.plist");
        let meta_path = format!("{}/{}", uri.trim_end_matches('/'), "index-meta.plist");

        let index = dict_internalize(&index_path).ok().unwrap_or_default();
        let staged = dict_internalize(&stage_path).ok().unwrap_or_default();
        let meta = dict_internalize(&meta_path).ok().unwrap_or_default();

        let is_signed = meta.get("signature").is_some();

        Ok(Repository {
            uri: uri.to_string(),
            index,
            staged,
            meta,
            is_signed,
        })
    }

    pub fn foreach<F>(&self, mut f: F) -> Result<()>
    where
        F: FnMut(&Repository) -> Result<bool>,
    {
        for repo in &self.repositories {
            let done = f(repo)?;
            if done {
                break;
            }
        }
        Ok(())
    }

    pub fn get_pkg(&self, pkg: &str) -> Option<&plist::Dictionary> {
        for repo in &self.repositories {
            if let Some(pkgd) = repo.index.get(pkg).and_then(|v| v.as_dictionary()) {
                return Some(pkgd);
            }
            if let Some(pkgd) = repo.staged.get(pkg).and_then(|v| v.as_dictionary()) {
                return Some(pkgd);
            }
        }
        None
    }

    pub fn get_virtualpkg(&self, pkg: &str) -> Option<&plist::Dictionary> {
        for repo in &self.repositories {
            for (_, val) in &repo.index {
                if let Some(pkgd) = val.as_dictionary() {
                    if let Some(provides) = pkgd.get("provides").and_then(|v| v.as_array()) {
                        for v in provides {
                            if v.as_string() == Some(pkg) {
                                return Some(pkgd);
                            }
                        }
                    }
                    if let Some(provides) = pkgd.get("provides").and_then(|v| v.as_array()) {
                        for v in provides {
                            if pkgpattern_match(v.as_string().unwrap_or(""), pkg) != 0 {
                                return Some(pkgd);
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn get_pkg_revdeps(&self, pkg: &str) -> Option<Vec<String>> {
        let mut revdeps = Vec::new();
        for repo in &self.repositories {
            for (pkgver, val) in &repo.index {
                if let Some(pkgd) = val.as_dictionary() {
                    if let Some(run_depends) = pkgd.get("run_depends").and_then(|v| v.as_array()) {
                        for dep in run_depends {
                            if dep.as_string() == Some(pkg) || pkgpattern_match(dep.as_string().unwrap_or(""), pkg) != 0 {
                                revdeps.push(pkgver.clone());
                                break;
                            }
                        }
                    }
                }
            }
        }
        if revdeps.is_empty() { None } else { Some(revdeps) }
    }

    pub fn get_pkg_fulldeptree(&self, pkg: &str) -> Option<Vec<String>> {
        self.get_pkg_revdeps(pkg)
    }
}

fn dict_internalize(path: &str) -> std::result::Result<plist::Dictionary, i32> {
    // Handle file:// URIs on Windows
    let path = if path.starts_with("file://") {
        let p = &path[7..];
        #[cfg(windows)]
        {
            // Windows file:// URIs may have leading slash: /H:/path -> H:/path
            if p.starts_with('/') && p.len() >= 3 && p.as_bytes()[2] == b':' {
                &p[1..]
            } else {
                p
            }
        }
        #[cfg(not(windows))]
        {
            p
        }
    } else {
        path
    };
    let data = std::fs::read(path).map_err(|e| errno_of(&e))?;
    match plist::Value::from_reader_xml(std::io::Cursor::new(data)) {
        Ok(plist::Value::Dictionary(d)) => Ok(d),
        _ => Err(EINVAL),
    }
}

fn errno_of(e: &std::io::Error) -> i32 {
    #[cfg(unix)]
    if let Some(r) = e.raw_os_error() {
        return r;
    }
    match e.kind() {
        std::io::ErrorKind::NotFound => ENOENT,
        std::io::ErrorKind::PermissionDenied => EACCES,
        std::io::ErrorKind::AlreadyExists => EEXIST,
        std::io::ErrorKind::InvalidInput | std::io::ErrorKind::InvalidData => EINVAL,
        std::io::ErrorKind::NotADirectory => ENOTDIR,
        std::io::ErrorKind::IsADirectory => EISDIR,
        std::io::ErrorKind::WouldBlock => EWOULDBLOCK,
        std::io::ErrorKind::OutOfMemory => ENOMEM,
        _ => EIO,
    }
}

mod xbps {
    pub const ENOENT: i32 = 2;
    pub const EIO: i32 = 5;
    pub const ENOMEM: i32 = 12;
    pub const EACCES: i32 = 13;
    pub const EEXIST: i32 = 17;
    pub const ENOTDIR: i32 = 20;
    pub const EISDIR: i32 = 21;
    pub const EINVAL: i32 = 22;
    pub const ERANGE: i32 = 34;
    pub const EWOULDBLOCK: i32 = 11;
    pub const ELOOP: i32 = 40;
}