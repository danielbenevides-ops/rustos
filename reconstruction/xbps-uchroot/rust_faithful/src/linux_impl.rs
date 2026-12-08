//! Linux-specific implementation for xbps-uchroot

#[cfg(target_os = "linux")]
mod imp {
    use nix::mount::{mount, umount2, MntFlags, MsFlags};
    use nix::sched::{unshare, CloneFlags};
    use nix::sys::signal::{Signal, SigAction, SaFlags, SigHandler, SigSet};
    use nix::unistd::{chdir, chroot, execvp, fork, getgid, getuid, ForkResult, write, waitpid};
    use nix::sys::wait::WaitStatus;
    use std::ffi::CString;
    use std::fs;
    use std::os::unix::io::AsRawFd;
    use std::path::PathBuf;
    use std::process;
    use tempfile::TempDir;

    use crate::error::{Result, XbpsUchrootError};
    use crate::cli::BindMount;

    static mut TMPDIR: Option<String> = None;
    static mut OVERLAYFS_ON_TMPFS: bool = false;

    pub fn run_uchroot(
        chroot_dir: &PathBuf,
        cmd: &str,
        cmd_args: &[String],
        bind_ro: &[String],
        bind_rw: &[String],
        overlayfs: bool,
        tmpfs: bool,
        tmpfs_opts: Option<String>,
    ) -> Result<()> {
        let ruid = getuid();
        let rgid = getgid();

        // Create tempdir if overlayfs is requested
        let (tmpdir, overlayfs_on_tmpfs) = if overlayfs {
            let template = format!("{}.XXXXXXXXXX", chroot_dir.display());
            let tmpdir = tempfile::Builder::new()
                .prefix(&format!("{}.", chroot_dir.file_name().unwrap().to_string_lossy()))
                .tempdir()
                .map_err(|e| XbpsUchrootError::MountError(format!("failed to create tmpdir: {}", e)))?;
            
            let path = tmpdir.path().to_path_buf();
            fs::create_dir_all(&path).map_err(|e| XbpsUchrootError::MountError(format!("failed to create tmpdir: {}", e)))?;
            
            // We need to keep the tempdir alive, so we leak it
            let path_str = path.to_string_lossy().to_string();
            std::mem::forget(tmpdir);
            
            // chown the tempdir
            nix::unistd::chown(&path, Some(ruid), Some(rgid))
                .map_err(|e| XbpsUchrootError::MountError(format!("chown tmpdir: {}", e)))?;
            
            (Some(path_str), tmpfs)
        } else {
            (None, false)
        };

        unsafe {
            TMPDIR = tmpdir.clone();
            OVERLAYFS_ON_TMPFS = tmpfs;
        }

        // Setup signal handlers for cleanup
        setup_signal_handlers()?;

        // Unshare namespaces: mount, ipc, uts, pid, user
        // Try with all flags first, then fallback without mount/ipc/uts/pid if in container
        let clone_flags = CloneFlags::CLONE_NEWUSER
            | CloneFlags::CLONE_NEWNS
            | CloneFlags::CLONE_NEWIPC
            | CloneFlags::CLONE_NEWUTS
            | CloneFlags::CLONE_NEWPID
            | CloneFlags::SIGCHLD;

        let container_flags = CloneFlags::CLONE_NEWUSER | CloneFlags::SIGCHLD;

        // Safety: unshare is a syscall
        let unshare_result = unsafe { unshare(clone_flags) };
        if unshare_result.is_err() {
            unsafe { unshare(container_flags) }
                .map_err(|e| XbpsUchrootError::NamespaceError(format!("clone: {}", e)))?;
        }

        // Fork child process
        match unsafe { fork() } {
            Ok(ForkResult::Child) => {
                // Child process
                child_process(chroot_dir, cmd, cmd_args, bind_ro, bind_rw, overlayfs, overlayfs_on_tmpfs, tmpfs_opts.as_deref(), ruid, rgid)
            }
            Ok(ForkResult::Parent { child }) => {
                // Parent process - wait for child
                loop {
                    match waitpid(child, None) {
                        Ok(WaitStatus::Exited(_, status)) => {
                            if let Some(tmpdir) = &tmpdir {
                                if !overlayfs_on_tmpfs {
                                    cleanup_overlayfs(tmpdir)?;
                                } else {
                                    // For tmpfs, just remove the directory
                                    let _ = fs::remove_dir_all(tmpdir);
                                }
                            }
                            process::exit(status);
                        }
                        Ok(WaitStatus::Signaled(_, _, _)) => {
                            if let Some(tmpdir) = &tmpdir {
                                cleanup_overlayfs(tmpdir)?;
                            }
                            process::exit(1);
                        }
                        Err(nix::Error::EINTR) => continue,
                        Err(e) => return Err(XbpsUchrootError::WaitError(format!("waitpid: {}", e))),
                        _ => continue,
                    }
                }
            }
            Err(e) => Err(XbpsUchrootError::NamespaceError(format!("fork: {}", e))),
        }
    }

