#[cfg(target_family = "unix")]
use crate::{ControlCommand, Result, RunitError, CONTROL_PIPE, OK_PIPE, STATUS_FILE, SUPERVISE_DIR};
#[cfg(target_family = "unix")]
use nix::fcntl::{open, OFlag};
#[cfg(target_family = "unix")]
use nix::sys::stat::Mode;
#[cfg(target_family = "unix")]
use nix::unistd::{close, read, write};
#[cfg(target_family = "unix")]
use std::fs;
#[cfg(target_family = "unix")]
use std::io::{Read, Write};
#[cfg(target_family = "unix")]
use std::os::unix::io::RawFd;
#[cfg(target_family = "unix")]
use std::path::{Path, PathBuf};
#[cfg(target_family = "unix")]
use std::time::Duration;

#[cfg(target_family = "unix")]
pub struct SuperviseClient {
    service_dir: PathBuf,
}

#[cfg(target_family = "unix")]
impl SuperviseClient {
    pub fn new<P: AsRef<Path>>(service_dir: P) -> Self {
        SuperviseClient {
            service_dir: service_dir.as_ref().to_path_buf(),
        }
    }
    
    pub fn control_path(&self) -> PathBuf {
        self.service_dir.join(SUPERVISE_DIR).join(CONTROL_PIPE)
    }
    
    pub fn ok_path(&self) -> PathBuf {
        self.service_dir.join(SUPERVISE_DIR).join(OK_PIPE)
    }
    
    pub fn status_path(&self) -> PathBuf {
        self.service_dir.join(SUPERVISE_DIR).join(STATUS_FILE)
    }
    
    pub fn send_command(&self, cmd: ControlCommand) -> Result<()> {
        let control_fd = open(self.control_path(), OFlag::O_WRONLY, Mode::empty())?;
        write(control_fd, &[cmd.as_byte()])?;
        close(control_fd)?;
        
        let ok_fd = open(self.ok_path(), OFlag::O_RDONLY, Mode::empty())?;
        let mut buf = [0u8; 1];
        let _ = read(ok_fd, &mut buf)?;
        close(ok_fd)?;
        
        Ok(())
    }
    
    pub fn send_command_timeout(&self, cmd: ControlCommand, timeout: Duration) -> Result<()> {
        let control_fd = open(self.control_path(), OFlag::O_WRONLY | OFlag::O_NONBLOCK, Mode::empty())?;
        write(control_fd, &[cmd.as_byte()])?;
        close(control_fd)?;
        
        let start = std::time::Instant::now();
        let ok_path = self.ok_path();
        
        loop {
            match open(&ok_path, OFlag::O_RDONLY | OFlag::O_NONBLOCK, Mode::empty()) {
                Ok(fd) => {
                    let mut buf = [0u8; 1];
                    match read(fd, &mut buf) {
                        Ok(1) => {
                            close(fd)?;
                            return Ok(());
                        }
                        Ok(_) => {}
                        Err(_) => {}
                    }
                    close(fd)?;
                }
                Err(_) => {}
            }
            
            if start.elapsed() >= timeout {
                return Err(RunitError::Protocol("Timeout waiting for OK".into()));
            }
            
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    
    pub fn read_status(&self) -> Result<ServiceStatus> {
        let path = self.status_path();
        let mut file = fs::File::open(path)?;
        let mut data = [0u8; 20];
        file.read_exact(&mut data)?;
        ServiceStatus::from_bytes(&data)
    }
    
    pub fn wait_for_status(&self, expected_state: u8, timeout: Duration) -> Result<ServiceStatus> {
        let start = std::time::Instant::now();
        loop {
            let status = self.read_status()?;
            if status.state == expected_state {
                return Ok(status);
            }
            if start.elapsed() >= timeout {
                return Err(RunitError::Protocol("Timeout waiting for status change".into()));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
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
    
    pub fn state_name(&self) -> &'static str {
        match self.state {
            0 => "down",
            1 => "run",
            2 => "finish",
            _ => "unknown",
        }
    }
    
    pub fn is_running(&self) -> bool {
        self.state == 1 && self.pid != 0
    }
    
    pub fn uptime(&self) -> u64 {
        if self.started_at == 0 {
            return 0;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .saturating_sub(self.started_at)
    }
}

#[cfg(target_family = "unix")]
pub fn find_supervise_dir(service_dir: &Path) -> Option<PathBuf> {
    let supervise_dir = service_dir.join(SUPERVISE_DIR);
    if supervise_dir.exists() && supervise_dir.join(CONTROL_PIPE).exists() {
        Some(supervise_dir)
    } else {
        None
    }
}

#[cfg(target_family = "unix")]
pub fn wait_for_supervise(service_dir: &Path, timeout: Duration) -> Result<PathBuf> {
    let start = std::time::Instant::now();
    loop {
        if let Some(dir) = find_supervise_dir(service_dir) {
            return Ok(dir);
        }
        if start.elapsed() >= timeout {
            return Err(RunitError::Protocol("Timeout waiting for supervise dir".into()));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}