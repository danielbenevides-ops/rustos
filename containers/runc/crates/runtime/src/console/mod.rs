//! Console/PTY management for containers

use nix::pty::{forkpty, openpty, Winsize};
use nix::unistd::{Pid, close};
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use std::path::Path;
use std::io::{Read, Write};
use tracing::{debug, error};
use crate::RuntimeError;

/// Console socket for container I/O
pub struct Console {
    master_fd: RawFd,
    slave_fd: RawFd,
    pid: Option<Pid>,
}

impl Console {
    /// Create a new pseudo-terminal pair
    pub fn new() -> Result<Self, RuntimeError> {
        let (master, slave) = openpty(None, None)
            .map_err(|e| RuntimeError::Process(format!("openpty failed: {}", e)))?;
        
        Ok(Self {
            master_fd: master,
            slave_fd: slave,
            pid: None,
        })
    }
    
    /// Create console with specific window size
    pub fn with_winsize(ws: Winsize) -> Result<Self, RuntimeError> {
        let console = Self::new()?;
        console.set_winsize(ws)?;
        Ok(console)
    }
    
    /// Fork and attach child to console slave
    pub fn fork(&mut self) -> Result<Pid, RuntimeError> {
        let winsize = self.get_winsize()?;
        let pid = forkpty(Some(&winsize), None)
            .map_err(|e| RuntimeError::Process(format!("forkpty failed: {}", e)))?;
        
        match pid {
            nix::unistd::ForkResult::Parent { child } => {
                self.pid = Some(child);
                // Close slave fd in parent
                close(self.slave_fd).ok();
                Ok(child)
            }
            nix::unistd::ForkResult::Child => {
                // Child process - slave fd becomes stdin/stdout/stderr
                // This code runs in child process
                unsafe {
                    libc::dup2(self.slave_fd, 0);
                    libc::dup2(self.slave_fd, 1);
                    libc::dup2(self.slave_fd, 2);
                }
                close(self.master_fd).ok();
                close(self.slave_fd).ok();
                // Child continues execution
                std::process::exit(0); // Placeholder - actual child logic elsewhere
            }
        }
    }
    
    /// Get master file descriptor for I/O
    pub fn master_fd(&self) -> RawFd {
        self.master_fd
    }
    
    /// Get slave file descriptor
    pub fn slave_fd(&self) -> RawFd {
        self.slave_fd
    }
    
    /// Get console window size
    pub fn get_winsize(&self) -> Result<Winsize, RuntimeError> {
        let mut ws = Winsize::default();
        unsafe {
            let ret = libc::ioctl(self.master_fd, libc::TIOCGWINSZ, &mut ws);
            if ret < 0 {
                return Err(RuntimeError::Process("ioctl TIOCGWINSZ failed".to_string()));
            }
        }
        Ok(ws)
    }
    
    /// Set console window size
    pub fn set_winsize(&self, ws: Winsize) -> Result<(), RuntimeError> {
        unsafe {
            let ret = libc::ioctl(self.master_fd, libc::TIOCSWINSZ, &ws);
            if ret < 0 {
                return Err(RuntimeError::Process("ioctl TIOCSWINSZ failed".to_string()));
            }
        }
        Ok(())
    }
    
    /// Resize console
    pub fn resize(&self, rows: u16, cols: u16) -> Result<(), RuntimeError> {
        let ws = Winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        self.set_winsize(ws)
    }
    
    /// Read from console master
    pub fn read(&self, buf: &mut [u8]) -> Result<usize, RuntimeError> {
        let n = unsafe {
            libc::read(self.master_fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len())
        };
        if n < 0 {
            return Err(RuntimeError::Process("read from console failed".to_string()));
        }
        Ok(n as usize)
    }
    
    /// Write to console master
    pub fn write(&self, buf: &[u8]) -> Result<usize, RuntimeError> {
        let n = unsafe {
            libc::write(self.master_fd, buf.as_ptr() as *const libc::c_void, buf.len())
        };
        if n < 0 {
            return Err(RuntimeError::Process("write to console failed".to_string()));
        }
        Ok(n as usize)
    }
    
    /// Get child PID
    pub fn pid(&self) -> Option<Pid> {
        self.pid
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        if self.master_fd >= 0 {
            close(self.master_fd).ok();
        }
        if self.slave_fd >= 0 {
            close(self.slave_fd).ok();
        }
    }
}

/// Console socket for OCI runtime (Unix domain socket)
pub mod socket {
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
    use std::path::Path;
    use std::io::{Read, Write};
    use nix::sys::socket::{sendmsg, ControlMessage, MsgFlags};
    use nix::sys::socket::sockopt::SetFdPass;
    use tracing::{debug, error};
    use crate::RuntimeError;
    
