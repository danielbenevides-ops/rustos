#[cfg(target_family = "unix")]
use crate::setup_signals;
#[cfg(target_family = "unix")]
use nix::fcntl::{open, OFlag};
#[cfg(target_family = "unix")]
use nix::sys::signal::{signal, SigHandler, Signal};
#[cfg(target_family = "unix")]
use nix::sys::stat::Mode;
#[cfg(target_family = "unix")]
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
#[cfg(target_family = "unix")]
use nix::unistd::{chdir, close, execve, fork, getpid, setsid, ForkResult, Pid};
#[cfg(target_family = "unix")]
use std::collections::HashMap;
#[cfg(target_family = "unix")]
use std::ffi::{CString, OsString};
#[cfg(target_family = "unix")]
use std::fs::{self, File};
#[cfg(target_family = "unix")]
use std::io::Write;
#[cfg(target_family = "unix")]
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
#[cfg(target_family = "unix")]
use std::path::{Path, PathBuf};
#[cfg(target_family = "unix")]
use std::process::Stdio;
#[cfg(target_family = "unix")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_family = "unix")]
use std::sync::{Arc, Mutex};
#[cfg(target_family = "unix")]
use std::thread;
#[cfg(target_family = "unix")]
use std::time::{Duration, Instant};

#[cfg(target_family = "unix")]
const SCAN_INTERVAL: u64 = 5;
#[cfg(target_family = "unix")]
const CONTROL_PIPE: &str = "control";

#[cfg(target_family = "unix")]
struct ServiceEntry {
    name: String,
    dir: PathBuf,
    pid: Option<Pid>,
    waker: Arc<AtomicBool>,
    start_time: Instant,
}

#[cfg(target_family = "unix")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    
    let service_dir = if args.len() > 1 {
        PathBuf::from(&args[1])
    } else {
        return Err("Usage: runsvdir <service_dir> [log]".into());
    };
    
    let do_log = args.get(2).map(|s| s == "log").unwrap_or(false);
    
    setup_signals()?;
    
    let mut runsvdir = RunsvDir::new(service_dir, do_log)?;
    runsvdir.run()?;
    
    Ok(())
}

#[cfg(target_family = "unix")]
struct RunsvDir {
    service_dir: PathBuf,
    do_log: bool,
    services: HashMap<String, ServiceEntry>,
    waker: Arc<AtomicBool>,
    scan_interval: Duration,
    last_scan: Instant,
}

#[cfg(target_family = "unix")]
impl RunsvDir {
    fn new(service_dir: PathBuf, do_log: bool) -> Result<Self, Box<dyn std::error::Error>> {
        if !service_dir.exists() {
            return Err(format!("Service directory does not exist: {}", service_dir.display()).into());
        }
        
        Ok(RunsvDir {
            service_dir,
            do_log,
            services: HashMap::new(),
            waker: Arc::new(AtomicBool::new(false)),
            scan_interval: Duration::from_secs(SCAN_INTERVAL),
            last_scan: Instant::now(),
        })
    }
    
    fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        unsafe {
            signal(Signal::SIGCHLD, SigHandler::SigDfl)?;
            signal(Signal::SIGHUP, SigHandler::SigDfl)?;
            signal(Signal::SIGTERM, SigHandler::SigDfl)?;
        }
        
        self.scan()?;
        
        loop {
            self.reap_children()?;
            
            if self.waker.load(Ordering::SeqCst) {
                self.waker.store(false, Ordering::SeqCst);
                self.scan()?;
            }
            
            if self.last_scan.elapsed() >= self.scan_interval {
                self.scan()?;
            }
            
            thread::sleep(Duration::from_millis(100));
        }
    }
    
    fn scan(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.last_scan = Instant::now();
        
        let entries: Vec<_> = fs::read_dir(&self.service_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|ft| ft.is_dir()).unwrap_or(false))
            .collect();
        
        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            
            let service_dir = entry.path();
            let run_path = service_dir.join("run");
            
            if !run_path.exists() {
                continue;
            }
            
            if self.services.contains_key(&name) {
                continue;
            }
            
            self.start_service(&name, &service_dir)?;
        }
        
        let mut to_remove = Vec::new();
        for (name, service) in &self.services {
            let service_path = self.service_dir.join(name);
            if !service_path.exists() || !service_path.join("run").exists() {
                to_remove.push(name.clone());
            }
        }
        
        for name in to_remove {
            self.stop_service(&name)?;
        }
        
        Ok(())
    }
    
    fn start_service(&mut self, name: &str, service_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let waker = Arc::new(AtomicBool::new(false));
        let waker_clone = waker.clone();
        
        let pid = unsafe { fork()? };
        match pid {
            ForkResult::Parent { child } => {
                let entry = ServiceEntry {
                    name: name.to_string(),
                    dir: service_dir.to_path_buf(),
                    pid: Some(child),
                    waker,
                    start_time: Instant::now(),
                };
                self.services.insert(name.to_string(), entry);
            }
            ForkResult::Child => {
                self.run_runsv(service_dir, waker_clone)?;
            }
        }
        
        Ok(())
    }
    
    fn run_runsv(&self, service_dir: &Path, _waker: Arc<AtomicBool>) -> ! {
        let runsv_path = std::env::current_exe().unwrap()
            .parent().unwrap()
            .join("runsv");
        
        let args: Vec<CString> = vec![
            CString::new("runsv").unwrap(),
            CString::new(service_dir.to_str().unwrap()).unwrap(),
        ];
        
        let env: Vec<CString> = std::env::vars()
            .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
            .collect();
        
        let argv: Vec<*const libc::c_char> = args.iter().map(|c| c.as_ptr()).collect();
        let envp: Vec<*const libc::c_char> = env.iter().map(|c| c.as_ptr()).collect();
        
        unsafe {
            execve(&CString::new(runsv_path.to_str().unwrap()).unwrap(), &argv, &envp).ok();
        }
        
        std::process::exit(111);
    }
    
    fn stop_service(&mut self, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(entry) = self.services.remove(name) {
            if let Some(pid) = entry.pid {
                let _ = nix::sys::signal::kill(pid, Signal::SIGTERM);
                let _ = waitpid(pid, None);
            }
        }
        Ok(())
    }
    
    fn reap_children(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        loop {
            match waitpid(Pid::from_raw(-1), Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::Exited(pid, _)) | Ok(WaitStatus::Signaled(pid, _, _)) => {
                    self.services.retain(|_, v| v.pid != Some(pid));
                }
                Ok(WaitStatus::StillAlive) => break,
                Ok(_) => {}
                Err(nix::Error::ECHILD) => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
}

#[cfg(not(target_family = "unix"))]
fn main() {
    eprintln!("runsvdir: not supported on this platform");
    std::process::exit(1);
}