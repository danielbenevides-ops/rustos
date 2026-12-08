#[cfg(target_family = "unix")]
use crate::{Result, RunitError, parse_env_dir, parse_gid, parse_uid};
#[cfg(target_family = "unix")]
use nix::unistd::{getuid, getgid, geteuid, getegid, setuid, setgid, setgroups, Gid, Uid};
#[cfg(target_family = "unix")]
use std::ffi::CString;
#[cfg(target_family = "unix")]
use std::os::unix::ffi::OsStrExt;
#[cfg(target_family = "unix")]
use std::path::Path;

#[cfg(target_family = "unix")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    
    if args.len() < 2 {
        print_usage();
        std::process::exit(1);
    }
    
    let mut opts = ChpstOptions::default();
    let mut i = 1;
    
    while i < args.len() {
        let arg = &args[i];
        
        if arg == "--" {
            i += 1;
            break;
        }
        
        if !arg.starts_with('-') {
            break;
        }
        
        match arg.as_str() {
            "-u" | "--user" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-u requires an argument".into()));
                }
                opts.user = Some(args[i].clone());
            }
            "-U" | "--env-user" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-U requires an argument".into()));
                }
                opts.env_user = Some(args[i].clone());
            }
            "-g" | "--group" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-g requires an argument".into()));
                }
                opts.group = Some(args[i].clone());
            }
            "-G" | "--env-group" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-G requires an argument".into()));
                }
                opts.env_group = Some(args[i].clone());
            }
            "-e" | "--env" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-e requires an argument".into()));
                }
                opts.env_dir = Some(PathBuf::from(&args[i]));
            }
            "-E" | "--env-file" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-E requires an argument".into()));
                }
                opts.env_files.push(PathBuf::from(&args[i]));
            }
            "-/" | "--chdir" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-/ requires an argument".into()));
                }
                opts.chdir = Some(PathBuf::from(&args[i]));
            }
            "-c" | "--chroot" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-c requires an argument".into()));
                }
                opts.chroot = Some(PathBuf::from(&args[i]));
            }
            "-m" | "--umask" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-m requires an argument".into()));
                }
                opts.umask = Some(parse_umask(&args[i])?);
            }
            "-l" | "--limit" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-l requires an argument".into()));
                }
                opts.limits.push(parse_limit(&args[i])?);
            }
            "-n" | "--nice" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-n requires an argument".into()));
                }
                opts.nice = Some(args[i].parse::<i32>()?);
            }
            "-o" | "--omit" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-o requires an argument".into()));
                }
                opts.omit_env.push(args[i].clone());
            }
            "-p" | "--permission" => {
                i += 1;
                if i >= args.len() {
                    return Err(RunitError::InvalidArg("-p requires an argument".into()));
                }
                opts.permissions = Some(args[i].clone());
            }
            "-v" | "--verbose" => {
                opts.verbose = true;
            }
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("chpst (runit) {}", crate::RUNIT_VERSION);
                std::process::exit(0);
            }
            _ => {
                return Err(RunitError::InvalidArg(format!("Unknown option: {}", arg)));
            }
        }
        
        i += 1;
    }
    
    if i >= args.len() {
        return Err(RunitError::InvalidArg("No command specified".into()));
    }
    
    let cmd_args = &args[i..];
    
    apply_options(&opts)?;
    
    exec_command(cmd_args, &opts.env)?;
    
    Ok(())
}

#[cfg(target_family = "unix")]
#[derive(Default)]
struct ChpstOptions {
    user: Option<String>,
    env_user: Option<String>,
    group: Option<String>,
    env_group: Option<String>,
    env_dir: Option<PathBuf>,
    env_files: Vec<PathBuf>,
    chdir: Option<PathBuf>,
    chroot: Option<PathBuf>,
    umask: Option<u32>,
    limits: Vec<(libc::c_int, u64, u64)>,
    nice: Option<i32>,
    omit_env: Vec<String>,
    permissions: Option<String>,
    verbose: bool,
    env: Vec<(String, String)>,
}