    /// Create a console socket pair for passing master FD to runtime
    pub fn create_console_socket(path: &Path) -> Result<UnixListener, RuntimeError> {
        // Remove existing socket
        if path.exists() {
            std::fs::remove_file(path)
                .map_err(|e| RuntimeError::Process(format!("Failed to remove old socket: {}", e)))?;
        }
        
        let listener = UnixListener::bind(path)
            .map_err(|e| RuntimeError::Process(format!("Failed to bind console socket: {}", e)))?;
        
        Ok(listener)
    }
    
    /// Accept console connection and receive master FD
    pub fn accept_console(listener: &UnixListener) -> Result<(UnixStream, RawFd), RuntimeError> {
        let (stream, _) = listener.accept()
            .map_err(|e| RuntimeError::Process(format!("Failed to accept console connection: {}", e)))?;
        
        // Receive file descriptor via SCM_RIGHTS
        let mut buf = [0u8; 1];
        let mut cmsg_space = nix::cmsg_space!([RawFd; 1]);
        let mut msg = nix::sys::socket::msghdr::new()
            .with_iov(&mut [nix::sys::uio::IoVec::from_mut_slice(&mut buf)])
            .with_cmsgs(&mut cmsg_space);
        
        let _ = stream.as_raw_fd(); // Get raw fd for recvmsg
        
        // This is simplified - real implementation would use recvmsg with SCM_RIGHTS
        // For now return a placeholder
        Ok((stream, -1))
    }
    
    /// Send console master FD over socket
    pub fn send_console_fd(socket: &UnixStream, master_fd: RawFd) -> Result<(), RuntimeError> {
        let mut buf = [1u8; 1];
        let fds = [master_fd];
        let cmsg = ControlMessage::ScmRights(&fds);
        
        let msg = nix::sys::socket::msghdr::new()
            .with_iov(&mut [nix::sys::uio::IoVec::from_mut_slice(&mut buf)])
            .with_cmsgs(&mut [cmsg]);
        
        sendmsg(socket.as_raw_fd(), &msg, MsgFlags::empty())
            .map_err(|e| RuntimeError::Process(format!("Failed to send console FD: {}", e)))?;
        
        Ok(())
    }
}

/// Console copy for stdio forwarding
pub mod copy {
    use std::io::{Read, Write, Result as IoResult};
    use std::os::unix::io::RawFd;
    use nix::unistd::{read, write};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::mpsc;
    
    /// Copy data between console and stdio
    pub async fn copy_console(
        master_fd: RawFd,
        mut stdin: tokio::io::Stdin,
        mut stdout: tokio::io::Stdout,
    ) -> IoResult<()> {
        let (tx, mut rx) = mpsc::channel(1024);
        
        // Spawn task to read from console master
        let master_read = master_fd;
        tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            loop {
                match unsafe { libc::read(master_read, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) } {
                    n if n > 0 => {
                        buf.truncate(n as usize);
                        if tx.send(buf.clone()).await.is_err() {
                            break;
                        }
                        buf.resize(4096, 0);
                    }
                    _ => break,
                }
            }
        });
        
        // Forward to stdout
        while let Some(data) = rx.recv().await {
            stdout.write_all(&data).await?;
        }
        
        Ok(())
    }
    
    /// Set raw mode on terminal
    pub fn set_raw_mode(fd: RawFd) -> IoResult<()> {
        use nix::sys::termios::{tcgetattr, tcsetattr, SetArg, LocalFlags, InputFlags, OutputFlags, ControlFlags};
        
        let mut termios = tcgetattr(fd)?;
        termios.local_flags &= !(LocalFlags::ICANON | LocalFlags::ECHO | LocalFlags::ISIG);
        termios.input_flags &= !(InputFlags::BRKINT | InputFlags::ICRNL | InputFlags::INPCK | InputFlags::ISTRIP | InputFlags::IXON);
        termios.output_flags &= !(OutputFlags::OPOST);
        termios.control_flags &= !(ControlFlags::CSIZE | ControlFlags::PARENB);
        termios.control_flags |= ControlFlags::CS8;
        
        tcsetattr(fd, SetArg::TCSANOW, &termios)?;
        Ok(())
    }
    
    /// Restore terminal mode
    pub fn restore_mode(fd: RawFd, original: &nix::sys::termios::Termios) -> IoResult<()> {
        use nix::sys::termios::{tcsetattr, SetArg};
        tcsetattr(fd, SetArg::TCSANOW, original)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_console_creation() {
        let console = Console::new();
        assert!(console.is_ok());
        let console = console.unwrap();
        assert!(console.master_fd() >= 0);
    }
    
    #[test]
    fn test_winsize() {
        let ws = Winsize {
            ws_row: 24,
            ws_col: 80,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let console = Console::with_winsize(ws).unwrap();
        let got = console.get_winsize().unwrap();
        assert_eq!(got.ws_row, 24);
        assert_eq!(got.ws_col, 80);
    }
}