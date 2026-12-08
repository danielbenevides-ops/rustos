//! Index manipulation commands: add, clean, remove-obsoletes

use crate::error::{Result, XbpsRindexError};
use crate::xbps::{Handle, Dictionary, Array, xbps_repo_lock, xbps_repo_unlock, xbps_repo_open, xbps_repo_release, xbps_dictionary_count, xbps_dictionary_copy_mutable, xbps_dictionary_all_keys, xbps_object_release, xbps_array_foreach_cb_multi};
use crate::repo::repodata_flush;
use crate::util::{dirname, xbps_pkg_name, xbps_pkg_arch_match, xbps_cmpver, xbps_pkg_reverts, xbps_file_sha256, xbps_dictionary_set_uint64};
use crate::cstr;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use libc::{stat, c_ulonglong};
use log::{error, info, warn, debug};

const XBPS_NAME_SIZE: usize = 64;

/// Add packages to repository index
pub fn index_add(handle: &mut Handle, packages: &[PathBuf], force: bool, compression: Option<String>, architecture: Option<String>) -> Result<()> {
    if packages.is_empty() {
        return Err(XbpsRindexError::MissingArgument("repository directory".to_string()));
    }
    if packages.len() < 2 {
        return Err(XbpsRindexError::MissingArgument("package files".to_string()));
    }

    // First argument is the repo directory
    let repo_path = &packages[0];
    let repo_cstr = CString::new(repo_path.to_string_lossy().as_ref())?;
    
    // Remaining arguments are package files
    let pkg_files = &packages[1..];

    // Use provided architecture or fall back to handle's target/native arch
    let arch = architecture.unwrap_or_else(|| handle.target_arch().unwrap_or_else(|| handle.native_arch()));
    let arch_cstr = CString::new(arch.clone())?;
    
    // Lock repository
    let lockfd = unsafe { crate::xbps::xbps_repo_lock(repo_cstr.as_ptr(), arch_cstr.as_ptr()) };
    if lockfd < 0 {
        return Err(XbpsRindexError::RepoLockFailed(format!("cannot lock repository: {}", std::io::Error::last_os_error())));
    }

    // Open repository
    let repo = unsafe { crate::xbps::xbps_repo_open(handle.as_mut_ptr(), repo_cstr.as_ptr()) };
    if repo.is_null() && std::io::Error::last_os_error().raw_os_error() != Some(libc::ENOENT) {
        unsafe { crate::xbps::xbps_repo_unlock(repo_cstr.as_ptr(), arch_cstr.as_ptr(), lockfd) };
        return Err(XbpsRindexError::RepoOpenFailed(format!("cannot read repository data: {}", std::io::Error::last_os_error())));
    }

    // Get or create index, stage, meta dictionaries
    let (index, stage, meta) = if !repo.is_null() {
        let repo_ref = unsafe { &*repo };
        (
            Dictionary::from_ptr(unsafe { crate::xbps::xbps_dictionary_copy_mutable(repo_ref.index) }),
            Dictionary::from_ptr(unsafe { crate::xbps::xbps_dictionary_copy_mutable(repo_ref.stage) }),
            if repo_ref.idxmeta.is_null() {
                None
            } else {
                Some(Dictionary::from_ptr(unsafe { crate::xbps::xbps_dictionary_copy_mutable(repo_ref.idxmeta) }))
            }
        )
    } else {
        (Dictionary::new().ok_or(XbpsRindexError::Internal("failed to create index dict".to_string()))?,
         Dictionary::new().ok_or(XbpsRindexError::Internal("failed to create stage dict".to_string()))?,
         None)
    };

    // Process each package file
    for pkg_file in pkg_files {
        let file_cstr = CString::new(pkg_file.to_string_lossy().as_ref())?;
        if let Err(e) = index_add_pkg(handle, &index, &stage, &file_cstr, force) {
            // Release resources before returning error
            unsafe {
                crate::xbps::xbps_object_release(index.as_ptr() as *mut c_void);
                crate::xbps::xbps_object_release(stage.as_ptr() as *mut c_void);
                if let Some(ref m) = meta {
                    crate::xbps::xbps_object_release(m.as_ptr() as *mut c_void);
                }
                if !repo.is_null() {
                    crate::xbps::xbps_repo_release(repo);
                }
                crate::xbps::xbps_repo_unlock(repo_cstr.as_ptr(), arch_cstr.as_ptr(), lockfd);
            }
            return Err(e);
        }
    }

    // Also directly copy stage entries to index using the dictionary API
    // Get all keys from stage and copy each entry to index
    let stage_keys2 = unsafe { crate::xbps::xbps_dictionary_all_keys(stage.as_ptr()) };
    if !stage_keys2.is_null() {
        // Iterate through stage keys and copy to index
        let count = unsafe { crate::xbps::xbps_array_count(stage_keys2) };
        for i in 0..count {
            let mut key_ptr: *const c_char = ptr::null();
            unsafe { crate::xbps::xbps_array_get_cstring_nocopy(stage_keys2, i, &mut key_ptr) };
            if !key_ptr.is_null() {
                let key_cstr = unsafe { CStr::from_ptr(key_ptr) };
                let key_str = key_cstr.to_str().unwrap_or("");
                // Get the value from stage
                let key_cstr2 = CString::new(key_str).unwrap();
                let val = unsafe { crate::xbps::xbps_dictionary_get(stage.as_ptr(), key_cstr2.as_ptr()) };
                if !val.is_null() {
                    // Set in index
                    unsafe { crate::xbps::xbps_dictionary_set(index.as_ptr(), key_cstr2.as_ptr(), val) };
                }
            }
        }
        unsafe { crate::xbps::xbps_object_release(stage_keys2 as *mut c_void) };
    }
    
    // Commit changes
    let compression = compression.unwrap_or_else(|| "zstd".to_string());
    let compression_cstr = CString::new(compression)?;
    let repo_path_str = repo_path.to_string_lossy().to_string();
    let r = repodata_flush(&repo_path_str, &arch, &index, &stage, meta.as_ref(), &compression_cstr);
    if r < 0 {
        error!("failed to write repodata: {}", std::io::Error::last_os_error());
    } else {
        info!("index: {} packages registered.", unsafe { xbps_dictionary_count(index.as_ptr()) });
    }

    // Cleanup
    unsafe {
        crate::xbps::xbps_object_release(index.as_ptr() as *mut c_void);
        crate::xbps::xbps_object_release(stage.as_ptr() as *mut c_void);
        if let Some(m) = meta {
            crate::xbps::xbps_object_release(m.as_ptr() as *mut c_void);
        }
        if !repo.is_null() {
            crate::xbps::xbps_repo_release(repo);
        }
        crate::xbps::xbps_repo_unlock(repo_cstr.as_ptr(), arch_cstr.as_ptr(), lockfd);
    }

    Ok(())
}

