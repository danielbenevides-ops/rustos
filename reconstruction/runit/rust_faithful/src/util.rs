#[cfg(target_family = "unix")]
use crate::Result;
#[cfg(target_family = "unix")]
use nix::unistd::{getuid, getgid, geteuid, getegid, setuid, setgid, setgroups, Gid, Uid};
#[cfg(target_family = "unix")]
use std::ffi::CString;
#[cfg(target_family = "unix")]
use std::os::unix::ffi::OsStrExt;
#[cfg(target_family = "unix")]
use std::path::Path;

#[cfg(target_family = "unix")]
pub fn parse_uid(s: &str) -> Result<Uid> {
    if let Ok(uid) = s.parse::<u32>() {
        return Ok(Uid::from_raw(uid));
    }
    
    use std::os::unix::ffi::OsStrExt;
    let cstr = CString::new(s.as_bytes())?;
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut buf = vec![0u8; 8192];
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    
    let ret = unsafe {
        libc::getpwnam_r(
            cstr.as_ptr(),
            &mut pwd,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    
    if ret != 0 || result.is_null() {
        return Err(crate::RunitError::InvalidArg(format!("Unknown user: {}", s)));
    }
    
    Ok(Uid::from_raw(pwd.pw_uid))
}

#[cfg(target_family = "unix")]
pub fn parse_gid(s: &str) -> Result<Gid> {
    if let Ok(gid) = s.parse::<u32>() {
        return Ok(Gid::from_raw(gid));
    }
    
    let cstr = CString::new(s.as_bytes())?;
    let mut grp: libc::group = unsafe { std::mem::zeroed() };
    let mut buf = vec![0u8; 8192];
    let mut result: *mut libc::group = std::ptr::null_mut();
    
    let ret = unsafe {
        libc::getgrnam_r(
            cstr.as_ptr(),
            &mut grp,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    
    if ret != 0 || result.is_null() {
        return Err(crate::RunitError::InvalidArg(format!("Unknown group: {}", s)));
    }
    
    Ok(Gid::from_raw(grp.gr_gid))
}

#[cfg(target_family = "unix")]
pub fn change_user(uid: Uid, gid: Gid) -> Result<()> {
    if geteuid() != Uid::from_raw(0) {
        return Err(crate::RunitError::PermissionDenied);
    }
    
    let groups = unsafe {
        let mut groups = Vec::with_capacity(64);
        let ngroups = libc::getgroups(0, std::ptr::null_mut());
        if ngroups > 0 {
            groups.resize(ngroups as usize, 0);
            libc::getgroups(ngroups, groups.as_mut_ptr());
        }
        groups
    };
    
    setgroups(&groups.iter().map(|&g| Gid::from_raw(g)).collect::<Vec<_>>())?;
    setgid(gid)?;
    setuid(uid)?;
    
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn set_env(key: &str, value: &str) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let key_c = CString::new(key)?;
    let value_c = CString::new(value)?;
    let ret = unsafe { libc::setenv(key_c.as_ptr(), value_c.as_ptr(), 1) };
    if ret != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn unset_env(key: &str) -> Result<()> {
    let key_c = CString::new(key)?;
    let ret = unsafe { libc::unsetenv(key_c.as_ptr()) };
    if ret != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn set_umask(mask: u32) -> u32 {
    unsafe { libc::umask(mask as libc::mode_t) }
}

#[cfg(target_family = "unix")]
pub fn set_nice(incr: i32) -> Result<()> {
    let ret = unsafe { libc::nice(incr) };
    if ret == -1 && *libc::__errno_location() != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn set_limits(limits: &[(libc::c_int, u64, u64)]) -> Result<()> {
    for &(resource, soft, hard) in limits {
        let rlim = libc::rlimit {
            rlim_cur: soft as libc::rlim_t,
            rlim_max: hard as libc::rlim_t,
        };
        let ret = unsafe { libc::setrlimit(resource, &rlim) };
        if ret != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn set_capabilities(caps: &[libc::c_int]) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use nix::sys::capability::{cap_set_proc, CapSet, CapFlag};
        let mut cap_data = nix::sys::capability::CapData::empty();
        for &cap in caps {
            cap_data.insert(nix::sys::capability::Capability::from_bits_truncate(cap as u32));
        }
        cap_set_proc(&cap_data)?;
    }
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn drop_privileges(keep_caps: bool) -> Result<()> {
    if geteuid() == Uid::from_raw(0) {
        if !keep_caps {
            #[cfg(target_os = "linux")]
            {
                use nix::sys::capability::{cap_clear, cap_set_proc};
                cap_clear(&mut nix::sys::capability::CapData::empty())?;
                cap_set_proc(&nix::sys::capability::CapData::empty())?;
            }
        }
    }
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn daemonize() -> Result<()> {
    match unsafe { libc::fork() } {
        -1 => return Err(std::io::Error::last_os_error().into()),
        0 => {}
        _ => std::process::exit(0),
    }
    
    unsafe { libc::setsid() };
    
    match unsafe { libc::fork() } {
        -1 => return Err(std::io::Error::last_os_error().into()),
        0 => {}
        _ => std::process::exit(0),
    }
    
    unsafe { libc::chdir(b"/\0".as_ptr() as *const libc::c_char) };
    
    for fd in 0..3 {
        unsafe { libc::close(fd) };
    }
    
    let null_fd = unsafe { libc::open(b"/dev/null\0".as_ptr() as *const libc::c_char, libc::O_RDWR) };
    for fd in 0..3 {
        if null_fd >= 0 {
            unsafe { libc::dup2(null_fd, fd) };
        }
    }
    if null_fd > 2 {
        unsafe { libc::close(null_fd) };
    }
    
    Ok(())
}

#[cfg(target_family = "unix")]
pub fn exec_command(args: &[String], env: &[(String, String)]) -> ! {
    let c_args: Vec<CString> = args.iter().map(|a| CString::new(a.as_bytes()).unwrap()).collect();
    let c_env: Vec<CString> = env.iter()
        .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
        .collect();
    let c_env_ptrs: Vec<*const libc::c_char> = c_env.iter().map(|c| c.as_ptr()).collect();
    let c_arg_ptrs: Vec<*const libc::c_char> = c_args.iter().map(|c| c.as_ptr()).collect();
    
    let mut argv: Vec<*const libc::c_char> = c_arg_ptrs;
    argv.push(std::ptr::null());
    let mut envp: Vec<*const libc::c_char> = c_env_ptrs;
    envp.push(std::ptr::null());
    
    unsafe {
        libc::execve(argv[0], argv.as_ptr(), envp.as_ptr());
    }
    
    std::process::exit(111);
}

#[cfg(target_family = "unix")]
pub fn read_env_dir(dir: &Path) -> Result<Vec<(String, String)>> {
    let mut env = Vec::new();
    if !dir.exists() {
        return Ok(env);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let value = std::fs::read_to_string(entry.path())?.trim_end_matches('\n').to_string();
        env.push((name, value));
    }
    Ok(env)
}