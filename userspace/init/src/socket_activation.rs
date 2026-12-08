//! Socket activation for init system

use std::collections::HashMap;
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use tokio::net::{TcpListener as AsyncTcpListener, UnixListener as AsyncUnixListener, UdpSocket as AsyncUdpSocket};
use tokio::sync::mpsc;
use tracing::{info, warn, error, debug};

#[derive(Debug, Clone)]
pub struct SocketConfig {
    pub name: String,
    pub socket_type: SocketType,
    pub address: SocketAddress,
    pub service: String,
    pub backlog: i32,
    pub max_connections: usize,
    pub accept: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketType {
    Stream,
    Datagram,
    SeqPacket,
}

#[derive(Debug, Clone)]
pub enum SocketAddress {
    Tcp(SocketAddr),
    Udp(SocketAddr),
    Unix(PathBuf),
    Vsock(u32, u32), // CID, port
}

pub struct SocketManager {
    sockets: Arc<Mutex<HashMap<String, ActiveSocket>>>,
    listener_handles: Vec<tokio::task::JoinHandle<()>>,
}

struct ActiveSocket {
    config: SocketConfig,
    #[allow(dead_code)]
    tx: mpsc::Sender<AcceptedConnection>,
}

#[derive(Debug)]
pub struct AcceptedConnection {
    pub socket_name: String,
    pub fd: std::os::unix::io::RawFd,
    pub peer_addr: Option<std::net::SocketAddr>,
}

impl SocketManager {
    pub fn new() -> Self {
        Self {
            sockets: Arc::new(Mutex::new(HashMap::new())),
            listener_handles: Vec::new(),
        }
    }
    
    pub async fn start(&mut self) -> Result<()> {
        info!("Starting socket activation manager");
        Ok(())
    }
    
    pub fn add_socket(&mut self, config: SocketConfig) -> Result<()> {
        let (tx, mut rx) = mpsc::channel::<AcceptedConnection>(config.max_connections);
        
        // Start listener based on socket type
        let listener_handle = match &config.address {
            SocketAddress::Tcp(addr) => self.start_tcp_listener(config.clone(), *addr, tx)?,
            SocketAddress::Udp(addr) => self.start_udp_listener(config.clone(), *addr, tx)?,
            SocketAddress::Unix(path) => self.start_unix_listener(config.clone(), path.clone(), tx)?,
            SocketAddress::Vsock(_, _) => {
                // VSOCK not implemented yet
                return Err(anyhow::anyhow!("VSOCK not supported yet"));
            }
        };
        
        self.listener_handles.push(listener_handle);
        
        // Handle accepted connections
        let service_name = config.service.clone();
        let sockets = self.sockets.clone();
        
        tokio::spawn(async move {
            while let Some(conn) = rx.recv().await {
                debug!("Accepted connection on socket: {}", conn.socket_name);
                // Would hand off to service
                // For now, just log
                info!("Connection for service {} from {:?}", service_name, conn.peer_addr);
            }
        });
        
        self.sockets.lock().unwrap().insert(config.name.clone(), ActiveSocket {
            config,
            tx,
        });
        
        Ok(())
    }
    
    fn start_tcp_listener(
        &self,
        config: SocketConfig,
        addr: SocketAddr,
        tx: mpsc::Sender<AcceptedConnection>,
    ) -> Result<tokio::task::JoinHandle<()>> {
        let name = config.name.clone();
        
        let handle = tokio::spawn(async move {
            let listener = match AsyncTcpListener::bind(addr).await {
                Ok(l) => l,
                Err(e) => {
                    error!("Failed to bind TCP socket {}: {}", name, e);
                    return;
                }
            };
            
            info!("Listening on TCP socket {} at {}", name, addr);
            
            loop {
                match listener.accept().await {
                    Ok((stream, peer_addr)) => {
                        // Get raw fd
                        #[cfg(unix)]
                        {
                            use std::os::unix::io::AsRawFd;
                            let fd = stream.as_raw_fd();
                            
                            if tx.send(AcceptedConnection {
                                socket_name: name.clone(),
                                fd,
                                peer_addr: Some(peer_addr),
                            }).await.is_err() {
                                break; // Channel closed
                            }
                        }
                    }
                    Err(e) => {
                        error!("Error accepting on {}: {}", name, e);
                        sleep(Duration::from_secs(1)).await;
                    }
                }
            }
        });
        
        Ok(handle)
    }
    
    fn start_udp_listener(
        &self,
        config: SocketConfig,
        addr: SocketAddr,
        tx: mpsc::Sender<AcceptedConnection>,
    ) -> Result<tokio::task::JoinHandle<()>> {
        let name = config.name.clone();
        
        let handle = tokio::spawn(async move {
            let socket = match AsyncUdpSocket::bind(addr).await {
                Ok(s) => s,
                Err(e) => {
                    error!("Failed to bind UDP socket {}: {}", name, e);
                    return;
                }
            };
            
            info!("Listening on UDP socket {} at {}", name, addr);
            
            let mut buf = vec![0u8; 65536];
            
            loop {
                match socket.recv_from(&mut buf).await {
                    Ok((len, peer_addr)) => {
                        // For UDP, we'd need to handle differently
                        // This is a simplified version
                        debug!("Received UDP packet on {} from {}", name, peer_addr);
                    }
                    Err(e) => {
                        error!("Error receiving on {}: {}", name, e);
                    }
                }
            }
        });
        
        Ok(handle)
    }
    
    fn start_unix_listener(
        &self,
        config: SocketConfig,
        path: PathBuf,
        tx: mpsc::Sender<AcceptedConnection>,
    ) -> Result<tokio::task::JoinHandle<()>> {
        let name = config.name.clone();
        let path_clone = path.clone();
        
        // Remove existing socket file
        let _ = std::fs::remove_file(&path);
        
        let handle = tokio::spawn(async move {
            let listener = match AsyncUnixListener::bind(&path).await {
                Ok(l) => l,
                Err(e) => {
                    error!("Failed to bind Unix socket {}: {}", name, e);
                    return;
                }
            };
            
            // Set permissions
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&path).unwrap().permissions();
                perms.set_mode(0o666);
                std::fs::set_permissions(&path, perms).ok();
            }
            
            info!("Listening on Unix socket {} at {}", name, path.display());
            
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        #[cfg(unix)]
                        {
                            use std::os::unix::io::AsRawFd;
                            let fd = stream.as_raw_fd();
                            
                            if tx.send(AcceptedConnection {
                                socket_name: name.clone(),
                                fd,
                                peer_addr: None,
                            }).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        error!("Error accepting on {}: {}", name, e);
                        sleep(Duration::from_secs(1)).await;
                    }
                }
            }
            
            // Cleanup
            let _ = std::fs::remove_file(&path_clone);
        });
        
        Ok(handle)
    }
    
    pub fn get_socket_fd(&self, name: &str) -> Option<std::os::unix::io::RawFd> {
        // Return the listening socket fd for the service to use
        // This would be used for socket activation (systemd-style)
        None
    }
    
    pub async fn stop(&mut self) {
        info!("Stopping socket activation manager");
        
        for handle in self.listener_handles.drain(..) {
            handle.abort();
        }
        
        self.sockets.lock().unwrap().clear();
    }
}

impl Default for SocketManager {
    fn default() -> Self {
        Self::new()
    }
}

use std::time::Duration;
use tokio::time::sleep;