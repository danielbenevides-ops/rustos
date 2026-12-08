#[cfg(target_family = "unix")]
use crate::{setup_signals, Service, SUPERVISE_DIR, CONTROL_PIPE, OK_PIPE, STATUS_FILE};
#[cfg(target_family = "unix")]
use nix::fcntl::{open, OFlag};
#[cfg(target_family = "unix")]
use nix::sys::signal::{signal, SigHandler, Signal};
#[cfg(target_family = "unix")]
use nix::sys::stat::Mode;
#[cfg(target_family = "unix")]
use nix::unistd::{chdir, close, getpid, read, write};
#[cfg(target_family = "unix")]
use std::fs;
#[cfg(target_family = "unix")]
use std::io::Write;
#[cfg(target_family = "unix")]
use std::os::unix::io::RawFd;
#[cfg(target_family = "unix")]
use std::path::{Path, PathBuf};
#[cfg(target_family = "unix")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_family = "unix")]
use std::sync::Arc;
#[cfg(target_family = "unix")]
use std::thread;
#[cfg(target_family = "unix")]
use std::time::Duration;

#[cfg(target_family = "unix")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    
    if args.len() < 2 {
        eprintln!("Usage: runsv <service_dir>");
        std::process::exit(1);
    }
    
    let service_dir = PathBuf::from(&args[1]);
    
    setup_signals()?;
    
    let mut service = Service::new(
        service_dir.file_name().unwrap().to_string_lossy().to_string(),
        &service_dir,
    )?;
    
    service.supervise().open_control()?;
    service.supervise().open_ok()?;
    
    let waker = service.waker();
    let waker_clone = waker.clone();
    
    thread::spawn(move || {
        signal_watcher(waker_clone);
    });
    
    service.run()?;
    
    Ok(())
}

#[cfg(target_family = "unix")]
fn signal_watcher(waker: Arc<AtomicBool>) {
    unsafe {
        signal(Signal::SIGTERM, SigHandler::Handler(handle_signal)).ok();
        signal(Signal::SIGHUP, SigHandler::Handler(handle_signal)).ok();
        signal(Signal::SIGCHLD, SigHandler::SigDfl).ok();
    }
    
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(target_family = "unix")]
extern "C" fn handle_signal(sig: libc::c_int) {
    match sig {
        libc::SIGTERM | libc::SIGHUP => {
        }
        _ => {}
    }
}

#[cfg(target_family = "unix")]
struct Runsv {
    service_dir: PathBuf,
    supervise_dir: PathBuf,
    control_fd: Option<RawFd>,
    ok_fd: Option<RawFd>,
    status_file: PathBuf,
    service_pid: Option<libc::pid_t>,
    log_pid: Option<libc::pid_t>,
    state: ServiceState,
    want: u8,
    got_term: bool,
    normally_down: bool,
    paused: bool,
    start_time: u64,
    waker: Arc<AtomicBool>,
}

#[cfg(target_family = "unix")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServiceState {
    Down = 0,
    Run = 1,
    Finish = 2,
}

#[cfg(target_family = "unix")]
impl Runsv {
    fn new(service_dir: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        if !service_dir.join("run").exists() {
            return Err(format!("No run script in {}", service_dir.display()).into());
        }
        
        let supervise_dir = service_dir.join(SUPERVISE_DIR);
        fs::create_dir_all(&supervise_dir)?;
        
        let control_path = supervise_dir.join(CONTROL_PIPE);
        let ok_path = supervise_dir.join(OK_PIPE);
        let status_path = supervise_dir.join(STATUS_FILE);
        
        if !control_path.exists() {
            nix::sys::stat::mkfifo(&control_path, Mode::S_IRUSR | Mode::S_IWUSR)?;
        }
        if !ok_path.exists() {
            nix::sys::stat::mkfifo(&ok_path, Mode::S_IRUSR | Mode::S_IWUSR)?;
        }
        
        let normally_down = service_dir.join("down").exists();
        
        Ok(Runsv {
            service_dir,
            supervise_dir,
            control_fd: None,
            ok_fd: None,
            status_file: status_path,
            service_pid: None,
            log_pid: None,
            state: if normally_down { ServiceState::Down } else { ServiceState::Run },
            want: 0,
            got_term: false,
            normally_down,
            paused: false,
            start_time: 0,
            waker: Arc::new(AtomicBool::new(false)),
        })
    }
    
    fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.open_pipes()?;
        
        if !self.normally_down {
            self.start_service()?;
        }
        
        self.start_log()?;
        
        self.write_status()?;
        
        loop {
            if self.waker.load(Ordering::SeqCst) {
                self.waker.store(false, Ordering::SeqCst);
            }
            
            if let Some(cmd) = self.read_command()? {
                self.handle_command(cmd)?;
            }
            
            self.reap_children()?;
            
            self.write_status()?;
            
            thread::sleep(Duration::from_millis(100));
        }
    }
    
    fn open_pipes(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let control_path = self.supervise_dir.join(CONTROL_PIPE);
        let ok_path = self.supervise_dir.join(OK_PIPE);
        
        self.control_fd = Some(open(&control_path, OFlag::O_RDONLY | OFlag::O_NONBLOCK, Mode::empty())?);
        self.ok_fd = Some(open(&ok_path, OFlag::O_WRONLY | OFlag::O_NONBLOCK, Mode::empty())?);
        
        Ok(())
    }
    
    fn read_command(&self) -> Result<Option<u8>, Box<dyn std::error::Error>> {
        let fd = self.control_fd.ok_or("Control pipe not open")?;
        let mut buf = [0u8; 1];
        match read(fd, &mut buf) {
            Ok(1) => Ok(Some(buf[0])),
            Ok(_) => Ok(None),
            Err(nix::Error::EAGAIN) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    
    fn send_ok(&self) -> Result<(), Box<dyn std::error::Error>> {
        let fd = self.ok_fd.ok_or("OK pipe not open")?;
        write(fd, &[b'1'])?;
        Ok(())
    }
    
    fn handle_command(&mut self, cmd: u8) -> Result<(), Box<dyn std::error::Error>> {
        self.send_ok()?;
        
        match cmd {
            b'u' => self.cmd_up()?,
            b'd' => self.cmd_down()?,
            b'o' => self.cmd_once()?,
            b'p' => self.cmd_pause()?,
            b'c' => self.cmd_cont()?,
            b't' => self.cmd_term()?,
            b'k' => self.cmd_kill()?,
            b'x' => self.cmd_exit()?,
            b'1' => self.send_signal(Signal::SIGUSR1)?,
            b'2' => self.send_signal(Signal::SIGUSR2)?,
            b'a'..=b'z' | b'A'..=b'Z' => {
                if let Ok(sig) = Signal::try_from(cmd as i32) {
                    self.send_signal(sig)?;
                }
            }
            _ => {}
        }
        
        Ok(())
    }
    
    fn cmd_up(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.state == ServiceState::Down {
            self.start_service()?;
        }
        Ok(())
    }
    
    fn cmd_down(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.want = b'd';
        self.got_term = true;
        self.send_signal(Signal::SIGTERM)?;
        Ok(())
    }
    
    fn cmd_once(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.state == ServiceState::Down {
            self.start_service()?;
        }
        self.want = b'd';
        Ok(())
    }
    
    fn cmd_pause(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.state == ServiceState::Run && !self.paused {
            self.send_signal(Signal::SIGSTOP)?;
            self.paused = true;
        }
        Ok(())
    }
    
    fn cmd_cont(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.state == ServiceState::Run && self.paused {
            self.send_signal(Signal::SIGCONT)?;
            self.paused = false;
        }
        Ok(())
    }
    
    fn cmd_term(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.got_term = true;
        self.send_signal(Signal::SIGTERM)?;
        Ok(())
    }
    
    fn cmd_kill(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.send_signal(Signal::SIGKILL)?;
        Ok(())
    }
    
    fn cmd_exit(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.stop_log()?;
        std::process::exit(0);
    }
    
    fn send_signal(&self, sig: Signal) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(pid) = self.service_pid {
            nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), sig)?;
        }
        Ok(())
    }
    
    fn start_service(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let (reader, writer) = self.setup_pipes()?;
        
        match unsafe { fork()? } {
            ForkResult::Parent { child } => {
                close(reader)?;
                self.service_pid = Some(child.as_raw());
                self.start_time = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                self.state = ServiceState::Run;
            }
            ForkResult::Child => {
                close(writer)?;
                self.run_service(reader)?;
            }
        }
        
        Ok(())
    }
    
    fn setup_pipes(&self) -> Result<(RawFd, RawFd), Box<dyn std::error::Error>> {
        use nix::unistd::pipe;
        let (r, w) = pipe()?;
        Ok((r, w))
    }
    
    fn run_service(&self, log_fd: RawFd) -> ! {
        chdir(&self.service_dir).ok();
        
        unsafe {
            setsid().ok();
            setpgid(Pid::from_raw(0), Pid::from_raw(0)).ok();
        }
        
        if log_fd >= 0 {
            dup2(log_fd, 1).ok();
            dup2(log_fd, 2).ok();
            close(log_fd).ok();
        }
        
        let run_script = fs::read_to_string(self.service_dir.join("run")).unwrap_or_default();
        
        let env = self.collect_env();
        let shell = CString::new("/bin/sh").unwrap();
        let arg0 = CString::new("sh").unwrap();
        let arg1 = CString::new("-c").unwrap();
        let arg2 = CString::new(run_script).unwrap();
        
        let env_cstrings: Vec<CString> = env.iter()
            .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
            .collect();
        
        let argv = vec![arg0, arg1, arg2];
        let envp: Vec<*const libc::c_char> = env_cstrings.iter().map(|c| c.as_ptr()).collect();
        
        execve(&shell, &argv, &envp).ok();
        std::process::exit(111);
    }
    
    fn collect_env(&self) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = std::env::vars().collect();
        
        let env_dir = self.service_dir.join("env");
        if env_dir.exists() {
            for entry in fs::read_dir(&env_dir).unwrap_or_else(|_| fs::read_dir(".").unwrap()) {
                if let Ok(entry) = entry {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.is_empty() || name.starts_with('.') {
                        continue;
                    }
                    if let Ok(value) = fs::read_to_string(entry.path()) {
                        env.push((name, value.trim_end_matches('\n').to_string()));
                    }
                }
            }
        }
        
        env
    }
    
    fn start_log(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let log_dir = self.service_dir.join("log");
        if !log_dir.exists() || !log_dir.join("run").exists() {
            return Ok(());
        }
        
        let (reader, writer) = self.setup_pipes()?;
        
        match unsafe { fork()? } {
            ForkResult::Parent { child } => {
                close(reader)?;
                self.log_pid = Some(child.as_raw());
            }
            ForkResult::Child => {
                close(writer)?;
                self.run_log(child.as_raw() as RawFd, reader)?;
            }
        }
        
        Ok(())
    }
    
    fn run_log(&self, sv_fd: RawFd, log_fd: RawFd) -> ! {
        let log_dir = self.service_dir.join("log");
        chdir(&log_dir).ok();
        
        unsafe {
            setsid().ok();
            setpgid(Pid::from_raw(0), Pid::from_raw(0)).ok();
        }
        
        dup2(sv_fd, 0).ok();
        dup2(log_fd, 1).ok();
        dup2(log_fd, 2).ok();
        close(sv_fd).ok();
        close(log_fd).ok();
        
        let run_script = fs::read_to_string(log_dir.join("run")).unwrap_or_default();
        
        let env = self.collect_env();
        let shell = CString::new("/bin/sh").unwrap();
        let arg0 = CString::new("sh").unwrap();
        let arg1 = CString::new("-c").unwrap();
        let arg2 = CString::new(run_script).unwrap();
        
        let env_cstrings: Vec<CString> = env.iter()
            .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
            .collect();
        
        let argv = vec![arg0, arg1, arg2];
        let envp: Vec<*const libc::c_char> = env_cstrings.iter().map(|c| c.as_ptr()).collect();
        
        execve(&shell, &argv, &envp).ok();
        std::process::exit(111);
    }
    
    fn stop_log(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(pid) = self.log_pid {
            nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), Signal::SIGTERM).ok();
            let _ = waitpid(nix::unistd::Pid::from_raw(pid), None);
            self.log_pid = None;
        }
        Ok(())
    }
    
    fn reap_children(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(pid) = self.service_pid {
            match waitpid(nix::unistd::Pid::from_raw(pid), Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::Exited(pid, code)) => {
                    self.service_pid = None;
                    self.handle_service_exit(code)?;
                }
                Ok(WaitStatus::Signaled(pid, sig, _)) => {
                    self.service_pid = None;
                    self.handle_service_signal(sig)?;
                }
                Ok(WaitStatus::StillAlive) => {}
                Ok(_) => {}
                Err(nix::Error::ECHILD) => {
                    self.service_pid = None;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
    
    fn handle_service_exit(&mut self, code: i32) -> Result<(), Box<dyn std::error::Error>> {
        if self.got_term || code != 0 {
            self.run_finish()?;
        } else {
            self.state = ServiceState::Down;
            self.start_time = 0;
        }
        Ok(())
    }
    
    fn handle_service_signal(&mut self, sig: Signal) -> Result<(), Box<dyn std::error::Error>> {
        if sig == Signal::SIGTERM && self.got_term {
            self.run_finish()?;
        } else {
            self.state = ServiceState::Down;
            self.start_time = 0;
        }
        Ok(())
    }
    
    fn run_finish(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let finish_path = self.service_dir.join("finish");
        if !finish_path.exists() {
            self.state = ServiceState::Down;
            self.start_time = 0;
            return Ok(());
        }
        
        self.state = ServiceState::Finish;
        self.write_status()?;
        
        let (reader, writer) = self.setup_pipes()?;
        
        match unsafe { fork()? } {
            ForkResult::Parent { child } => {
                close(reader)?;
                self.service_pid = Some(child.as_raw());
                self.start_time = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
            }
            ForkResult::Child => {
                close(writer)?;
                self.run_finish_script(reader)?;
            }
        }
        
        Ok(())
    }
    
    fn run_finish_script(&self, log_fd: RawFd) -> ! {
        chdir(&self.service_dir).ok();
        
        unsafe {
            setsid().ok();
            setpgid(Pid::from_raw(0), Pid::from_raw(0)).ok();
        }
        
        if log_fd >= 0 {
            dup2(log_fd, 1).ok();
            dup2(log_fd, 2).ok();
            close(log_fd).ok();
        }
        
        let finish_script = fs::read_to_string(self.service_dir.join("finish")).unwrap_or_default();
        
        let env = self.collect_env();
        let shell = CString::new("/bin/sh").unwrap();
        let arg0 = CString::new("sh").unwrap();
        let arg1 = CString::new("-c").unwrap();
        let arg2 = CString::new(finish_script).unwrap();
        
        let env_cstrings: Vec<CString> = env.iter()
            .map(|(k, v)| CString::new(format!("{}={}", k, v)).unwrap())
            .collect();
        
        let argv = vec![arg0, arg1, arg2];
        let envp: Vec<*const libc::c_char> = env_cstrings.iter().map(|c| c.as_ptr()).collect();
        
        execve(&shell, &argv, &envp).ok();
        std::process::exit(111);
    }
    
    fn write_status(&self) -> Result<(), Box<dyn std::error::Error>> {
        let mut file = fs::File::create(&self.status_file)?;
        
        let mut buf = [0u8; 20];
        buf[0] = self.state as u8;
        buf[1..5].copy_from_slice(&(self.service_pid.unwrap_or(0) as u32).to_le_bytes());
        buf[5..13].copy_from_slice(&self.start_time.to_le_bytes());
        buf[13] = self.paused as u8;
        buf[14] = self.want;
        buf[15] = self.got_term as u8;
        buf[16] = self.normally_down as u8;
        
        file.write_all(&buf)?;
        file.sync_all()?;
        Ok(())
    }
}

#[cfg(target_family = "unix")]
use nix::unistd::{fork, ForkResult, Pid, setsid, setpgid, dup2, close, execve, chdir};
#[cfg(target_family = "unix")]
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
#[cfg(target_family = "unix")]
use std::ffi::CString;

#[cfg(not(target_family = "unix"))]
fn main() {
    eprintln!("runsv: not supported on this platform");
    std::process::exit(1);
}