/// Add a single package to the index
fn index_add_pkg(handle: &mut Handle, index: &Dictionary, stage: &Dictionary, file: &CString, force: bool) -> Result<()> {
    // Read metadata from package
    let file_str = file.to_str().map_err(|_| XbpsRindexError::InvalidArgument("invalid file path".to_string()))?;
    let binpkgd = unsafe { crate::xbps::xbps_archive_fetch_plist(file.as_ptr(), cstr!("/props.plist").as_ptr()) };
    if binpkgd.is_null() {
        warn!("index: failed to read props.plist metadata for `{}', skipping!", file_str);
        return Ok(());
    }
    let binpkgd = Dictionary::from_ptr(binpkgd);

    // Get architecture and pkgver
    let arch = binpkgd.get_cstring("architecture").ok_or(XbpsRindexError::InvalidArgument("missing architecture".to_string()))?;
    let pkgver = binpkgd.get_cstring("pkgver").ok_or(XbpsRindexError::InvalidArgument("missing pkgver".to_string()))?;

    // Check architecture match
    if !unsafe { crate::xbps::xbps_pkg_arch_match(handle.as_mut_ptr(), CString::new(arch.clone())?.as_ptr(), ptr::null()) } {
        warn!("index: ignoring {}, unmatched arch ({})", pkgver, arch);
        return Ok(());
    }

    // Extract pkgname from pkgver
    let mut pkgname = vec![0u8; XBPS_NAME_SIZE];
    let pkgname_cstr = CString::new(pkgver.clone())?;
    if !unsafe { crate::xbps::xbps_pkg_name(pkgname.as_mut_ptr() as *mut c_char, XBPS_NAME_SIZE, pkgname_cstr.as_ptr()) } {
        return Err(XbpsRindexError::InvalidArgument(format!("invalid pkgver: {}", pkgver)));
    }
    let pkgname_str = String::from_utf8_lossy(&pkgname).trim_end_matches('\0').to_string();

    // Check if package exists in index or stage (using pkgver as key)
    let curpkgd = stage.get(&pkgver).or_else(|| index.get(&pkgver));

    if let Some(curpkgd) = curpkgd {
        if !force {
            let opkgver = curpkgd.get_cstring("pkgver").ok_or(XbpsRindexError::InvalidArgument("missing opkgver".to_string()))?;
            let oarch = curpkgd.get_cstring("architecture").ok_or(XbpsRindexError::InvalidArgument("missing oarch".to_string()))?;

            let pkgver_cstr = CString::new(pkgver.clone())?;
            let opkgver_cstr = CString::new(opkgver.clone())?;
            let cmp = unsafe { crate::xbps::xbps_cmpver(pkgver_cstr.as_ptr(), opkgver_cstr.as_ptr()) };

            // Handle reverts
            let mut final_cmp = cmp;
            if cmp < 0 {
                let binpkgd_cstr = CString::new(file_str)?;
                if unsafe { crate::xbps::xbps_pkg_reverts(binpkgd.as_ptr(), opkgver_cstr.as_ptr()) } {
                    final_cmp = 1;
                }
            } else if cmp > 0 {
                let curpkgd_cstr = CString::new(opkgver)?;
                if unsafe { crate::xbps::xbps_pkg_reverts(binpkgd.as_ptr(), pkgname_cstr.as_ptr()) } {
                    final_cmp = -1;
                }
            }

            if final_cmp <= 0 {
                warn!("index: skipping `{}' ({}), already registered.", pkgver, arch);
                return Ok(());
            }
        }
    }

    // Calculate SHA256
    let mut sha256 = vec![0u8; 65]; // XBPS_SHA256_SIZE
    let file_cstr = CString::new(file_str)?;
    if !unsafe { crate::xbps::xbps_file_sha256(sha256.as_mut_ptr() as *mut c_char, sha256.len(), file_cstr.as_ptr()) } {
        return Err(XbpsRindexError::CryptoError("failed to compute SHA256".to_string()));
    }
    let sha256_str = String::from_utf8_lossy(&sha256).trim_end_matches('\0').to_string();
    if binpkgd.set_cstring("filename-sha256", &sha256_str).is_err() {
        return Err(XbpsRindexError::Internal("failed to set filename-sha256".to_string()));
    }

    // Also set sha256 (used by xbps-install)
    if binpkgd.set_cstring("sha256", &sha256_str).is_err() {
        return Err(XbpsRindexError::Internal("failed to set sha256".to_string()));
    }

    // Get file size
    let mut st = unsafe { std::mem::zeroed::<stat>() };
    let file_cstr2 = CString::new(file_str)?;
    if unsafe { libc::stat(file_cstr2.as_ptr(), &mut st) } == -1 {
        return Err(XbpsRindexError::IoError(std::io::Error::last_os_error()));
    }
    if binpkgd.set_cstring("filename-size", &st.st_size.to_string()).is_err() {
        return Err(XbpsRindexError::Internal("failed to set filename-size".to_string()));
    }

    // Keep pkgname, version, and packaged-with for xbps-install compatibility
    // binpkgd.remove("pkgname");
    // binpkgd.remove("version");
    // binpkgd.remove("packaged-with");

    // Add to stage using pkgver as key (not pkgname)
    let pkgver_cstr = CString::new(pkgver.clone())?;
    if !unsafe { crate::xbps::xbps_dictionary_set(stage.as_ptr(), pkgver_cstr.as_ptr(), binpkgd.as_ptr() as *mut c_void) } {
        return Err(XbpsRindexError::Internal("failed to add package to stage".to_string()));
    }

    Ok(())
}

