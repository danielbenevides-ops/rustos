//! Socket listener for activation

use std::net::{SocketAddr, SocketAddrV4, SocketAddrV6};
use std::path::PathBuf;
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::{TcpListener, UnixListener, UdpSocket};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result};
use nix::unistd::{getuid, getgid};

/// Socket type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketType {
    Stream,    // TCP/Unix stream
    Datagram,  // UDP/Unix datagram
    SeqPacket, // Sequential packet
}

/// Socket configuration
#[derive(Debug, Clone)]
pub struct SocketConfig {
    /// Socket name
    pub name: String,
    /// Socket type
    pub socket_type: SocketType,
    /// Address to bind (for INET)
    pub address: SocketAddr,
    /// Path for Unix sockets
    pub unix_path: Option<PathBuf>,
    /// Backlog for listen()
    pub backlog: i32,
    /// User to own socket
    pub user: Option<String>,
    /// Group to own socket
    pub group: Option<String>,
    /// File mode for Unix socket
    pub mode: Option<u32>,
    /// Reuse address
    pub reuse_addr: bool,
    /// Reuse port
    pub reuse_port: bool,
    /// TCP nodelay
    pub nodelay: bool,
    /// TCP keepalive
    pub keepalive: Option<std::time::Duration>,
}

/// Socket listener
pub struct SocketListener {
    config: SocketConfig,
    tcp_listener: Option<TcpListener>,
    unix_listener: Option<UnixListener>,
    udp_socket: Option<UdpSocket>,
    fd: Option<RawFd>,
}

impl SocketListener {
    /// Create a new socket listener
    pub fn new(config: SocketConfig) -> Result<Self> {
        Ok(Self {
            config,
            tcp_listener: None,
            unix_listener: None,
            udp_socket: None,
            fd: None,
        })
    }

    /// Bind the socket
    pub async fn bind(&mut self) -> Result<()> {
        match self.config.socket_type {
            SocketType::Stream => {
                if let Some(path) = &self.config.unix_path {
                    self.bind_unix_stream(path).await?;
                } else {
                    self.bind_tcp().await?;
                }
            }
            SocketType::Datagram => {
                if let Some(path) = &self.config.unix_path {
                    self.bind_unix_datagram(path).await?;
                } else {
                    self.bind_udp().await?;
                }
            }
            SocketType::SeqPacket => {
                return Err(Error::Other("SeqPacket not yet supported".to_string()));
            }
        }
        Ok(())
    }

    /// Bind TCP listener
    async fn bind_tcp(&mut self) -> Result<()> {
        let socket = Socket::new(
            Domain::for_address(self.config.address),
            Type::STREAM,
            Some(Protocol::TCP),
        )?;

        socket.set_reuse_address(self.config.reuse_addr)?;
        #[cfg(target_os = "linux")]
        socket.set_reuse_port(self.config.reuse_port)?;

        socket.bind(&self.config.address.into())?;
        socket.listen(self.config.backlog)?;
        socket.set_nonblocking(true)?;

        let fd = socket.as_raw_fd();
        self.fd = Some(fd);

        let listener = TcpListener::from_std(std::net::TcpListener::from_raw_fd(fd))?;
        
        // Set TCP options
        if self.config.nodelay {
            // Note: nodelay is per-connection, not per-listener
        }

        self.tcp_listener = Some(listener);
        info!("Bound TCP socket for {} on {}", self.config.name, self.config.address);
        Ok(())
    }

    /// Bind UDP socket
    async fn bind_udp(&mut self) -> Result<()> {
        let socket = Socket::new(
            Domain::for_address(self.config.address),
            Type::DGRAM,
            Some(Protocol::UDP),
        )?;

        socket.set_reuse_address(self.config.reuse_addr)?;
        #[cfg(target_os = "linux")]
        socket.set_reuse_port(self.config.reuse_port)?;

        socket.bind(&self.config.address.into())?;
        socket.set_nonblocking(true)?;

        let fd = socket.as_raw_fd();
        self.fd = Some(fd);

        let udp_socket = UdpSocket::from_std(std::net::UdpSocket::from_raw_fd(fd))?;
        self.udp_socket = Some(udp_socket);
        
        info!("Bound UDP socket for {} on {}", self.config.name, self.config.address);
        Ok(())
    }

