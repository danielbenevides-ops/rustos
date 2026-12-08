//! Socket configuration

use std::net::SocketAddr;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

/// Socket configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocketConfig {
    /// Socket name
    pub name: String,
    /// Socket type
    pub socket_type: SocketType,
    /// Socket address
    pub address: SocketAddress,
    /// Listen backlog
    pub backlog: Option<i32>,
    /// Socket permissions
    pub permissions: Option<u32>,
    /// Socket user
    pub user: Option<String>,
    /// Socket group
    pub group: Option<String>,
    /// Accept connections (for stream sockets)
    pub accept: bool,
    /// Maximum connections
    pub max_connections: Option<usize>,
}

/// Socket type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SocketType {
    Stream,
    Datagram,
    SeqPacket,
}

/// Socket address
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SocketAddress {
    /// TCP address
    Tcp(SocketAddr),
    /// Unix socket path
    Unix(PathBuf),
    /// UDP address
    Udp(SocketAddr),
    /// VSOCK address
    Vsock { cid: u32, port: u32 },
}