/// Clean repository index
pub fn index_clean(handle: &mut Handle, repodir: &Path, hashcheck: bool, compression: Option<String>) -> Result<()> {
    let repo_path = repodir.to_string_lossy().to_string();
    let repo_cstr = CString::new(repo_path.clone())?;
    let arch = handle.target_arch().unwrap_or_else(|| handle.native_arch());
    let arch_cstr = CString::new(arch.clone())?;

    // Lock repository
    let lockfd = unsafe { crate::xbps::xbps_repo_lock(repo_cstr.as_ptr(), arch_cstr.as_ptr()) };
    if lockfd < 0 {
        return Err(XbpsRindexError::RepoLockFailed(format!("cannot lock repository: {}", std::io::Error::last_os_error())));
    }

    // Open repository
    let repo = unsafe { crate::xbps::xbps_repo_open(handle.as_mut_ptr(), repo_cstr.as_ptr()) };
    if repo.is_null() {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        if errno == libc::ENOENT {
            unsafe { crate::xbps::xbps_repo_unlock(repo_cstr.as_ptr(), arch_cstr.as_ptr(), lockfd) };
            return Ok(());
        }
        unsafe { crate::xbps::xbps_repo_unlock(repo_cstr.as_ptr(), arch_cstr.as_ptr(), lockfd) };
        return Err(XbpsRindexError::RepoOpenFailed(format!("cannot read repository data: {}", std::io::Error::last_os_error())));
    }

    info!("Cleaning `{}` index, please wait...", repo_path);

    // Clean up repo
    let compression = compression.unwrap_or_else(|| "zstd".to_string());
    let compression_cstr = CString::new(compression)?;
    let r = cleanup_repo(handle, &repo_path, repo, hashcheck, &compression_cstr);

    unsafe {
        crate::xbps::xbps_repo_release(repo);
        crate::xbps::xbps_repo_unlock(repo_cstr.as_ptr(), arch_cstr.as_ptr(), lockfd);
    }

    if r < 0 {
        Err(XbpsRindexError::Internal("failed to clean repository".to_string()))
    } else {
        Ok(())
    }
}

