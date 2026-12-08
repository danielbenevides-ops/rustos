//! Socket activation for runit services (systemd-compatible)

pub mod socket;
pub mod listener;
pub mod activator;

pub use socket::{SocketConfig, SocketType, SocketAddress};
pub use listener::{SocketListener, ListenerConfig};
pub use activator::{SocketActivator, ActivationConfig};

use runit_core::{Error, Result, Service, ServiceType};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::net::{TcpListener, UnixListener, UdpSocket};
use socket2::{Socket, Domain, Type, Protocol, SockAddr};
use nix::sys::socket::{setsockopt, sockopt::ReuseAddr, sockopt::ReusePort};
use tracing::{debug, info, warn};
use hyper::server::conn::AddrIncoming;
use axum::Router;

/// Main socket activator for runit
pub struct SocketActivator {
    /// Socket directory
    socket_dir: PathBuf,
    /// Active listeners
    listeners: Arc<RwLock<HashMap<String, SocketListener>>>,
    /// Service socket configs
    service_sockets: Arc<RwLock<HashMap<String, Vec<SocketConfig>>>>,
    /// Configuration
    config: ActivationConfig,
}

/// Activation configuration
#[derive(Debug, Clone)]
pub struct ActivationConfig {
    /// Socket directory
    pub socket_dir: PathBuf,
    /// Default backlog
    pub default_backlog: i32,
    /// Enable systemd compatibility
    pub systemd_compat: bool,
    /// Default socket permissions
    pub default_permissions: u32,
    /// Default socket user
    pub default_user: Option<String>,
    /// Default socket group
    pub default_group: Option<String>,
}

impl Default for ActivationConfig {
    fn default() -> Self {
        Self {
            socket_dir: PathBuf::from("/run/runit/sockets"),
            default_backlog: 128,
            systemd_compat: true,
            default_permissions: 0o666,
            default_user: None,
            default_group: None,
        }
    }
}

impl SocketActivator {
    /// Create a new socket activator
    pub fn new(config: ActivationConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.socket_dir)?;
        
