//! Activation protocol

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use runit_core::{Error, Result};

/// Activation protocol message
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivationMessage {
    /// Message type
    pub msg_type: ActivationMessageType,
    /// Service name
    pub service: String,
    /// Socket name
    pub socket: String,
    /// File descriptors (sent via SCM_RIGHTS)
    #[serde(skip)]
    pub fds: Vec<i32>,
    /// Additional data
    pub data: HashMap<String, serde_json::Value>,
}

/// Message types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ActivationMessageType {
    /// Request activation
    Activate = 1,
    /// Activation successful
    Activated = 2,
    /// Activation failed
    Failed = 3,
    /// Heartbeat
    Heartbeat = 4,
    /// Shutdown
    Shutdown = 5,
}

/// Activation protocol handler
pub struct ActivationProtocol {
    service_name: String,
}

impl ActivationProtocol {
    /// Create a new protocol handler
    pub fn new(service_name: String) -> Self {
        Self { service_name }
    }

    /// Encode a message
    pub fn encode(&self, msg: &ActivationMessage) -> Result<Vec<u8>> {
        serde_json::to_vec(msg)
            .map_err(|e| Error::Other(format!("Failed to encode message: {}", e)))
    }

    /// Decode a message
    pub fn decode(&self, data: &[u8]) -> Result<ActivationMessage> {
        serde_json::from_slice(data)
            .map_err(|e| Error::Other(format!("Failed to decode message: {}", e)))
    }

    /// Create activation request
    pub fn activation_request(&self, socket: String) -> ActivationMessage {
        ActivationMessage {
            msg_type: ActivationMessageType::Activate,
            service: self.service_name.clone(),
            socket,
            fds: Vec::new(),
            data: HashMap::new(),
        }
    }

    /// Create activation success response
    pub fn activation_success(&self, socket: String, pid: u32) -> ActivationMessage {
        let mut data = HashMap::new();
        data.insert("pid".to_string(), serde_json::json!(pid));
        
        ActivationMessage {
            msg_type: ActivationMessageType::Activated,
            service: self.service_name.clone(),
            socket,
            fds: Vec::new(),
            data,
        }
    }

    /// Create activation failure response
    pub fn activation_failure(&self, socket: String, error: String) -> ActivationMessage {
        let mut data = HashMap::new();
        data.insert("error".to_string(), serde_json::json!(error));
        
        ActivationMessage {
            msg_type: ActivationMessageType::Failed,
            service: self.service_name.clone(),
            socket,
            fds: Vec::new(),
            data,
        }
    }
}

/// systemd-compatible socket activation protocol
pub mod systemd {
    use super::*;
    use std::os::unix::io::RawFd;

    /// Environment variables for systemd socket activation
    pub const LISTEN_FDS: &str = "LISTEN_FDS";
    pub const LISTEN_PID: &str = "LISTEN_PID";
    pub const LISTEN_FDNAMES: &str = "LISTEN_FDNAMES";

    /// Get inherited file descriptors
    pub fn get_inherited_fds() -> Vec<RawFd> {
        let listen_fds = std::env::var(LISTEN_FDS)
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);

        let listen_pid = std::env::var(LISTEN_PID)
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);

        // Verify we're the intended process
        if listen_pid != 0 && listen_pid != std::process::id() {
            return Vec::new();
        }

        // File descriptors start at 3 (SD_LISTEN_FDS_START)
        (3..3 + listen_fds as RawFd).collect()
    }

    /// Get file descriptor names
    pub fn get_fd_names() -> Vec<String> {
        std::env::var(LISTEN_FDNAMES)
            .ok()
            .map(|v| v.split(':').map(|s| s.to_string()).collect())
            .unwrap_or_default()
    }

    /// Check if running under systemd socket activation
    pub fn is_activated() -> bool {
        std::env::var(LISTEN_FDS).is_ok()
    }
}

/// FD passing utilities
pub mod fd_passing {
    use std::os::unix::io::RawFd;
    use socket2::Socket;
    use nix::sys::socket::{sendmsg, recvmsg, ControlMessage, ControlMessageOwned, MsgFlags};
    use nix::sys::socket::sockaddr::SockaddrLike;
    use std::os::unix::io::AsRawFd;

    /// Send file descriptors over Unix socket
    pub fn send_fds(socket: &Socket, fds: &[RawFd]) -> Result<()> {
        let mut cmsg_space = nix::cmsg_space!([RawFd; 10]);
        let mut iov = [std::io::IoSlice::new(b"ACTIVATE")];
        
        let cmsg = ControlMessage::ScmRights(fds);
        let flags = MsgFlags::empty();
        
        sendmsg(socket.as_raw_fd(), &iov, &[cmsg], flags, None)
            .map_err(|e| Error::Other(format!("Failed to send FDs: {}", e)))?;
        
        Ok(())
    }

    /// Receive file descriptors from Unix socket
    pub fn recv_fds(socket: &Socket, max_fds: usize) -> Result<Vec<RawFd>> {
        let mut buf = [0u8; 1024];
        let mut iov = [std::io::IoSliceMut::new(&mut buf)];
        let mut cmsg_space = nix::cmsg_space!([RawFd; 10]);
        
        let result = recvmsg(socket.as_raw_fd(), &mut iov, Some(&mut cmsg_space), MsgFlags::empty())
            .map_err(|e| Error::Other(format!("Failed to receive FDs: {}", e)))?;

        let mut fds = Vec::new();
        for cmsg in result.cmsgs() {
            if let ControlMessageOwned::ScmRights(received_fds) = cmsg {
                fds.extend(received_fds);
            }
        }

        Ok(fds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_activation_message() {
        let protocol = ActivationProtocol::new("test-service".to_string());
        
        let msg = protocol.activation_request("socket1".to_string());
        assert_eq!(msg.msg_type, ActivationMessageType::Activate);
        assert_eq!(msg.service, "test-service");
        
        let success = protocol.activation_success("socket1".to_string(), 1234);
        assert_eq!(success.msg_type, ActivationMessageType::Activated);
        assert_eq!(success.data.get("pid"), Some(&serde_json::json!(1234)));
        
        let failure = protocol.activation_failure("socket1".to_string(), "error".to_string());
        assert_eq!(failure.msg_type, ActivationMessageType::Failed);
        assert_eq!(failure.data.get("error"), Some(&serde_json::json!("error")));
    }

    #[test]
    fn test_encode_decode() {
        let protocol = ActivationProtocol::new("test".to_string());
        let msg = protocol.activation_request("socket1".to_string());
        
        let encoded = protocol.encode(&msg).unwrap();
        let decoded = protocol.decode(&encoded).unwrap();
        
        assert_eq!(decoded.service, "test");
        assert_eq!(decoded.socket, "socket1");
    }
}