#[cfg(target_family = "unix")]
use crate::{ControlCommand, Result, RunitError, CONTROL_PIPE, OK_PIPE, STATUS_FILE, SUPERVISE_DIR};
#[cfg(target_family = "unix")]
use nix::fcntl::{open, OFlag};
#[cfg(target_family = "unix")]
use nix::sys::stat::{Mode, mkfifo};
#[cfg(target_family = "unix")]
use nix::unistd::{close, read, write, unlink, chdir, getpid};
#[cfg(target_family = "unix")]
use std::fs::{self, File, OpenOptions};
#[cfg(target_family = "unix")]
use std::io::{Read, Write};
#[cfg(target_family = "unix")]
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
#[cfg(target_family = "unix")]
use std::path::{Path, PathBuf};
#[cfg(target_family = "unix")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_family = "unix")]
use std::sync::{Arc, Mutex};
#[cfg(target_family = "unix")]
use std::time::{Duration, Instant};

#[cfg(target_family = "unix")]
pub struct SuperviseDir {
    path: PathBuf,
    control_fd: Option<RawFd>,
    ok_fd: Option<RawFd>,
    waker: Arc<AtomicBool>,
}

#[cfg(target_family = "unix")]
impl SuperviseDir {
    pub fn new<P: AsRef<Path>>(service_dir: P) -> Result<Self> {
        let path = service_dir.as_ref().join(SUPERVISE_DIR);
        fs::create_dir_all(&path)?;
        
        let control_path = path.join(CONTROL_PIPE);
        let ok_path = path.join(OK_PIPE);
        
        if !control_path.exists() {
            mkfifo(&control_path, Mode::S_IRUSR | Mode::S_IWUSR)?;
        }
        if !ok_path.exists() {
            mkfifo(&ok_path, Mode::S_IRUSR | Mode::S_IWUSR)?;
        }
        
        Ok(SuperviseDir {
            path,
            control_fd: None,
            ok_fd: None,
            waker: Arc::new(AtomicBool::new(false)),
        })
    }
    
    pub fn path(&self) -> &Path {
        &self.path
    }
    
    pub fn open_control(&mut self) -> Result<()> {
        let control_path = self.path.join(CONTROL_PIPE);
        let fd = open(&control_path, OFlag::O_RDONLY | OFlag::O_NONBLOCK, Mode::empty())?;
        self.control_fd = Some(fd);
        Ok(())
    }
    
    pub fn open_ok(&mut self) -> Result<()> {
        let ok_path = self.path.join(OK_PIPE);
        let fd = open(&ok_path, OFlag::O_WRONLY | OFlag::O_NONBLOCK, Mode::empty())?;
        self.ok_fd = Some(fd);
        Ok(())
    }
    
    pub fn close_control(&mut self) {
        if let Some(fd) = self.control_fd.take() {
            let _ = close(fd);
        }
    }
    
    pub fn close_ok(&mut self) {
        if let Some(fd) = self.ok_fd.take() {
            let _ = close(fd);
        }
    }
    
    pub fn read_command(&self) -> Result<Option<ControlCommand>> {
        let fd = self.control_fd.ok_or_else(|| RunitError::Protocol("Control pipe not open".into()))?;
        let mut buf = [0u8; 1];
        match read(fd, &mut buf) {
            Ok(0) => Ok(None),
            Ok(1) => Ok(ControlCommand::from_byte(buf[0])),
            Ok(_) => Ok(None),
            Err(nix::Error::EAGAIN) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    
    pub fn send_ok(&self) -> Result<()> {
        let fd = self.ok_fd.ok_or_else(|| RunitError::Protocol("OK pipe not open".into()))?;
        write(fd, &[b'1'])?;
        Ok(())
    }
    
    pub fn waker(&self) -> Arc<AtomicBool> {
        self.waker.clone()
    }
    
    pub fn wake(&self) {
        self.waker.store(true, Ordering::SeqCst);
    }
}

#[cfg(target_family = "unix")]
impl Drop for SuperviseDir {
    fn drop(&mut self) {
        self.close_control();
        self.close_ok();
    }
}

#[cfg(target_family = "unix")]
pub struct StatusFile {
    path: PathBuf,
}

#[cfg(target_family = "unix")]
impl StatusFile {
    pub fn new<P: AsRef<Path>>(supervise_dir: P) -> Self {
        StatusFile {
            path: supervise_dir.as_ref().join(STATUS_FILE),
        }
    }
    
    pub fn write(&self, status: &ServiceStatus) -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&self.path)?;
        
        let data = status.to_bytes();
        file.write_all(&data)?;
        file.sync_all()?;
        Ok(())
    }
    