fn cleanup_repo(handle: &mut Handle, repodir: &str, repo: *mut crate::xbps::xbps_repo, hashcheck: bool, compression: &CString) -> c_int {
    let repo_ref = unsafe { &*repo };
    let mut index = Dictionary::from_ptr(unsafe { crate::xbps::xbps_dictionary_copy_mutable(repo_ref.index) });
    let mut stage = Dictionary::from_ptr(unsafe { crate::xbps::xbps_dictionary_copy_mutable(repo_ref.stage) });

    let allkeys = unsafe { crate::xbps::xbps_dictionary_all_keys(index.as_ptr()) };
    let cleaner_ctx = CleanerCtx { repourl: repodir.to_string(), hashcheck, dict: index.as_ptr() };
    let _ = unsafe { crate::xbps::xbps_array_foreach_cb_multi(handle.as_mut_ptr(), allkeys, repo_ref.idx, idx_cleaner_cb, &cleaner_ctx as *const _ as *mut c_void) };
    unsafe { crate::xbps::xbps_object_release(allkeys as *mut c_void) };

    let allkeys = unsafe { crate::xbps::xbps_dictionary_all_keys(stage.as_ptr()) };
    let cleaner_ctx = CleanerCtx { repourl: repodir.to_string(), hashcheck, dict: stage.as_ptr() };
    let _ = unsafe { crate::xbps::xbps_array_foreach_cb_multi(handle.as_mut_ptr(), allkeys, repo_ref.idx, idx_cleaner_cb, &cleaner_ctx as *const _ as *mut c_void) };
    unsafe { crate::xbps::xbps_object_release(allkeys as *mut c_void) };

    let repo_ref = unsafe { &*repo };
    if unsafe { crate::xbps::xbps_dictionary_equals(index.as_ptr(), repo_ref.index) } &&
       unsafe { crate::xbps::xbps_dictionary_equals(stage.as_ptr(), repo_ref.stage) } {
        return 0;
    }

    let arch = CString::new(handle.native_arch()).unwrap();
    let idxmeta_dict = Dictionary::from_ptr(repo_ref.idxmeta);
    let r = repodata_flush(repodir, &arch.to_string_lossy(), &index, &stage, Some(&idxmeta_dict), compression);
    if r < 0 {
        error!("failed to write repodata: {}", std::io::Error::last_os_error());
        return r;
    }
    info!("stage: {} packages registered.", unsafe { xbps_dictionary_count(stage.as_ptr()) });
    info!("index: {} packages registered.", unsafe { xbps_dictionary_count(index.as_ptr()) });
    0
}

