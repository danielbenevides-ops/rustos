//! Low-level FFI bindings to libselinux
//!
//! This module provides direct bindings to the libselinux C library.
//! Higher-level safe wrappers are provided in the parent module.

#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]
#![allow(non_snake_case)]
#![allow(dead_code)]
#![allow(improper_ctypes)]

use libc::{c_char, c_int, c_uint, c_ulong, pid_t, size_t};

/// Opaque security context type
pub type security_context_t = *mut c_char;
/// Opaque security ID type
pub type security_id_t = c_int;
/// Access vector type
pub type access_vector_t = c_uint;

/// Security class identifiers
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityClass {
    Process = 1,
    File = 2,
    Dir = 3,
    CharFile = 4,
    BlockFile = 5,
    Socket = 6,
    TcpSocket = 7,
    UdpSocket = 8,
    RawSocket = 9,
    UnixStreamSocket = 10,
    UnixDatagramSocket = 11,
    NetlinkSocket = 12,
    PacketSocket = 13,
    Key = 14,
    Keyring = 15,
    Binder = 16,
    Dbus = 17,
    Capability = 18,
    Capability2 = 19,
    Fd = 20,
    Passwd = 21,
    NetlinkRouteSocket = 22,
    NetlinkFirewallSocket = 23,
    NetlinkTcpdiagSocket = 24,
    NetlinkNflogSocket = 25,
    NetlinkXfrmSocket = 26,
    NetlinkSelinuxSocket = 27,
    NetlinkAuditSocket = 28,
    NetlinkIscsiSocket = 29,
    NetlinkRdmaSocket = 30,
    NetlinkCryptoSocket = 31,
    NetlinkNetfilterSocket = 32,
    NetlinkIp6fwSocket = 33,
    NetlinkDnrtSocket = 34,
    NetlinkKobjectUeventSocket = 35,
    NetlinkGenericSocket = 36,
    NetlinkScsitransportSocket = 37,
    NetlinkEcryptoSocket = 38,
    NetlinkRdmaSocket2 = 39,
    NetlinkDcbSocket = 40,
    NetlinkNshSocket = 41,
    NetlinkMplsSocket = 42,
    NetlinkTcpSackSocket = 43,
    NetlinkSctpSocket = 44,
    NetlinkUdpSocket = 45,
    NetlinkRawSocket = 46,
    NetlinkPacketSocket = 47,
    NetlinkUnixSocket = 48,
    NetlinkBinderSocket = 49,
    NetlinkDbusSocket = 50,
}

/// Access vector permissions (common subset)
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AccessVector: u32 {
        const READ = 0x1;
        const WRITE = 0x2;
        const EXECUTE = 0x4;
        const OPEN = 0x8;
        const CREATE = 0x10;
        const REMOVE = 0x20;
        const RENAME = 0x40;
        const SETATTR = 0x80;
        const GETATTR = 0x100;
        const LINK = 0x200;
        const UNLINK = 0x400;
        const MKDIR = 0x800;
        const RMDIR = 0x1000;
        const SYMLINK = 0x2000;
        const READLINK = 0x4000;
        const MOUNT = 0x8000;
        const UMOUNT = 0x10000;
        const SWAPON = 0x20000;
        const SWAPOFF = 0x40000;
        const LOAD_MODULE = 0x80000;
        const CAPABILITY = 0x100000;
        const CAPABILITY2 = 0x200000;
    }
}

