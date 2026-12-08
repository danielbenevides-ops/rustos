//! Remove obsolete packages command

use crate::error::{Result, XbpsRindexError};
use crate::xbps::{Handle, Dictionary, Array, xbps_repo_lock, xbps_repo_unlock, xbps_repo_open, xbps_repo_release, xbps_array_create, xbps_array_add_cstring, xbps_array_foreach_cb_multi, xbps_object_release};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::fs;
use std::io;
use log::{error, warn, debug, info};

/// Remove obsolete packages from repository
pub fn remove_obsoletes(handle: &mut Handle, repodir: &Path) -> Result<()> {
    let repo_path = repodir.to_string_lossy().to_string();
    let repo_cstr = CString::new(repo_path.clone())?;
    let arch = handle.target_arch().unwrap_or_else(|| handle.native_arch());
    let arch_cstr = CString::new(arch.clone())?;

    // Open repository
    let repo = unsafe { crate::xbps::xbps_repo_open(handle.as_mut_ptr(), repo_cstr.as_ptr()) };
    if repo.is_null() {
        let errno = io::Error::last_os_error().raw_os_error().unwrap_or(0);
        if errno == libc::ENOENT {
            return Ok(());
        }
        return Err(XbpsRindexError::RepoOpenFailed(format!("cannot read repository data: {}", io::Error::last_os_error())));
    }

    // Open directory
    let dir = fs::read_dir(&repo_path)?;
    
    // Create array to hold package filenames
    let array = unsafe { crate::xbps::xbps_array_create() };
    if array.is_null() {
        error!("failed to allocate array: {}", io::Error::last_os_error());
        unsafe { crate::xbps::xbps_repo_release(repo) };
        return Err(XbpsRindexError::Internal("failed to allocate array".to_string()));
    }

    // Build suffix for matching
    let suffix = format!(".{}.xbps", arch);
    let suffixlen = suffix.len();
    let noarch_suffix = ".noarch.xbps";
    let noarch_suffixlen = noarch_suffix.len();

    // Scan directory for package files
    for entry in dir {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let len = name.len();
        
        if name.starts_with('.') {
            continue;
        }
        
        if !match_suffix(&name, len, &suffix, suffixlen) &&
           !match_suffix(&name, len, noarch_suffix, noarch_suffixlen) {
            continue;
        }

        let name_cstr = CString::new(name.clone())?;
        if !unsafe { crate::xbps::xbps_array_add_cstring(array, name_cstr.as_ptr()) } {
            return Err(XbpsRindexError::Internal("failed to add string to array".to_string()));
        }
    }

    // Process packages
    let repo_ref = unsafe { &*repo };
    let r = unsafe { crate::xbps::xbps_array_foreach_cb_multi(handle.as_mut_ptr(), array, ptr::null_mut(), cleaner_cb, repo as *mut c_void) };

    unsafe {
        crate::xbps::xbps_repo_release(repo);
        crate::xbps::xbps_object_release(array as *mut c_void);
    }

    if r < 0 {
        return Err(XbpsRindexError::Internal("failed to remove obsoletes".to_string()));
    }

    Ok(())
}

fn match_suffix(str: &str, len: usize, suffix: &str, suffixlen: usize) -> bool {
    if len < suffixlen {
        return false;
    }
    &str[len - suffixlen..] == suffix
}

extern "C" fn cleaner_cb(
    _xhp: *mut crate::xbps::xbps_handle,
    obj: crate::xbps::xbps_object_t,
    _key: *const c_char,
    arg: *mut c_void,
    _done: *mut bool,
) -> c_int {
    let repo = unsafe { &*(arg as *const crate::xbps::xbps_repo) };
    let binpkg = unsafe { crate::xbps::xbps_string_cstring_nocopy(obj) };
    let binpkg_str = unsafe { CStr::from_ptr(binpkg).to_string_lossy().into_owned() };
    
    let pkgver = unsafe { crate::xbps::xbps_binpkg_pkgver(binpkg) };
    if pkgver.is_null() {
        warn!("{}: invalid pkgver in xbps filename", binpkg_str);
        return 0;
    }
    let pkgver_str = unsafe { CStr::from_ptr(pkgver).to_string_lossy().into_owned() };
    
    let mut pkgname = vec![0u8; 64];
    let pkgver_cstr = CString::new(pkgver_str.clone()).unwrap();
    if !unsafe { crate::xbps::xbps_pkg_name(pkgname.as_mut_ptr() as *mut c_char, 64, pkgver_cstr.as_ptr()) } {
        warn!("{}: invalid pkgver in xbps filename", binpkg_str);
        return 0;
    }
    let pkgname_str = String::from_utf8_lossy(&pkgname).trim_end_matches('\0').to_string();

    debug!("checking {} ({})", pkgver_str, binpkg_str);

    // Check if package exists in index or stage
    let in_stage = index_match_pkgver(repo.stage, &pkgname_str, &pkgver_str);
    let in_index = index_match_pkgver(repo.index, &pkgname_str, &pkgver_str);

    if in_stage || in_index {
        return 0;
    }

    // Remove package file and signatures
    remove_pkg(repo.uri, &binpkg_str);
    remove_sig(repo.uri, &binpkg_str, "sig");
    remove_sig(repo.uri, &binpkg_str, "sig2");

    info!("Removed obsolete package `{}'.", binpkg_str);
    0
}

fn index_match_pkgver(index: crate::xbps::xbps_dictionary_t, pkgname: &str, pkgver: &str) -> bool {
    if index.is_null() {
        return false;
    }
    let pkgname_cstr = CString::new(pkgname).unwrap();
    let pkgd = unsafe { crate::xbps::xbps_dictionary_get(index, pkgname_cstr.as_ptr()) };
    if pkgd.is_null() {
        return false;
    }
    let dict_pkgver = unsafe {
        let mut val: *const c_char = ptr::null();
        crate::xbps::xbps_dictionary_get_cstring_nocopy(pkgd, CString::new("pkgver").unwrap().as_ptr(), &mut val);
        if val.is_null() {
            return false;
        }
        CStr::from_ptr(val).to_string_lossy().into_owned()
    };
    dict_pkgver == pkgver
}

fn remove_pkg(repodir: *const c_char, file: &str) {
    let repodir_str = unsafe { CStr::from_ptr(repodir).to_string_lossy().into_owned() };
    let filepath = format!("{}/{}", repodir_str, file);
    let filepath_cstr = CString::new(filepath.clone()).unwrap();
    unsafe {
        if libc::remove(filepath_cstr.as_ptr()) == -1 && io::Error::last_os_error().raw_os_error() != Some(libc::ENOENT) {
            error!("failed to remove package file: {}: {}", filepath, io::Error::last_os_error());
        }
    }
}

fn remove_sig(repodir: *const c_char, file: &str, suffix: &str) {
    let repodir_str = unsafe { CStr::from_ptr(repodir).to_string_lossy().into_owned() };
    let sigpath = format!("{}/{}.{}", repodir_str, file, suffix);
    let sigpath_cstr = CString::new(sigpath.clone()).unwrap();
    unsafe {
        if libc::remove(sigpath_cstr.as_ptr()) == -1 && io::Error::last_os_error().raw_os_error() != Some(libc::ENOENT) {
            error!("failed to remove signature file: {}: {}", sigpath, io::Error::last_os_error());
        }
    }
}