#[cfg(target_family = "unix")]
fn apply_options(opts: &mut ChpstOptions) -> Result<()> {
    if let Some(ref chdir) = opts.chdir {
        std::env::set_current_dir(chdir)?;
    }
    
    if let Some(ref chroot) = opts.chroot {
        nix::unistd::chroot(chroot)?;
        std::env::set_current_dir("/")?;
    }
    
    if let Some(ref env_dir) = opts.env_dir {
        let mut env = parse_env_dir(env_dir)?;
        opts.env.append(&mut env);
    }
    
    for env_file in &opts.env_files {
        let content = std::fs::read_to_string(env_file)?;
        for line in content.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if !opts.omit_env.contains(&k.to_string()) {
                    opts.env.push((k.to_string(), v.to_string()));
                }
            }
        }
    }
    
    for omit in &opts.omit_env {
        std::env::remove_var(omit);
    }
    
    if let Some(umask) = opts.umask {
        unsafe { libc::umask(umask as libc::mode_t) };
    }
    
    if let Some(nice) = opts.nice {
        let ret = unsafe { libc::nice(nice) };
        if ret == -1 && *libc::__errno_location() != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    
    for &(resource, soft, hard) in &opts.limits {
        let rlim = libc::rlimit {
            rlim_cur: soft as libc::rlim_t,
            rlim_max: hard as libc::rlim_t,
        };
        let ret = unsafe { libc::setrlimit(resource, &rlim) };
        if ret != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    
    let uid = if let Some(ref user) = opts.user {
        Some(parse_uid(user)?)
    } else if let Some(ref user) = opts.env_user {
        std::env::set_var("USER", user);
        std::env::set_var("LOGNAME", user);
        Some(parse_uid(user)?)
    } else {
        None
    };
    
    let gid = if let Some(ref group) = opts.group {
        Some(parse_gid(group)?)
    } else if let Some(ref group) = opts.env_group {
        std::env::set_var("GROUP", group);
        Some(parse_gid(group)?)
    } else {
        None
    };
    
    if let (Some(uid), Some(gid)) = (uid, gid) {
        if geteuid() == Uid::from_raw(0) {
            let mut groups = Vec::new();
            unsafe {
                let ngroups = libc::getgroups(0, std::ptr::null_mut());
                if ngroups > 0 {
                    groups.resize(ngroups as usize, 0);
                    libc::getgroups(ngroups, groups.as_mut_ptr());
                }
            }
            let gids: Vec<Gid> = groups.iter().map(|&g| Gid::from_raw(g)).collect();
            setgroups(&gids)?;
            setgid(gid)?;
            setuid(uid)?;
        }
    } else if let Some(gid) = gid {
        if getegid() == Gid::from_raw(0) {
            setgid(gid)?;
        }
    } else if let Some(uid) = uid {
        if geteuid() == Uid::from_raw(0) {
            setuid(uid)?;
        }
    }
    
    Ok(())
}

#[cfg(target_family = "unix")]
fn parse_umask(s: &str) -> Result<u32> {
    let val = u32::from_str_radix(s, 8)
        .map_err(|_| RunitError::InvalidArg(format!("Invalid umask: {}", s)))?;
    Ok(val)
}

#[cfg(target_family = "unix")]
fn parse_limit(s: &str) -> Result<(libc::c_int, u64, u64)> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 {
        return Err(RunitError::InvalidArg(format!("Invalid limit format: {}", s)));
    }
    
    let resource = parse_resource(parts[0])?;
    let soft = parts[1].parse::<u64>()
        .map_err(|_| RunitError::InvalidArg(format!("Invalid soft limit: {}", parts[1])))?;
    let hard = parts[2].parse::<u64>()
        .map_err(|_| RunitError::InvalidArg(format!("Invalid hard limit: {}", parts[2])))?;
    
    Ok((resource, soft, hard))
}

#[cfg(target_family = "unix")]
fn parse_resource(s: &str) -> Result<libc::c_int> {
    let resource = match s.to_lowercase().as_str() {
        "cpu" | "cputime" => libc::RLIMIT_CPU,
        "fsize" | "filesize" => libc::RLIMIT_FSIZE,
        "data" => libc::RLIMIT_DATA,
        "stack" => libc::RLIMIT_STACK,
        "core" => libc::RLIMIT_CORE,
        "rss" | "memory" => libc::RLIMIT_RSS,
        "nproc" | "processes" => libc::RLIMIT_NPROC,
        "nofile" | "openfiles" => libc::RLIMIT_NOFILE,
        "memlock" => libc::RLIMIT_MEMLOCK,
        "as" | "vmem" | "address_space" => libc::RLIMIT_AS,
        "locks" => libc::RLIMIT_LOCKS,
        "sigpending" => libc::RLIMIT_SIGPENDING,
        "msgqueue" => libc::RLIMIT_MSGQUEUE,
        "nice" => libc::RLIMIT_NICE,
        "rtprio" => libc::RLIMIT_RTPRIO,
        "rttime" => libc::RLIMIT_RTTIME,
        _ => return Err(RunitError::InvalidArg(format!("Unknown resource: {}", s))),
    };
    Ok(resource)
}

#[cfg(target_family = "unix")]
fn exec_command(args: &[String], env: &[(String, String)]) -> ! {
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
fn print_usage() {
    eprintln!("Usage: chpst [options] command [args...]");
    eprintln!("Options:");
    eprintln!("  -u, --user USER[:GROUP]    setuid/setgid to user/group");
    eprintln!("  -U, --env-user USER        set $USER and $LOGNAME, then setuid/setgid");
    eprintln!("  -g, --group GROUP          setgid to group");
    eprintln!("  -G, --env-group GROUP      set $GROUP, then setgid");
    eprintln!("  -e, --env DIR              read environment from DIR");
    eprintln!("  -E, --env-file FILE        read environment from FILE");
    eprintln!("  -/, --chdir DIR            chdir to DIR");
    eprintln!("  -c, --chroot DIR           chroot to DIR");
    eprintln!("  -m, --umask MASK           set umask to MASK (octal)");
    eprintln!("  -l, --limit RES:SOFT:HARD  set resource limit");
    eprintln!("  -n, --nice NICE            add NICE to nice value");
    eprintln!("  -o, --omit VAR             unset environment variable VAR");
    eprintln!("  -p, --permission MODE      set permissions for created files");
    eprintln!("  -v, --verbose              verbose output");
    eprintln!("  -h, --help                 show this help");
    eprintln!("  -V, --version              show version");
    eprintln!("");
    eprintln!("Resources for -l: cpu, fsize, data, stack, core, rss, nproc,");
    eprintln!("  nofile, memlock, as, locks, sigpending, msgqueue, nice, rtprio, rttime");
}

#[cfg(target_family = "unix")]
use std::path::PathBuf;

#[cfg(not(target_family = "unix"))]
fn main() {
    eprintln!("chpst: not supported on this platform");
    std::process::exit(1);
}