extern "C" {
    /// Check if SELinux is enabled
    pub fn is_selinux_enabled() -> c_int;

    /// Check if SELinux is in enforcing mode
    pub fn security_getenforce() -> c_int;

    /// Set SELinux enforcement mode
    pub fn security_setenforce(value: c_int) -> c_int;

    /// Get current process security context
    pub fn getcon(context: *mut security_context_t) -> c_int;

    /// Get PID security context
    pub fn getpidcon(pid: pid_t, context: *mut security_context_t) -> c_int;

    /// Get file security context
    pub fn getfilecon(path: *const c_char, context: *mut security_context_t) -> c_int;

    /// Set file security context
    pub fn setfilecon(path: *const c_char, context: security_context_t) -> c_int;

    /// Free security context
    pub fn freecon(context: security_context_t);

    /// Compute access vector decision
    pub fn security_compute_av(
        scon: security_context_t,
        tcon: security_context_t,
        tclass: c_uint,
        avd: *mut access_vector_t,
    ) -> c_int;

    /// Compute create context
    pub fn security_compute_create(
        scon: security_context_t,
        tcon: security_context_t,
        tclass: c_uint,
        newcon: *mut security_context_t,
    ) -> c_int;

    /// Compute member context
    pub fn security_compute_member(
        scon: security_context_t,
        tcon: security_context_t,
        tclass: c_uint,
        newcon: *mut security_context_t,
    ) -> c_int;

    /// Compute relabel context
    pub fn security_compute_relabel(
        scon: security_context_t,
        tcon: security_context_t,
        tclass: c_uint,
        newcon: *mut security_context_t,
    ) -> c_int;

    /// Load policy
    pub fn selinux_load_policy(path: *const c_char) -> c_int;

    /// Get policy root
    pub fn selinux_policy_root() -> *const c_char;

    /// Check access
    pub fn selinux_check_access(
        scon: security_context_t,
        tcon: security_context_t,
        tclass: c_uint,
        requested: access_vector_t,
        auditdata: *mut libc::c_void,
    ) -> c_int;

    /// Get initial context
    pub fn get_initial_context(name: *const c_char, context: *mut security_context_t) -> c_int;

    /// Check passwd access
    pub fn check_passwd_access(access: access_vector_t) -> c_int;

    /// Get peer context
    pub fn getpeercon(fd: c_int, context: *mut security_context_t) -> c_int;

    /// Set exec context
    pub fn setexeccon(context: security_context_t) -> c_int;

    /// Get exec context
    pub fn getexeccon(context: *mut security_context_t) -> c_int;

    /// Set fscreate context
    pub fn setfscreatecon(context: security_context_t) -> c_int;

    /// Get fscreate context
    pub fn getfscreatecon(context: *mut security_context_t) -> c_int;

    /// Set keycreate context
    pub fn setkeycreatecon(context: security_context_t) -> c_int;

    /// Get keycreate context
    pub fn getkeycreatecon(context: *mut security_context_t) -> c_int;

    /// Set sockcreate context
    pub fn setsockcreatecon(context: security_context_t) -> c_int;

    /// Get sockcreate context
    pub fn getsockcreatecon(context: *mut security_context_t) -> c_int;

    /// Get context label
    pub fn selinux_get_callback(
        callback: c_int,
    ) -> Option<unsafe extern "C" fn() -> *mut libc::c_void>;

    /// Set context label callback
    pub fn selinux_set_callback(
        callback: c_int,
        func: Option<unsafe extern "C" fn() -> *mut libc::c_void>,
    ) -> c_int;

    /// Translate raw context to readable
    pub fn selinux_trans_to_raw_context(
        context: security_context_t,
        raw: *mut security_context_t,
    ) -> c_int;

    /// Translate raw context to readable
    pub fn selinux_raw_to_trans_context(
        raw: security_context_t,
        trans: *mut security_context_t,
    ) -> c_int;

    /// Get file context path
    pub fn selinux_file_context_path() -> *const c_char;

    /// Get file context homologue path
    pub fn selinux_file_context_homedir_path() -> *const c_char;

    /// Get file context local path
    pub fn selinux_file_context_local_path() -> *const c_char;

    /// Get file context subs path
    pub fn selinux_file_context_subs_path() -> *const c_char;

    /// Get seuser path
    pub fn selinux_seusers_path() -> *const c_char;

    /// Get seuifaces path
    pub fn selinux_seuifaces_path() -> *const c_char;

    /// Get seusers path
    pub fn selinux_seusers_path() -> *const c_char;

    /// Get booleans path
    pub fn selinux_booleans_path() -> *const c_char;

    /// Get booleans subs path
    pub fn selinux_booleans_subs_path() -> *const c_char;

    /// Get users path
    pub fn selinux_users_path() -> *const c_char;

    /// Get users subs path
    pub fn selinux_users_subs_path() -> *const c_char;

    /// Get colors path
    pub fn selinux_colors_path() -> *const c_char;

    /// Get netifcon path
    pub fn selinux_netifcon_path() -> *const c_char;

    /// Get nodecon path
    pub fn selinux_nodecon_path() -> *const c_char;

    /// Get portcon path
    pub fn selinux_portcon_path() -> *const c_char;

    /// Get virtual domain path
    pub fn selinux_virtual_domain_path() -> *const c_char;

    /// Get virtual image path
    pub fn selinux_virtual_image_path() -> *const c_char;

    /// Get xen context path
    pub fn selinux_xen_context_path() -> *const c_char;

    /// Get context path
    pub fn selinux_context_path() -> *const c_char;

    /// Get default context path
    pub fn selinux_default_context_path() -> *const c_char;
}

/// Security class names for debugging
pub const SECURITY_CLASS_NAMES: &[(&str, SecurityClass)] = &[
    ("process", SecurityClass::Process),
    ("file", SecurityClass::File),
    ("dir", SecurityClass::Dir),
    ("char_file", SecurityClass::CharFile),
    ("block_file", SecurityClass::BlockFile),
    ("socket", SecurityClass::Socket),
    ("tcp_socket", SecurityClass::TcpSocket),
    ("udp_socket", SecurityClass::UdpSocket),
    ("raw_socket", SecurityClass::RawSocket),
    ("unix_stream_socket", SecurityClass::UnixStreamSocket),
    ("unix_dgram_socket", SecurityClass::UnixDatagramSocket),
    ("netlink_socket", SecurityClass::NetlinkSocket),
    ("packet_socket", SecurityClass::PacketSocket),
    ("key", SecurityClass::Key),
    ("keyring", SecurityClass::Keyring),
    ("binder", SecurityClass::Binder),
    ("dbus", SecurityClass::Dbus),
    ("capability", SecurityClass::Capability),
    ("capability2", SecurityClass::Capability2),
    ("fd", SecurityClass::Fd),
    ("passwd", SecurityClass::Passwd),
];

/// Lookup security class by name
pub fn security_class_from_name(name: &str) -> Option<SecurityClass> {
    SECURITY_CLASS_NAMES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}

/// Lookup security class name
pub fn security_class_name(class: SecurityClass) -> Option<&'static str> {
    SECURITY_CLASS_NAMES
        .iter()
        .find(|(_, c)| *c == class)
        .map(|(n, _)| *n)
}