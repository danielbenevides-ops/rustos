//! Linux-specific implementation for xbps-uunshare

#[cfg(target_os = "linux")]
mod imp {
    use nix::mount::{mount, MsFlags};
    use nix::sched::{unshare, CloneFlags};
    use nix::unistd::{chdir, chroot, execvp, getgid, getuid};
    use std::ffi::CString;
    use std::fs;
    use std::os::unix::io::AsRawFd;
    use std::path::PathBuf;

    use crate::error::{Result, XbpsUunshareError};
    use crate::cli::BindMount;

    pub fn run_unshare(
        chroot_dir: &PathBuf,
        cmd: &str,
        cmd_args: &[String],
        bind_mounts: &[BindMount],
    ) -> Result<()> {
        // Get current uid/gid
        let uid = getuid();
        let gid = getgid();

        // Unshare namespaces: user, mount, ipc, uts
        // Note: CLONE_NEWPID is not used in uunshare (unlike uchroot)
        let clone_flags = CloneFlags::CLONE_NEWUSER
            | CloneFlags::CLONE_NEWNS
            | CloneFlags::CLONE_NEWIPC
            | CloneFlags::CLONE_NEWUTS;

        // Safety: unshare is a syscall
        unsafe {
            unshare(clone_flags).map_err(|e| {
                XbpsUunshareError::NamespaceError(format!("failed to unshare from the current namespace: {}", e))
            })?;
        }

        // Setup uid/gid mappings
        setup_uid_gid_maps(uid, gid)?;

        // Bind mount required pseudo-filesystems
        bind_mount(chroot_dir, "/proc", None)?;
        bind_mount(chroot_dir, "/sys", None)?;
        bind_mount(chroot_dir, "/dev", None)?;

        // Bind mount user-specified directories
        for bm in bind_mounts {
            bind_mount(chroot_dir, &bm.src, Some(&bm.dest))?;
        }

        // Change to chroot directory
        chdir(chroot_dir).map_err(|e| XbpsUunshareError::ChrootError(format!("chdir to {}: {}", chroot_dir.display(), e)))?;

        // Bind mount the chroot directory to itself
        mount(
            Some("."),
            ".",
            None::<&str>,
            MsFlags::MS_BIND | MsFlags::MS_PRIVATE,
            None::<&str>,
        ).map_err(|e| XbpsUunshareError::MountError(format!("Failed to bind mount {}: {}", chroot_dir.display(), e)))?;

        // Move the chroot directory to / and chroot
        mount(
            Some(chroot_dir.to_str().unwrap()),
            "/",
            None::<&str>,
            MsFlags::MS_MOVE,
            None::<&str>,
        ).map_err(|e| XbpsUunshareError::MountError(format!("Failed to move {} as rootfs: {}", chroot_dir.display(), e)))?;

        chroot(".").map_err(|e| XbpsUunshareError::ChrootError(format!("Failed to chroot to {}: {}", chroot_dir.display(), e)))?;

        // Execute the command
        let cmd_cstr = CString::new(cmd)?;
        let args_cstr: Vec<CString> = std::iter::once(cmd_cstr.clone())
            .chain(cmd_args.iter().map(|a| CString::new(a.as_str()).unwrap()))
            .collect();

        // Safety: execvp replaces the current process; Ok is Infallible so only Err returns.
        let errno = match execvp(&cmd_cstr, &args_cstr) {
            Err(e) => e,
        };
        Err(XbpsUunshareError::ExecError(format!("Failed to execute command {}: {}", cmd, errno)))
    }

    fn setup_uid_gid_maps(uid: nix::unistd::Uid, gid: nix::unistd::Gid) -> Result<()> {
        // Write uid_map
        let uid_map = format!("{} {} 1\n", uid.as_raw(), uid.as_raw());
        let mut fd = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/proc/self/uid_map")
            .map_err(|e| XbpsUunshareError::NamespaceError(format!("failed to open /proc/self/uid_map rw: {}", e)))?;
        nix::unistd::write(fd.as_raw_fd(), uid_map.as_bytes())
            .map_err(|e| XbpsUunshareError::NamespaceError(format!("failed to write to /proc/self/uid_map: {}", e)))?;

        // Write setgroups to deny
        let _ = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/proc/self/setgroups")
            .and_then(|f| nix::unistd::write(f.as_raw_fd(), b"deny")
                .map_err(|e| std::io::Error::from_raw_os_error(e as i32)));

        // Write gid_map
        let gid_map = format!("{} {} 1\n", gid.as_raw(), gid.as_raw());
        let mut fd = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/proc/self/gid_map")
            .map_err(|e| XbpsUunshareError::NamespaceError(format!("failed to open /proc/self/gid_map rw: {}", e)))?;
        nix::unistd::write(fd.as_raw_fd(), gid_map.as_bytes())
            .map_err(|e| XbpsUunshareError::NamespaceError(format!("failed to write to /proc/self/gid_map: {}", e)))?;

        Ok(())
    }

    fn bind_mount(chroot_dir: &PathBuf, src: &str, dest: Option<&str>) -> Result<()> {
        let src_path = PathBuf::from(src);
        let mount_dest = chroot_dir.join(dest.unwrap_or(src.trim_start_matches('/')));

        // Ensure destination exists
        if !mount_dest.exists() {
            fs::create_dir_all(&mount_dest)
                .map_err(|e| XbpsUunshareError::MountError(format!("Failed to create mount point {}: {}", mount_dest.display(), e)))?;
        }

        // Change to source directory
        chdir(&src_path).map_err(|e| XbpsUunshareError::MountError(format!("chdir to {}: {}", src, e)))?;

        // Bind mount
        mount(
            Some("."),
            &mount_dest,
            None::<&str>,
            MsFlags::MS_BIND | MsFlags::MS_REC | MsFlags::MS_PRIVATE,
            None::<&str>,
        ).map_err(|e| XbpsUunshareError::MountError(format!("Failed to bind mount {} at {}: {}", src, mount_dest.display(), e)))?;

        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub use imp::run_unshare;

#[cfg(not(target_os = "linux"))]
pub fn run_unshare(
    _chroot_dir: &std::path::PathBuf,
    _cmd: &str,
    _cmd_args: &[String],
    _bind_mounts: &[crate::cli::BindMount],
) -> crate::error::Result<()> {
    Err(crate::error::XbpsUunshareError::UnsupportedPlatform(
        "xbps-uunshare requires Linux with user namespace support".to_string()
    ))
}