    /// Bind Unix stream socket
    async fn bind_unix_stream(&mut self, path: &PathBuf) -> Result<()> {
        // Remove existing socket file
        if path.exists() {
            tokio::fs::remove_file(path).await.ok();
        }

        // Create parent directory
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
        socket.set_reuse_address(self.config.reuse_addr)?;
        socket.bind(&socket2::SockAddr::unix(path)?)?;
        socket.listen(self.config.backlog)?;
        socket.set_nonblocking(true)?;

        let fd = socket.as_raw_fd();
        self.fd = Some(fd);

        let listener = UnixListener::from_std(std::os::unix::net::UnixListener::from_raw_fd(fd))?;
        self.unix_listener = Some(listener);

        // Set permissions
        if let Some(mode) = self.config.mode {
            let metadata = tokio::fs::metadata(path).await?;
            let mut perms = metadata.permissions();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                perms.set_mode(mode);
                tokio::fs::set_permissions(path, perms).await?;
            }
        }

        // Set ownership
        if let (Some(user), Some(group)) = (&self.config.user, &self.config.group) {
            // Would need to chown
        }

        info!("Bound Unix stream socket for {} at {:?}", self.config.name, path);
        Ok(())
    }

    /// Bind Unix datagram socket
    async fn bind_unix_datagram(&mut self, path: &PathBuf) -> Result<()> {
        if path.exists() {
            tokio::fs::remove_file(path).await.ok();
        }

        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let socket = Socket::new(Domain::UNIX, Type::DGRAM, None)?;
        socket.bind(&socket2::SockAddr::unix(path)?)?;
        socket.set_nonblocking(true)?;

        let fd = socket.as_raw_fd();
        self.fd = Some(fd);

        let udp_socket = UdpSocket::from_std(std::net::UdpSocket::from_raw_fd(fd))?;
        self.udp_socket = Some(udp_socket);

        info!("Bound Unix datagram socket for {} at {:?}", self.config.name, path);
        Ok(())
    }

    /// Accept a connection (for stream sockets)
    pub async fn accept(&self) -> Result<AcceptedSocket> {
        if let Some(listener) = &self.tcp_listener {
            let (stream, addr) = listener.accept().await?;
            return Ok(AcceptedSocket::Tcp(stream, addr));
        }

        if let Some(listener) = &self.unix_listener {
            let (stream, addr) = listener.accept().await?;
            return Ok(AcceptedSocket::Unix(stream, addr));
        }

        Err(Error::Other("No stream listener".to_string()))
    }

    /// Receive a datagram (for datagram sockets)
    pub async fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr)> {
        if let Some(socket) = &self.udp_socket {
            let (size, addr) = socket.recv_from(buf).await?;
            return Ok((size, addr));
        }

        Err(Error::Other("No datagram socket".to_string()))
    }

    /// Get file descriptor for passing to service
    pub fn fd(&self) -> Option<RawFd> {
        self.fd
    }

    /// Get socket name
    pub fn name(&self) -> &str {
        &self.config.name
    }

    /// Get socket config
    pub fn config(&self) -> &SocketConfig {
        &self.config
    }

    /// Close the socket
    pub async fn close(&mut self) -> Result<()> {
        self.tcp_listener = None;
        self.unix_listener = None;
        self.udp_socket = None;
        
        if let Some(fd) = self.fd.take() {
            unsafe { libc::close(fd); }
        }
        
        // Remove Unix socket file
        if let Some(path) = &self.config.unix_path {
            tokio::fs::remove_file(path).await.ok();
        }

        Ok(())
    }
}

/// Accepted socket
pub enum AcceptedSocket {
    Tcp(tokio::net::TcpStream, SocketAddr),
    Unix(tokio::net::UnixStream, std::os::unix::net::SocketAddr),
}

