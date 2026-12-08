#[cfg(target_family = "unix")]
use crate::{
    ControlCommand, Result, RunitError, ServiceState, SERVICE_FINISH, SERVICE_LOG_RUN, SERVICE_RUN,
    SuperviseDir, StatusFile, ServiceStatus, parse_env_dir,
};
#[cfg(target_family = "unix")]
use nix::fcntl::{open, OFlag};
#[cfg(target_family = "unix")]
use nix::sys::signal::{kill, Signal};
#[cfg(target_family = "unix")]
use nix::sys::stat::Mode;
#[cfg(target_family = "unix")]
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
#[cfg(target_family = "unix")]
use nix::unistd::{chdir, close, dup2, execve, fork, getpid, setsid, setpgid, tcsetpgrp, ForkResult, Pid};
#[cfg(target_family = "unix")]
use std::collections::HashMap;
#[cfg(target_family = "unix")]
use std::ffi::{CString, OsString};
#[cfg(target_family = "unix")]
use std::fs::{self, File};
#[cfg(target_family = "unix")]
use std::io::{Read, Write};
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
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_family = "unix")]
pub struct Service {
    name: String,
    dir: PathBuf,
    supervise: SuperviseDir,
    status_file: StatusFile,
    status: Arc<Mutex<ServiceStatus>>,
    log_service: Option<Box<Service>>,
    waker: Arc<AtomicBool>,
    normally_down: bool,
    pid: Arc<Mutex<Option<Pid>>>,
    log_pid: Arc<Mutex<Option<Pid>>>,
    start_time: Arc<Mutex<Option<u64>>>,
    want: Arc<Mutex<u8>>,
    got_term: Arc<Mutex<bool>>,
    paused: Arc<Mutex<bool>>,
}

#[cfg(target_family = "unix")]
impl Service {
    pub fn new<P: AsRef<Path>>(name: String, dir: P) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        check_service_dir(&dir)?;
        
        let supervise = SuperviseDir::new(&dir)?;
        let status_file = StatusFile::new(supervise.path());
        let waker = Arc::new(AtomicBool::new(false));
        
        let normally_down = dir.join("down").exists();
        
        let mut status = ServiceStatus::new();
        status.normally_down = normally_down;
        if normally_down {
            status.state = ServiceState::Down as u8;
        }
        
        let service = Service {
            name,
            dir: dir.clone(),
            supervise,
            status_file,
            status: Arc::new(Mutex::new(status)),
            log_service: None,
            waker: waker.clone(),
            normally_down,
            pid: Arc::new(Mutex::new(None)),
            log_pid: Arc::new(Mutex::new(None)),
            start_time: Arc::new(Mutex::new(None)),
            want: Arc::new(Mutex::new(0)),
            got_term: Arc::new(Mutex::new(false)),
            paused: Arc::new(Mutex::new(false)),
        };
        