    fn setup_signal_handlers() -> Result<()> {
        let handler = SigHandler::Handler(sighandler_cleanup);
        let sa = SigAction::new(handler, SaFlags::empty(), SigSet::empty());
        
        unsafe {
            nix::sys::signal::sigaction(Signal::SIGINT, &sa)
                .map_err(|e| XbpsUchrootError::NamespaceError(format!("sigaction SIGINT: {}", e)))?;
            nix::sys::signal::sigaction(Signal::SIGTERM, &sa)
                .map_err(|e| XbpsUchrootError::NamespaceError(format!("sigaction SIGTERM: {}", e)))?;
            nix::sys::signal::sigaction(Signal::SIGQUIT, &sa)
                .map_err(|e| XbpsUchrootError::NamespaceError(format!("sigaction SIGQUIT: {}", e)))?;
        }
        Ok(())
    }

    extern "C" fn sighandler_cleanup(signum: i32) {
        unsafe {
            if let Some(tmpdir) = &TMPDIR {
                if !OVERLAYFS_ON_TMPFS {
                    let _ = cleanup_overlayfs(tmpdir);
                }
            }
        }
        process::exit(signum);
    }

    fn cleanup_overlayfs(tmpdir: &str) -> Result<()> {
        // Recursively remove the temporary dir
        fn walk_dir(path: &std::path::Path) -> Result<()> {
            if path.is_dir() {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_dir() {
                        walk_dir(&path)?;
                        fs::remove_dir(&path)?;
                    } else {
                        fs::remove_file(&path)?;
                    }
                }
            }
            Ok(())
        }