    pub fn read(&self) -> Result<ServiceStatus> {
        let mut file = File::open(&self.path)?;
        let mut data = [0u8; 20];
        file.read_exact(&mut data)?;
        ServiceStatus::from_bytes(&data)
    }
}

#[cfg(target_family = "unix")]
#[derive(Debug, Clone, Copy)]
pub struct ServiceStatus {
    pub state: u8,
    pub pid: u32,
    pub started_at: u64,
    pub paused: bool,
    pub want: u8,
    pub got_term: bool,
    pub normally_down: bool,
}

#[cfg(target_family = "unix")]
impl ServiceStatus {
    pub fn new() -> Self {
        ServiceStatus {
            state: 0,
            pid: 0,
            started_at: 0,
            paused: false,
            want: 0,
            got_term: false,
            normally_down: false,
        }
    }
    
    pub fn to_bytes(&self) -> [u8; 20] {
        let mut buf = [0u8; 20];
        buf[0] = self.state;
        buf[1..5].copy_from_slice(&self.pid.to_le_bytes());
        buf[5..13].copy_from_slice(&self.started_at.to_le_bytes());
        buf[13] = self.paused as u8;
        buf[14] = self.want;
        buf[15] = self.got_term as u8;
        buf[16] = self.normally_down as u8;
        buf
    }
    
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < 20 {
            return Err(RunitError::Protocol("Status data too short".into()));
        }
        Ok(ServiceStatus {
            state: data[0],
            pid: u32::from_le_bytes([data[1], data[2], data[3], data[4]]),
            started_at: u64::from_le_bytes([
                data[5], data[6], data[7], data[8],
                data[9], data[10], data[11], data[12],
            ]),
            paused: data[13] != 0,
            want: data[14],
            got_term: data[15] != 0,
            normally_down: data[16] != 0,
        })
    }
}

#[cfg(target_family = "unix")]
impl Default for ServiceStatus {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_family = "unix")]
pub struct ControlClient {
    control_path: PathBuf,
    ok_path: PathBuf,
}

#[cfg(target_family = "unix")]
impl ControlClient {
    pub fn new<P: AsRef<Path>>(supervise_dir: P) -> Self {
        let base = supervise_dir.as_ref();
        ControlClient {
            control_path: base.join(CONTROL_PIPE),
            ok_path: base.join(OK_PIPE),
        }
    }
    
    pub fn send(&self, cmd: ControlCommand) -> Result<()> {
        let mut control_fd = open(&self.control_path, OFlag::O_WRONLY, Mode::empty())?;
        write(control_fd, &[cmd.as_byte()])?;
        close(control_fd)?;
        
        let mut ok_fd = open(&self.ok_path, OFlag::O_RDONLY, Mode::empty())?;
        let mut buf = [0u8; 1];
        read(ok_fd, &mut buf)?;
        close(ok_fd)?;
        
        Ok(())
    }
    
    pub fn send_no_wait(&self, cmd: ControlCommand) -> Result<()> {
        let mut control_fd = open(&self.control_path, OFlag::O_WRONLY | OFlag::O_NONBLOCK, Mode::empty())?;
        write(control_fd, &[cmd.as_byte()])?;
        close(control_fd)?;
        Ok(())
    }
}

#[cfg(target_family = "unix")]
pub fn acquire_lock<P: AsRef<Path>>(service_dir: P) -> Result<File> {
    let lock_path = service_dir.as_ref().join(SUPERVISE_DIR).join("lock");
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .open(&lock_path)?;
    
    use nix::fcntl::flock;
    use nix::fcntl::FlockArg;
    flock(file.as_raw_fd(), FlockArg::LockExclusiveNonblock)
        .map_err(|_| RunitError::Service("Service already supervised".into()))?;
    
    Ok(file)
}

#[cfg(target_family = "unix")]
pub fn check_service_dir(service_dir: &Path) -> Result<()> {
    let run_path = service_dir.join(SERVICE_RUN);
    if !run_path.exists() {
        return Err(RunitError::NotFound(format!("Missing run script: {}", run_path.display())));
    }
    Ok(())
}