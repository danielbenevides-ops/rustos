//! Seccomp User Notification
//!
//! Provides support for seccomp user notifications (SECCOMP_RET_USER_NOTIF),
//! allowing a userspace supervisor to handle syscalls on behalf of a sandboxed process.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use thiserror::Error;

/// Seccomp notification errors
#[derive(Error, Debug)]
pub enum NotifyError {
    #[error("Notification not supported (kernel < 5.9)")]
    NotSupported,
    #[error("Failed to create notification fd: {0}")]
    CreateFailed(String),
    #[error("Failed to receive notification: {0}")]
    ReceiveFailed(String),
    #[error("Failed to send response: {0}")]
    ResponseFailed(String),
    #[error("Invalid notification: {0}")]
    InvalidNotification(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Seccomp notification request
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SeccompNotif {
    pub id: u64,
    pub pid: u32,
    pub flags: u32,
    pub data: SeccompNotifData,
}

/// Seccomp notification data
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SeccompNotifData {
    pub nr: i32,
    pub arch: u32,
    pub instruction_pointer: u64,
    pub args: [u64; 6],
}

/// Seccomp notification response
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SeccompNotifResp {
    pub id: u64,
    pub val: i64,
    pub error: i32,
    pub flags: u32,
}

/// Notification sizes
pub const SECCOMP_NOTIF_SIZES: usize = core::mem::size_of::<SeccompNotif>();
pub const SECCOMP_NOTIF_RESP_SIZES: usize = core::mem::size_of::<SeccompNotifResp>();

/// Seccomp notification flags
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SeccompNotifFlags: u32 {
        const CONTINUE = 1 << 0;
        const SIGNAL = 1 << 1;
    }
}

/// Response flags
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SeccompNotifRespFlags: u32 {
        const VALID = 1 << 0;
        const ERROR = 1 << 1;
        const CONTINUE = 1 << 2;
    }
}

/// Seccomp notification handler
pub struct SeccompNotifier {
    fd: i32,
    pid: u32,
}

impl SeccompNotifier {
    /// Create a new notifier for a process
    pub fn new(pid: u32) -> Result<Self, NotifyError> {
        // Use seccomp syscall with SECCOMP_GET_NOTIF_SIZES
        // Then SECCOMP_GET_NOTIF_FD
        Err(NotifyError::CreateFailed("not implemented".to_string()))
    }

    /// Receive a notification
    pub fn recv(&self) -> Result<SeccompNotif, NotifyError> {
        Err(NotifyError::ReceiveFailed("not implemented".to_string()))
    }

    /// Send a response
    pub fn respond(&self, resp: SeccompNotifResp) -> Result<(), NotifyError> {
        Err(NotifyError::ResponseFailed("not implemented".to_string()))
    }

    /// Get file descriptor
    pub fn fd(&self) -> i32 {
        self.fd
    }

    /// Get PID being monitored
    pub fn pid(&self) -> u32 {
        self.pid
    }
}

/// Notification handler trait
pub trait NotificationHandler: Send + Sync {
    /// Handle a syscall notification
    fn handle(&self, notif: &SeccompNotif) -> SeccompNotifResp;
}

/// Simple notification handler that allows/denies based on rules
pub struct RuleBasedHandler {
    rules: BTreeMap<i32, SeccompNotifResp>,
    default: SeccompNotifResp,
}

impl RuleBasedHandler {
    pub fn new(default: SeccompNotifResp) -> Self {
        Self {
            rules: BTreeMap::new(),
            default,
        }
    }

    pub fn allow_syscall(mut self, nr: i32) -> Self {
        self.rules.insert(nr, SeccompNotifResp {
            id: 0,
            val: 0,
            error: 0,
            flags: SeccompNotifRespFlags::VALID.bits(),
        });
        self
    }

