//! Command implementations for xbps-rindex

pub mod index;
pub mod remove_obsoletes;
pub mod sign;

use crate::error::{Result, XbpsRindexError};
use crate::xbps::Handle;
use crate::cli::Compression;

/// Dispatch command based on mode
pub fn dispatch(handle: &mut Handle, mode: crate::cli::Mode) -> Result<()> {
    use crate::cli::Mode;
    
    match mode {
        Mode::Add { packages, force, architecture } => {
            index::index_add(handle, &packages, force, None, architecture)
        }
        Mode::Clean { repodir, hashcheck } => {
            index::index_clean(handle, &repodir, hashcheck, None)
        }
        Mode::RemoveObsoletes { repodir } => {
            remove_obsoletes::remove_obsoletes(handle, &repodir)
        }
        Mode::Sign { repodir, privkey, signedby } => {
            sign::sign_repo(handle, &repodir, privkey, signedby, None)
        }
        Mode::SignPkg { packages, privkey, force } => {
            sign::sign_pkgs(handle, &packages, privkey, force)
        }
    }
}