struct CleanerCtx {
    repourl: String,
    hashcheck: bool,
    dict: crate::xbps::xbps_dictionary_t,
}

extern "C" fn idx_cleaner_cb(
    _xhp: *mut crate::xbps::xbps_handle,
    obj: crate::xbps::xbps_object_t,
    _key: *const c_char,
    arg: *mut c_void,
    _done: *mut bool,
) -> c_int {
    let ctx = unsafe { &*(arg as *const CleanerCtx) };
    let obj_dict = Dictionary::from_ptr(obj as crate::xbps::xbps_dictionary_t);
    
    let arch = obj_dict.get_cstring("architecture").unwrap_or_default();
    let pkgver = obj_dict.get_cstring("pkgver").unwrap_or_default();

    debug!("{}: checking {} [{}] ...", ctx.repourl, pkgver, arch);

    let path = format!("{}/{}.{}.xbps", ctx.repourl, pkgver, arch);
    if std::fs::metadata(&path).is_err() {
        goto_remove(obj_dict);
        return 0;
    }

    if ctx.hashcheck {
        let sha256 = obj_dict.get_cstring("filename-sha256").unwrap_or_default();
        let path_buf = Path::new(&path);
        if crate::util::xbps_file_sha256_check(path_buf, &sha256) != 0 {
            goto_remove(obj_dict);
        }
    }

    0
}

fn goto_remove(obj_dict: Dictionary) {
    let pkgver = obj_dict.get_cstring("pkgver").unwrap_or_default();
    let mut pkgname = vec![0u8; XBPS_NAME_SIZE];
    let pkgver_cstr = CString::new(pkgver.clone()).unwrap();
    if !unsafe { crate::xbps::xbps_pkg_name(pkgname.as_mut_ptr() as *mut c_char, XBPS_NAME_SIZE, pkgver_cstr.as_ptr()) } {
        error!("invalid pkgver: {}", pkgver);
        return;
    }
    let pkgname_str = String::from_utf8_lossy(&pkgname).trim_end_matches('\0').to_string();
    unsafe { crate::xbps::xbps_dictionary_remove(obj_dict.as_ptr(), CString::new(pkgname_str).unwrap().as_ptr()) };
    info!("index: removed pkg {}", pkgver);
}