    pub fn deny_syscall(mut self, nr: i32, errno: i32) -> Self {
        self.rules.insert(nr, SeccompNotifResp {
            id: 0,
            val: 0,
            error: -errno,
            flags: SeccompNotifRespFlags::VALID.bits() | SeccompNotifRespFlags::ERROR.bits(),
        });
        self
    }

    pub fn custom_response(mut self, nr: i32, resp: SeccompNotifResp) -> Self {
        self.rules.insert(nr, resp);
        self
    }
}

impl NotificationHandler for RuleBasedHandler {
    fn handle(&self, notif: &SeccompNotif) -> SeccompNotifResp {
        let mut resp = self.rules.get(&notif.data.nr).cloned().unwrap_or(self.default);
        resp.id = notif.id;
        resp
    }
}

/// Run a notification loop
pub fn run_notification_loop<H: NotificationHandler>(
    notifier: &SeccompNotifier,
    handler: &H,
) -> Result<(), NotifyError> {
    loop {
        let notif = notifier.recv()?;
        let resp = handler.handle(&notif);
        notifier.respond(resp)?;
    }
}

/// Check if user notifications are supported
pub fn is_supported() -> bool {
    // Check kernel version >= 5.9
    #[cfg(feature = "std")]
    {
        if let Ok(version) = std::fs::read_to_string("/proc/version") {
            if let Some(ver_str) = version.split_whitespace().nth(2) {
                if let Ok(major_minor) = ver_str.split('.').take(2).collect::<Vec<_>>().join(".").parse::<f32>() {
                    return major_minor >= 5.9;
                }
            }
        }
    }
    false
}

/// Get notification sizes
pub fn get_sizes() -> Result<(usize, usize), NotifyError> {
    // Would use seccomp syscall
    Ok((SECCOMP_NOTIF_SIZES, SECCOMP_NOTIF_RESP_SIZES))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_structures() {
        let notif = SeccompNotif {
            id: 1,
            pid: 1234,
            flags: 0,
            data: SeccompNotifData {
                nr: 0,
                arch: libc::AUDIT_ARCH_X86_64,
                instruction_pointer: 0,
                args: [0; 6],
            },
        };
        assert_eq!(notif.id, 1);
        assert_eq!(notif.pid, 1234);
    }

    #[test]
    fn test_response_structures() {
        let resp = SeccompNotifResp {
            id: 1,
            val: 42,
            error: 0,
            flags: SeccompNotifRespFlags::VALID.bits(),
        };
        assert_eq!(resp.id, 1);
        assert_eq!(resp.val, 42);
        assert_eq!(resp.error, 0);
    }

    #[test]
    fn test_rule_based_handler() {
        let handler = RuleBasedHandler::new(SeccompNotifResp {
            id: 0,
            val: 0,
            error: -13,  // EACCES
            flags: SeccompNotifRespFlags::VALID.bits() | SeccompNotifRespFlags::ERROR.bits(),
        })
        .allow_syscall(0)  // read
        .allow_syscall(1)  // write
        .deny_syscall(59, 1);  // execve -> EPERM

        let notif = SeccompNotif {
            id: 1,
            pid: 1234,
            flags: 0,
            data: SeccompNotifData {
                nr: 0,  // read
                arch: libc::AUDIT_ARCH_X86_64,
                instruction_pointer: 0,
                args: [0; 6],
            },
        };

        let resp = handler.handle(&notif);
        assert_eq!(resp.error, 0);
        assert!(resp.flags & SeccompNotifRespFlags::VALID.bits() != 0);

        let notif = SeccompNotif {
            id: 2,
            pid: 1234,
            flags: 0,
            data: SeccompNotifData {
                nr: 59,  // execve
                arch: libc::AUDIT_ARCH_X86_64,
                instruction_pointer: 0,
                args: [0; 6],
            },
        };

        let resp = handler.handle(&notif);
        assert_eq!(resp.error, -1);  // EPERM
        assert!(resp.flags & SeccompNotifRespFlags::ERROR.bits() != 0);
    }
}