        walk_dir(std::path::Path::new(tmpdir))?;
        fs::remove_dir(tmpdir)?;
        Ok(())
    }

    fn child_process(
        chroot_dir: &PathBuf,
        cmd: &str,
        cmd_args: &[String],
        bind_ro: &[String],
        bind_rw: &[String],
        overlayfs: bool,
        overlayfs_on_tmpfs: bool,
        tmpfs_opts: Option<&str>,
        ruid: nix::unistd::Uid,
        rgid: nix::unistd::Gid,
    ) -> Result<()> {
        // Restrict privileges
        unsafe {
            nix::sys::prctl::set_no_new_privs(true)
                .map_err(|e| XbpsUchrootError::NamespaceError(format!("prctl PR_SET_NO_NEW_PRIVS: {}", e)))?;
            
            use nix::sys::prctl::Securebits;
            nix::sys::prctl::set_securebits(Securebits::empty()
                | Securebits::NO_ROOT
                | Securebits::NO_ROOT_LOCKED)
                .map_err(|e| XbpsUchrootError::NamespaceError(format!("prctl PR_SET_SECUREBITS: {}", e)))?;
        }

        // Mount / as private
        mount(
            None::<&str>,
            "/",
            None::<&str>,
            MsFlags::MS_PRIVATE | MsFlags::MS_REC,
            None::<&str>,
        ).map_err(|e| XbpsUchrootError::MountError(format!("Failed to mount / private: {}", e)))?;

        // Setup overlayfs if requested
        let chroot_dir = if overlayfs {
            setup_overlayfs(chroot_dir, ruid, rgid, overlayfs_on_tmpfs, tmpfs_opts)?
        } else {
            chroot_dir.to_path_buf()
        };

        // Mount /proc
        let proc_mount = chroot_dir.join("proc");
        fs::create_dir_all(&proc_mount)?;
        if mount(Some("proc"), &proc_mount, Some("proc"), MsFlags::MS_MGC_VAL | MsFlags::MS_PRIVATE | MsFlags::MS_RDONLY, None::<&str>).is_err() {
            // Try bind mount
            add_bind_mount(chroot_dir.as_path(), "/proc", "/proc", true)?;
        }

        // Bind mount /sys, /dev (ro) and /dev/shm (rw)
        add_bind_mount(chroot_dir.as_path(), "/sys", "/sys", true)?;
        add_bind_mount(chroot_dir.as_path(), "/dev", "/dev", true)?;
        add_bind_mount(chroot_dir.as_path(), "/dev/shm", "/dev/shm", false)?;

        // Bind mount user-specified directories
        for bm in bind_ro {
            if let Some(mount) = parse_bind_mount(bm, true) {
                bind_mount(&chroot_dir, &mount.src, &mount.dest)?;
                if mount.ro {
                    remount_rdonly(&chroot_dir, &mount.src, &mount.dest)?;
                }
            }
        }
        
        for bm in bind_rw {
            if let Some(mount) = parse_bind_mount(bm, false) {
                bind_mount(&chroot_dir, &mount.src, &mount.dest)?;
            }
        }

        // Change to chroot directory
        chdir(&chroot_dir).map_err(|e| XbpsUchrootError::ChrootError(format!("chdir to {}: {}", chroot_dir.display(), e)))?;

        // Mount devpts
        let dev_pts = chroot_dir.join("dev/pts");
        fs::create_dir_all(&dev_pts)?;
        mount(
            Some("devpts"),
            &dev_pts,
            Some("devpts"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC,
            Some("newinstance,ptmxmode=0666,mode=620"),
        ).map_err(|e| XbpsUchrootError::MountError(format!("Failed to mount /dev/pts: {}", e)))?;

        // Bind mount chroot_dir to itself
        mount(
            Some("."),
            ".",
            None::<&str>,
            MsFlags::MS_BIND | MsFlags::MS_PRIVATE,
            None::<&str>,
        ).map_err(|e| XbpsUchrootError::MountError(format!("Failed to bind mount {}: {}", chroot_dir.display(), e)))?;

        // Move chroot_dir to / and chroot
        mount(
            Some(chroot_dir.to_str().unwrap()),
            "/",
            None::<&str>,
            MsFlags::MS_MOVE,
            None::<&str>,
        ).map_err(|e| XbpsUchrootError::MountError(format!("Failed to move {} as rootfs: {}", chroot_dir.display(), e)))?;

        chroot(".").map_err(|e| XbpsUchrootError::ChrootError(format!("Failed to chroot to {}: {}", chroot_dir.display(), e)))?;

        // Switch back to original uid/gid
        nix::unistd::setgid(rgid).map_err(|e| XbpsUchrootError::ChrootError(format!("setgid: {}", e)))?;
        nix::unistd::setuid(ruid).map_err(|e| XbpsUchrootError::ChrootError(format!("setuid: {}", e)))?;

        // Execute command
        let cmd_cstr = CString::new(cmd)?;
        let args_cstr: Vec<CString> = std::iter::once(cmd_cstr.clone())
            .chain(cmd_args.iter().map(|a| CString::new(a.as_str()).unwrap()))
            .collect();

        let err = execvp(&cmd_cstr, &args_cstr);
        Err(XbpsUchrootError::ExecError(format!("Failed to execute command {}: {}", cmd, err)))
    }

    fn setup_overlayfs(
        chroot_dir: &PathBuf,
        ruid: nix::unistd::Uid,
        rgid: nix::unistd::Gid,
        tmpfs: bool,
        tmpfs_opts: Option<&str>,
    ) -> Result<PathBuf> {
        let tmpdir = TMPDIR.as_ref().unwrap();
        
        if tmpfs {
            // Mount tmpfs on tmpdir
            mount(
                Some("tmpfs"),
                tmpdir,
                Some("tmpfs"),
                MsFlags::empty(),
                tmpfs_opts,
            ).map_err(|e| XbpsUchrootError::MountError(format!("failed to mount tmpfs on {}: {}", tmpdir, e)))?;
        }

        // Create upperdir, workdir, newchrootdir
        let upperdir = PathBuf::from(tmpdir).join("upperdir");
        fs::create_dir_all(&upperdir)?;
        
        let workdir = PathBuf::from(tmpdir).join("workdir");
        fs::create_dir_all(&workdir)?;
        
        let newchrootdir = PathBuf::from(tmpdir).join("masterdir");
        fs::create_dir_all(&newchrootdir)?;

        let mopts = format!("upperdir={},lowerdir={},workdir={}", 
            upperdir.display(), chroot_dir.display(), workdir.display());

        mount(
            Some(chroot_dir.to_str().unwrap()),
            &newchrootdir,
            Some("overlay"),
            MsFlags::empty(),
            Some(&mopts),
        ).map_err(|e| XbpsUchrootError::MountError(format!("failed to mount overlayfs on {}: {}", newchrootdir.display(), e)))?;

        nix::unistd::chown(&upperdir, Some(ruid), Some(rgid))?;
        nix::unistd::chown(&workdir, Some(ruid), Some(rgid))?;
        nix::unistd::chown(&newchrootdir, Some(ruid), Some(rgid))?;

        Ok(newchrootdir)
    }

    fn parse_bind_mount(s: &str, ro: bool) -> Option<BindMount> {
        let parts: Vec<&str> = s.splitn(2, ':').collect();
        if parts.len() == 2 && !parts[0].is_empty() && !parts[1].is_empty() {
            Some(BindMount {
                src: parts[0].to_string(),
                dest: parts[1].to_string(),
                ro,
            })
        } else {
            None
        }
    }

    fn bind_mount(chroot_dir: &PathBuf, src: &str, dest: &str) -> Result<()> {
        let mount_dest = chroot_dir.join(dest.trim_start_matches('/'));

        if !mount_dest.exists() {
            fs::create_dir_all(&mount_dest)
                .map_err(|e| XbpsUchrootError::MountError(format!("Failed to create mount point {}: {}", mount_dest.display(), e)))?;
        }

        chdir(src).map_err(|e| XbpsUchrootError::MountError(format!("chdir to {}: {}", src, e)))?;

        mount(
            Some("."),
            &mount_dest,
            None::<&str>,
            MsFlags::MS_BIND | MsFlags::MS_PRIVATE,
            None::<&str>,
        ).map_err(|e| XbpsUchrootError::MountError(format!("Failed to bind mount {} at {}: {}", src, mount_dest.display(), e)))?;

        Ok(())
    }

    fn remount_rdonly(chroot_dir: &PathBuf, src: &str, dest: &str) -> Result<()> {
        let mount_dest = chroot_dir.join(dest.trim_start_matches('/'));

        chdir(src).map_err(|e| XbpsUchrootError::MountError(format!("chdir to {}: {}", src, e)))?;

        mount(
            Some("."),
            &mount_dest,
            None::<&str>,
            MsFlags::MS_REMOUNT | MsFlags::MS_BIND | MsFlags::MS_RDONLY,
            None::<&str>,
        ).map_err(|e| XbpsUchrootError::MountError(format!("Failed to remount read-only {} at {}: {}", src, mount_dest.display(), e)))?;

        Ok(())
    }

    fn add_bind_mount(chroot_dir: &PathBuf, src: &str, dest: &str, ro: bool) -> Result<()> {
        bind_mount(chroot_dir, src, dest)?;
        if ro {
            remount_rdonly(chroot_dir, src, dest)?;
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub use imp::run_uchroot;

#[cfg(not(target_os = "linux"))]
pub fn run_uchroot(
    _chroot_dir: &std::path::PathBuf,
    _cmd: &str,
    _cmd_args: &[String],
    _bind_ro: &[String],
    _bind_rw: &[String],
    _overlayfs: bool,
    _tmpfs: bool,
    _tmpfs_opts: Option<String>,
) -> crate::error::Result<()> {
    Err(crate::error::XbpsUchrootError::UnsupportedPlatform(
        "xbps-uchroot requires Linux with namespace support".to_string()
    ))
}