        let log_dir = dir.join("log");
        if log_dir.exists() && log_dir.join(SERVICE_RUN).exists() {
            let log_service = Service::new(
                format!("{}/log", service.name),
                log_dir,
            )?;
            Ok(Service {
                log_service: Some(Box::new(log_service)),
                ..service
            })
        } else {
            Ok(service)
        }
    }
    
    pub fn name(&self) -> &str {
        &self.name
    }
    
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    
    pub fn supervise(&mut self) -> &mut SuperviseDir {
        &mut self.supervise
    }
    
    pub fn waker(&self) -> Arc<AtomicBool> {
        self.waker.clone()
    }
    
    pub fn run(&mut self) -> Result<()> {
        self.supervise.open_control()?;
        self.supervise.open_ok()?;
        
        if self.normally_down {
            self.update_status(|s| s.state = ServiceState::Down as u8)?;
        } else {
            self.start()?;
        }
        
        if let Some(log) = &mut self.log_service {
            log.supervise.open_control()?;
            log.supervise.open_ok()?;
            if !log.normally_down {
                log.start()?;
            }
        }
        
        self.main_loop()?;
        Ok(())
    }
    
    fn main_loop(&mut self) -> Result<()> {
        loop {
            if self.waker.load(Ordering::SeqCst) {
                self.waker.store(false, Ordering::SeqCst);
                self.handle_wake()?;
            }
            
            if let Some(cmd) = self.supervise.read_command()? {
                self.handle_command(cmd)?;
            }
            
            self.reap_children()?;
            
            self.update_status_file()?;
            
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    
    fn handle_wake(&mut self) -> Result<()> {
        let mut want = self.want.lock().unwrap();
        let mut got_term = self.got_term.lock().unwrap();
        let mut status = self.status.lock().unwrap();
        
        if *want != 0 {
            let cmd = ControlCommand::from_byte(*want);
            *want = 0;
            if let Some(cmd) = cmd {
                self.execute_command(cmd, &mut status, &mut *got_term)?;
            }
        }
        
        Ok(())
    }
    
    fn handle_command(&mut self, cmd: ControlCommand) -> Result<()> {
        let mut status = self.status.lock().unwrap();
        let mut got_term = self.got_term.lock().unwrap();
        self.execute_command(cmd, &mut status, &mut *got_term)
    }
    
    fn execute_command(
        &mut self,
        cmd: ControlCommand,
        status: &mut ServiceStatus,
        got_term: &mut bool,
    ) -> Result<()> {
        match cmd {
            ControlCommand::Up => {
                if status.state == ServiceState::Down as u8 {
                    self.start()?;
                }
            }
            ControlCommand::Down => {
                self.send_signal(Signal::SIGTERM)?;
                *got_term = true;
                status.want = ControlCommand::Down.as_byte();
            }
            ControlCommand::Once => {
                if status.state == ServiceState::Down as u8 {
                    self.start()?;
                }
                status.want = ControlCommand::Down.as_byte();
            }
            ControlCommand::Pause => {
                if status.state == ServiceState::Run as u8 {
                    self.send_signal(Signal::SIGSTOP)?;
                    status.paused = true;
                }
            }
            ControlCommand::Cont => {
                if status.state == ServiceState::Run as u8 && status.paused {
                    self.send_signal(Signal::SIGCONT)?;
                    status.paused = false;
                }
            }
            ControlCommand::Term => {
                self.send_signal(Signal::SIGTERM)?;
                *got_term = true;
            }
            ControlCommand::Kill => {
                self.send_signal(Signal::SIGKILL)?;
            }
            ControlCommand::Exit => {
                if let Some(log) = &mut self.log_service {
                    log.shutdown()?;
                }
                std::process::exit(0);
            }
            ControlCommand::User1 => {
                self.send_signal(Signal::SIGUSR1)?;
            }
            ControlCommand::User2 => {
                self.send_signal(Signal::SIGUSR2)?;
            }
            ControlCommand::Custom(b) => {
                if let Ok(sig) = Signal::try_from(b as i32) {
                    self.send_signal(sig)?;
                }
            }
        }
        Ok(())
    }
    
    fn send_signal(&self, sig: Signal) -> Result<()> {
        let pid = self.pid.lock().unwrap();
        if let Some(pid) = *pid {
            kill(pid, sig)?;
        }
        Ok(())
    }
    
    fn start(&mut self) -> Result<()> {
        let (reader, writer) = self.setup_pipes()?;
        
        let pid = unsafe { fork()? };
        match pid {
            ForkResult::Parent { child } => {
                close(reader)?;
                *self.pid.lock().unwrap() = Some(child);
                *self.start_time.lock().unwrap() = Some(
                    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
                );
                self.update_status(|s| {
                    s.state = ServiceState::Run as u8;
                    s.pid = child.as_raw() as u32;
                    s.started_at = *self.start_time.lock().unwrap().as_ref().unwrap();
                })?;
            }
            ForkResult::Child => {
                close(writer)?;
                self.child_process(reader)?;
            }
        }
        
        if let Some(log) = &mut self.log_service {
            log.start_log(reader)?;
        } else {
            close(reader)?;
        }
        
        Ok(())
    }
    
    fn setup_pipes(&self) -> Result<(RawFd, RawFd)> {
        use nix::unistd::pipe;
        let (r, w) = pipe()?;
        Ok((r, w))
    }
    
    fn child_process(&self, log_fd: RawFd) -> ! {
        chdir(&self.dir).ok();
        
        unsafe {
            setsid().ok();
            setpgid(Pid::from_raw(0), Pid::from_raw(0)).ok();
        }
        
        if log_fd >= 0 {
            dup2(log_fd, 1).ok();
            dup2(log_fd, 2).ok();
            close(log_fd).ok();
        }
        
        let run_path = self.dir.join(SERVICE_RUN);
        let run_script = std::fs::read_to_string(&run_path).unwrap_or_default();
        
        let env = self.collect_env();
        let args: Vec<CString> = std::env::args()
            .map(|a| CString::new(a).unwrap())
            .collect();
        
        let shell = CString::new("/bin/sh").unwrap();
        let arg0 = CString::new("sh").unwrap();
        let arg1 = CString::new("-c").unwrap();
        let arg2 = CString::new(run_script).unwrap();
        
        let env_cstrings: Vec<CString> = env.iter()
            .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
            .collect();
        
        let argv = vec![arg0, arg1, arg2];
        let envp: Vec<*const i8> = env_cstrings.iter().map(|c| c.as_ptr()).collect();
        
        execve(&shell, &argv, &envp).ok();
        std::process::exit(111);
    }
    
    fn start_log(&mut self, log_fd: RawFd) -> Result<()> {
        let (reader, writer) = self.setup_pipes()?;
        
        let pid = unsafe { fork()? };
        match pid {
            ForkResult::Parent { child } => {
                close(reader)?;
                *self.log_pid.lock().unwrap() = Some(child);
            }
            ForkResult::Child => {
                close(writer)?;
                self.log_child_process(log_fd, reader)?;
            }
        }
        
        close(log_fd)?;
        Ok(())
    }
    
    fn log_child_process(&self, sv_fd: RawFd, log_fd: RawFd) -> ! {
        if let Some(log_service) = &self.log_service {
            chdir(log_service.dir()).ok();
            
            unsafe {
                setsid().ok();
                setpgid(Pid::from_raw(0), Pid::from_raw(0)).ok();
            }
            
            dup2(sv_fd, 0).ok();
            dup2(log_fd, 1).ok();
            dup2(log_fd, 2).ok();
            close(sv_fd).ok();
            close(log_fd).ok();
            
            let run_path = log_service.dir().join(SERVICE_RUN);
            let run_script = std::fs::read_to_string(&run_path).unwrap_or_default();
            
            let env = log_service.collect_env();
            let shell = CString::new("/bin/sh").unwrap();
            let arg0 = CString::new("sh").unwrap();
            let arg1 = CString::new("-c").unwrap();
            let arg2 = CString::new(run_script).unwrap();
            
            let env_cstrings: Vec<CString> = env.iter()
                .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
                .collect();
            
            let argv = vec![arg0, arg1, arg2];
            let envp: Vec<*const i8> = env_cstrings.iter().map(|c| c.as_ptr()).collect();
            
            execve(&shell, &argv, &envp).ok();
        }
        std::process::exit(111);
    }
    
    fn collect_env(&self) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = std::env::vars().collect();
        
        let env_dir = self.dir.join("env");
        if let Ok(mut dir_env) = parse_env_dir(&env_dir) {
            env.append(&mut dir_env);
        }
        
        env
    }
    
    fn reap_children(&mut self) -> Result<()> {
        let mut status = self.status.lock().unwrap();
        
        if let Some(pid) = *self.pid.lock().unwrap() {
            match waitpid(pid, Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::Exited(pid, code)) => {
                    *self.pid.lock().unwrap() = None;
                    self.handle_exit(code, &mut status)?;
                }
                Ok(WaitStatus::Signaled(pid, sig, _)) => {
                    *self.pid.lock().unwrap() = None;
                    self.handle_signal(sig, &mut status)?;
                }
                Ok(WaitStatus::StillAlive) => {}
                Ok(_) => {}
                Err(nix::Error::ECHILD) => {
                    *self.pid.lock().unwrap() = None;
                }
                Err(e) => return Err(e.into()),
            }
        }
        
        if let Some(log) = &mut self.log_service {
            log.reap_log(&mut status)?;
        }
        
        Ok(())
    }
    
    fn handle_exit(&mut self, code: i32, status: &mut ServiceStatus) -> Result<()> {
        if *self.got_term.lock().unwrap() {
            self.run_finish()?;
        } else if code != 0 {
            self.run_finish()?;
        } else {
            status.state = ServiceState::Down as u8;
            status.pid = 0;
        }
        Ok(())
    }
    
    fn handle_signal(&mut self, sig: Signal, status: &mut ServiceStatus) -> Result<()> {
        if sig == Signal::SIGTERM && *self.got_term.lock().unwrap() {
            self.run_finish()?;
        } else {
            status.state = ServiceState::Down as u8;
            status.pid = 0;
        }
        Ok(())
    }
    
    fn run_finish(&mut self) -> Result<()> {
        let finish_path = self.dir.join(SERVICE_FINISH);
        if !finish_path.exists() {
            let mut status = self.status.lock().unwrap();
            status.state = ServiceState::Down as u8;
            status.pid = 0;
            return Ok(());
        }
        
        let mut status = self.status.lock().unwrap();
        status.state = ServiceState::Finish as u8;
        drop(status);
        
        let (reader, writer) = self.setup_pipes()?;
        
        let pid = unsafe { fork()? };
        match pid {
            ForkResult::Parent { child } => {
                close(reader)?;
                *self.pid.lock().unwrap() = Some(child);
                self.update_status(|s| {
                    s.pid = child.as_raw() as u32;
                })?;
            }
            ForkResult::Child => {
                close(writer)?;
                self.finish_child_process(reader)?;
            }
        }
        
        if let Some(log) = &mut self.log_service {
            log.start_log(reader)?;
        } else {
            close(reader)?;
        }
        
        Ok(())
    }
    
    fn finish_child_process(&self, log_fd: RawFd) -> ! {
        chdir(&self.dir).ok();
        
        unsafe {
            setsid().ok();
            setpgid(Pid::from_raw(0), Pid::from_raw(0)).ok();
        }
        
        if log_fd >= 0 {
            dup2(log_fd, 1).ok();
            dup2(log_fd, 2).ok();
            close(log_fd).ok();
        }
        
        let finish_path = self.dir.join(SERVICE_FINISH);
        let finish_script = std::fs::read_to_string(&finish_path).unwrap_or_default();
        
        let env = self.collect_env();
        let shell = CString::new("/bin/sh").unwrap();
        let arg0 = CString::new("sh").unwrap();
        let arg1 = CString::new("-c").unwrap();
        let arg2 = CString::new(finish_script).unwrap();
        
        let env_cstrings: Vec<CString> = env.iter()
            .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
            .collect();
        
        let argv = vec![arg0, arg1, arg2];
        let envp: Vec<*const i8> = env_cstrings.iter().map(|c| c.as_ptr()).collect();
        
        execve(&shell, &argv, &envp).ok();
        std::process::exit(111);
    }
    
    fn reap_log(&mut self, status: &mut ServiceStatus) -> Result<()> {
        if let Some(pid) = *self.log_pid.lock().unwrap() {
            match waitpid(pid, Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::Exited(pid, _)) | Ok(WaitStatus::Signaled(pid, _, _)) => {
                    *self.log_pid.lock().unwrap() = None;
                }
                Ok(WaitStatus::StillAlive) => {}
                Ok(_) => {}
                Err(nix::Error::ECHILD) => {
                    *self.log_pid.lock().unwrap() = None;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
    
    fn shutdown(&mut self) -> Result<()> {
        self.send_signal(Signal::SIGTERM)?;
        if let Some(log) = &mut self.log_service {
            log.shutdown()?;
        }
        Ok(())
    }
    
    fn update_status<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut ServiceStatus),
    {
        let mut status = self.status.lock().unwrap();
        f(&mut *status);
        Ok(())
    }
    
    fn update_status_file(&self) -> Result<()> {
        let status = self.status.lock().unwrap().clone();
        self.status_file.write(&status)
    }
    
    pub fn get_status(&self) -> ServiceStatus {
        self.status.lock().unwrap().clone()
    }
}

#[cfg(target_family = "unix")]
fn check_service_dir(service_dir: &Path) -> Result<()> {
    let run_path = service_dir.join(SERVICE_RUN);
    if !run_path.exists() {
        return Err(RunitError::NotFound(format!("Missing run script: {}", run_path.display())));
    }
    Ok(())
}