        Ok(Self {
            socket_dir: config.socket_dir.clone(),
            listeners: Arc::new(RwLock::new(HashMap::new())),
            service_sockets: Arc::new(RwLock::new(HashMap::new())),
            config,
        })
    }

    /// Register sockets for a service
    pub async fn register_service_sockets(&self, service: &Service) -> Result<()> {
        let sockets = self.extract_socket_configs(service)?;
        if sockets.is_empty() {
            return Ok(());
        }

        self.service_sockets.write().await.insert(service.name.clone(), sockets.clone());

        // Create listeners for each socket
        for socket_config in sockets {
            let listener = self.create_listener(&socket_config).await?;
            let key = format!("{}#{}", service.name, socket_config.name);
            self.listeners.write().await.insert(key, listener);
        }

        info!("Registered {} sockets for service: {}", sockets.len(), service.name);
        Ok(())
    }

    /// Extract socket configurations from service
    fn extract_socket_configs(&self, service: &Service) -> Result<Vec<SocketConfig>> {
        let mut sockets = Vec::new();

        // Check if service has socket activation config
        if service.service_type == ServiceType::Socket {
            // Load from service directory
            if let Some(path) = &service.path {
                let socket_dir = path.join("sockets");
                if socket_dir.exists() {
                    for entry in std::fs::read_dir(&socket_dir)? {
                        let entry = entry?;
                        if entry.path().extension().map_or(false, |e| e == "toml") {
                            let config: SocketConfig = toml::from_str(&std::fs::read_to_string(entry.path())?)?;
                            sockets.push(config);
                        }
                    }
                }
            }
        }

        Ok(sockets)
    }

    /// Create a socket listener from config
    async fn create_listener(&self, config: &SocketConfig) -> Result<SocketListener> {
        let socket_path = self.socket_dir.join(&config.name);
        
        match config.socket_type {
            SocketType::Stream => {
                let listener = match &config.address {
                    SocketAddress::Tcp(addr) => {
                        let std_listener = std::net::TcpListener::bind(addr)?;
                        std_listener.set_nonblocking(true)?;
                        let tokio_listener = TcpListener::from_std(std_listener)?;
                        SocketListener::Tcp(tokio_listener)
                    }
                    SocketAddress::Unix(path) => {
                        if path.exists() {
                            std::fs::remove_file(path)?;
                        }
                        if let Some(parent) = path.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let std_listener = std::os::unix::net::UnixListener::bind(path)?;
                        std_listener.set_nonblocking(true)?;
                        let tokio_listener = UnixListener::from_std(std_listener)?;
                        SocketListener::Unix(tokio_listener)
                    }
                    SocketAddress::Udp(addr) => {
                        let std_socket = std::net::UdpSocket::bind(addr)?;
                        std_socket.set_nonblocking(true)?;
                        let tokio_socket = UdpSocket::from_std(std_socket)?;
                        SocketListener::Udp(tokio_socket)
                    }
                    SocketAddress::Vsock(cid, port) => {
                        // VSOCK not directly supported in tokio, use socket2
                        let socket = Socket::new(Domain::VSOCK, Type::STREAM, Some(Protocol::TCP))?;
                        setsockopt(&socket, ReuseAddr, &true)?;
                        setsockopt(&socket, ReusePort, &true)?;
                        let addr = sock_addr_vsock(cid, port)?;
                        socket.bind(&addr)?;
                        socket.listen(self.config.default_backlog)?;
                        socket.set_nonblocking(true)?;
                        SocketListener::Vsock(socket)
                    }
                };
                
                Ok(SocketListener::new(config.name.clone(), listener))
            }
            SocketType::Datagram => {
                // Similar to UDP
                let listener = match &config.address {
                    SocketAddress::Udp(addr) => {
                        let std_socket = std::net::UdpSocket::bind(addr)?;
                        std_socket.set_nonblocking(true)?;
                        let tokio_socket = UdpSocket::from_std(std_socket)?;
                        SocketListener::Udp(tokio_socket)
                    }
                    SocketAddress::Unix(path) => {
                        if path.exists() {
                            std::fs::remove_file(path)?;
                        }
                        if let Some(parent) = path.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let std_listener = std::os::unix::net::UnixListener::bind(path)?;
                        std_listener.set_nonblocking(true)?;
                        let tokio_listener = UnixListener::from_std(std_listener)?;
                        SocketListener::Unix(tokio_listener)
                    }
                    _ => return Err(Error::Config(runit_core::error::ConfigError::ValidationFailed(
                        "Datagram sockets only support UDP and Unix addresses".to_string()
                    ))),
                };
                
                Ok(SocketListener::new(config.name.clone(), listener))
            }
            SocketType::SeqPacket => {
                // Unix seqpacket
                let listener = match &config.address {
                    SocketAddress::Unix(path) => {
                        if path.exists() {
                            std::fs::remove_file(path)?;
                        }
                        let socket = Socket::new(Domain::UNIX, Type::SEQPACKET, None)?;
                        setsockopt(&socket, ReuseAddr, &true)?;
                        let addr = SockAddr::unix(path)?;
                        socket.bind(&addr)?;
                        socket.listen(self.config.default_backlog)?;
                        socket.set_nonblocking(true)?;
                        SocketListener::SeqPacket(socket)
                    }
                    _ => return Err(Error::Config(runit_core::error::ConfigError::ValidationFailed(
                        "SeqPacket sockets only support Unix addresses".to_string()
                    ))),
                };
                
                Ok(SocketListener::new(config.name.clone(), listener))
            }
        }
    }

    /// Get a listener for a service
    pub async fn get_listener(&self, service: &str, socket_name: &str) -> Option<SocketListener> {
        let key = format!("{}#{}", service, socket_name);
        self.listeners.read().await.get(&key).cloned()
    }

    /// Pass socket to service (for socket activation)
    pub async fn activate_service(&self, service: &str, socket_name: &str) -> Result<Vec<std::os::unix::io::RawFd>> {
        let key = format!("{}#{}", service, socket_name);
        let mut listeners = self.listeners.write().await;
        
        if let Some(listener) = listeners.remove(&key) {
            let fds = listener.into_fds()?;
            info!("Activated socket {} for service {}", socket_name, service);
            Ok(fds)
        } else {
            Err(Error::ServiceNotFound(format!("Socket {} not found for service {}", socket_name, service)))
        }
    }

    /// Remove service sockets
    pub async fn remove_service_sockets(&self, service: &str) -> Result<()> {
        let mut listeners = self.listeners.write().await;
        let keys: Vec<_> = listeners.keys()
            .filter(|k| k.starts_with(&format!("{}#", service)))
            .cloned()
            .collect();
        
        for key in keys {
            listeners.remove(&key);
        }
        
        self.service_sockets.write().await.remove(service);
        info!("Removed sockets for service: {}", service);
        Ok(())
    }

    /// List all active sockets
    pub async fn list_sockets(&self) -> Vec<String> {
        self.listeners.read().await.keys().cloned().collect()
    }
}

/// Create VSOCK sockaddr
fn sock_addr_vsock(cid: u32, port: u32) -> Result<SockAddr> {
    use std::os::unix::io::AsRawFd;
    use libc::{sockaddr_vm, AF_VSOCK, VMADDR_CID_ANY};
    
    let mut addr: sockaddr_vm = unsafe { std::mem::zeroed() };
    addr.svm_family = AF_VSOCK as u16;
    addr.svm_cid = cid;
    addr.svm_port = port;
    addr.svm_reserved1 = 0;
    
    Ok(SockAddr::new(addr))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    #[test]
    fn test_activation_config_default() {
        let config = ActivationConfig::default();
        assert_eq!(config.socket_dir, PathBuf::from("/run/runit/sockets"));
        assert_eq!(config.default_backlog, 128);
        assert!(config.systemd_compat);
    }

    #[test]
    fn test_socket_config() {
        let config = SocketConfig {
            name: "http".to_string(),
            socket_type: SocketType::Stream,
            address: SocketAddress::Tcp("127.0.0.1:8080".parse().unwrap()),
            backlog: Some(128),
            permissions: Some(0o666),
            user: None,
            group: None,
            accept: true,
            max_connections: None,
        };
        
        assert_eq!(config.name, "http");
        assert_eq!(config.socket_type, SocketType::Stream);
    }
}