impl AcceptedSocket {
    /// Get file descriptor
    pub fn fd(&self) -> RawFd {
        match self {
            AcceptedSocket::Tcp(stream, _) => stream.as_raw_fd(),
            AcceptedSocket::Unix(stream, _) => stream.as_raw_fd(),
        }
    }

    /// Convert to TcpStream
    pub fn into_tcp_stream(self) -> Option<tokio::net::TcpStream> {
        match self {
            AcceptedSocket::Tcp(stream, _) => Some(stream),
            _ => None,
        }
    }

    /// Convert to UnixStream
    pub fn into_unix_stream(self) -> Option<tokio::net::UnixStream> {
        match self {
            AcceptedSocket::Unix(stream, _) => Some(stream),
            _ => None,
        }
    }
}

/// Socket activation environment
pub struct ActivationEnvironment {
    /// Listening file descriptors
    pub listen_fds: Vec<RawFd>,
    /// Socket names corresponding to FDs
    pub listen_fds_names: Vec<String>,
    /// Number of listen FDs
    pub listen_fd_count: usize,
}

impl ActivationEnvironment {
    /// Create from environment variables (systemd-style)
    pub fn from_env() -> Self {
        let listen_fds = std::env::var("LISTEN_FDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);

        let listen_pid = std::env::var("LISTEN_PID")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);

        // Verify we're the intended process
        if listen_pid != 0 && listen_pid != std::process::id() as i32 {
            return Self {
                listen_fds: Vec::new(),
                listen_fds_names: Vec::new(),
                listen_fd_count: 0,
            };
        }

        let mut fds = Vec::new();
        let mut names = Vec::new();

        for i in 0..listen_fds {
            let fd = 3 + i as RawFd; // FDs start at 3 (SD_LISTEN_FDS_START)
            fds.push(fd);
            
            // Try to get name from LISTEN_FDNAMES
            if let Ok(names_str) = std::env::var("LISTEN_FDNAMES") {
                let fd_names: Vec<&str> = names_str.split(':').collect();
                if i < fd_names.len() {
                    names.push(fd_names[i].to_string());
                } else {
                    names.push(format!("fd-{}", fd));
                }
            } else {
                names.push(format!("fd-{}", fd));
            }
        }

        Self {
            listen_fds: fds,
            listen_fds_names: names,
            listen_fd_count: listen_fds as usize,
        }
    }

    /// Get FD by name
    pub fn fd_by_name(&self, name: &str) -> Option<RawFd> {
        self.listen_fds_names.iter()
            .position(|n| n == name)
            .map(|i| self.listen_fds[i])
    }

    /// Take FDs (consume them)
    pub fn take_fds(&mut self) -> Vec<RawFd> {
        std::mem::take(&mut self.listen_fds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_tcp_listener() {
        let config = SocketConfig {
            name: "test-tcp".to_string(),
            socket_type: SocketType::Stream,
            address: "127.0.0.1:0".parse().unwrap(),
            unix_path: None,
            backlog: 128,
            user: None,
            group: None,
            mode: None,
            reuse_addr: true,
            reuse_port: false,
            nodelay: false,
            keepalive: None,
        };

        let mut listener = SocketListener::new(config).unwrap();
        listener.bind().await.unwrap();

        assert!(listener.fd().is_some());
        listener.close().await.unwrap();
    }

    #[tokio::test]
    async fn test_unix_listener() {
        let dir = tempdir().unwrap();
        let sock_path = dir.path().join("test.sock");

        let config = SocketConfig {
            name: "test-unix".to_string(),
            socket_type: SocketType::Stream,
            address: "127.0.0.1:0".parse().unwrap(),
            unix_path: Some(sock_path.clone()),
            backlog: 128,
            user: None,
            group: None,
            mode: Some(0o666),
            reuse_addr: true,
            reuse_port: false,
            nodelay: false,
            keepalive: None,
        };

        let mut listener = SocketListener::new(config).unwrap();
        listener.bind().await.unwrap();

        assert!(sock_path.exists());
        assert!(listener.fd().is_some());
        listener.close().await.unwrap();
    }
}