#[cfg(target_os = "linux")]
use nix::unistd::{fork, ForkResult, getuid, getgid, setuid, setgid, geteuid, getegid, User, Group};
#[cfg(target_os = "linux")]
use nix::sys::stat::{fchmod, Mode};
#[cfg(target_os = "linux")]
use nix::fcntl::{open, OFlag};
#[cfg(target_os = "linux")]
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use std::fs::File;
use std::path::Path;
use thiserror::Error;
use tracing::{debug, info, warn};

#[derive(Error, Debug)]
pub enum PrivsepError {
    #[cfg(target_os = "linux")]
    #[error("Fork failed: {0}")]
    Fork(#[from] nix::errno::Errno),
    #[cfg(target_os = "linux")]
    #[error("Setuid failed: {0}")]
    Setuid(#[from] nix::errno::Errno),
    #[cfg(target_os = "linux")]
    #[error("Setgid failed: {0}")]
    Setgid(#[from] nix::errno::Errno),
    #[error("User not found: {0}")]
    UserNotFound(String),
    #[error("Group not found: {0}")]
    GroupNotFound(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Not running as root")]
    NotRoot,
    #[error("Not supported on this platform")]
    Unsupported,
}

pub type Result<T> = std::result::Result<T, PrivsepError>;

/// Cross-platform fork result
#[cfg(target_os = "linux")]
pub type ForkResult = nix::unistd::ForkResult;

#[cfg(not(target_os = "linux"))]
#[derive(Debug)]
pub enum ForkResult {
    Parent { child: u32 },
    Child,
}

pub struct Privsep {
    pub privileged: bool,
    pub root_uid: u32,
    pub root_gid: u32,
    pub dhcp_uid: u32,
    pub dhcp_gid: u32,
    #[cfg(target_os = "linux")]
    pub control_socket: Option<RawFd>,
}

impl Privsep {
    pub fn new() -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            let root_uid = getuid().as_raw();
            let root_gid = getgid().as_raw();
            
            // Check if we're running as root
            let privileged = geteuid().is_root();
            
            // Look up dhcp user/group
            let (dhcp_uid, dhcp_gid) = if privileged {
                Self::lookup_dhcp_user()?
            } else {
                (root_uid, root_gid)
            };
            
            Ok(Self {
                privileged,
                root_uid,
                root_gid,
                dhcp_uid,
                dhcp_gid,
                control_socket: None,
            })
        }
        
        #[cfg(not(target_os = "linux"))]
        {
            // On non-Linux platforms, we don't have privilege separation
            Ok(Self {
                privileged: false,
                root_uid: 0,
                root_gid: 0,
                dhcp_uid: 0,
                dhcp_gid: 0,
                #[cfg(target_os = "linux")]
                control_socket: None,
            })
        }
    }

    #[cfg(target_os = "linux")]
    fn lookup_dhcp_user() -> Result<(u32, u32)> {
        // Try to find dhcp user
        let user = User::from_name("dhcp")?.ok_or_else(|| PrivsepError::UserNotFound("dhcp".to_string()))?;
        let group = Group::from_name("dhcp")?.ok_or_else(|| PrivsepError::GroupNotFound("dhcp".to_string()))?;
        
        Ok((user.uid.as_raw(), group.gid.as_raw()))
    }

    /// Drop privileges after binding sockets
    pub fn drop_privileges(&mut self) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            if !self.privileged {
                return Ok(());
            }
            
            info!("Dropping privileges to dhcp user");
            
            // Set groups
            let groups = vec![self.dhcp_gid];
            nix::unistd::setgroups(&groups)?;
            
            // Set GID first
            setgid(nix::unistd::Gid::from_raw(self.dhcp_gid))?;
            
            // Then UID
            setuid(nix::unistd::Uid::from_raw(self.dhcp_uid))?;
            
            self.privileged = false;
            
            debug!("Privileges dropped: uid={}, gid={}", geteuid().as_raw(), getegid().as_raw());
            Ok(())
        }
        
        #[cfg(not(target_os = "linux"))]
        {
            // No-op on non-Linux
            Ok(())
        }
    }

    /// Regain privileges temporarily
    pub fn regain_privileges(&mut self) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            if self.privileged {
                return Ok(());
            }
            
            debug!("Regaining privileges");
            
            setuid(nix::unistd::Uid::from_raw(self.root_uid))?;
            setgid(nix::unistd::Gid::from_raw(self.root_gid))?;
            
            self.privileged = true;
            Ok(())
        }
        
        #[cfg(not(target_os = "linux"))]
        {
            Err(PrivsepError::Unsupported)
        }
    }

    /// Create a control socket for privileged operations
    #[cfg(target_os = "linux")]
    pub fn create_control_socket(&mut self, path: &Path) -> Result<()> {
        if self.control_socket.is_some() {
            return Ok(());
        }
        
        // Create Unix domain socket
        use nix::sys::socket::{socket, bind, listen, AddressFamily, SockFlag, SockType, UnixAddr};
        use std::os::unix::ffi::OsStrExt;
        
        let sock = socket(AddressFamily::Unix, SockType::Stream, SockFlag::SOCK_CLOEXEC, None)?;
        
        // Remove old socket if exists
        let _ = std::fs::remove_file(path);
        
        let addr = UnixAddr::new(path)?;
        bind(sock, &addr)?;
        listen(sock, 128)?;
        
        // Set permissions
        let file = unsafe { File::from_raw_fd(sock) };
        fchmod(sock, Mode::S_IRWXU | Mode::S_IRWXG)?;
        
        self.control_socket = Some(sock);
        std::mem::forget(file); // Don't close on drop
        
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn create_control_socket(&mut self, _path: &Path) -> Result<()> {
        Err(PrivsepError::Unsupported)
    }

    /// Fork a privileged child process
    #[cfg(target_os = "linux")]
    pub fn fork_privileged<F>(&self, f: F) -> Result<ForkResult>
    where
        F: FnOnce() -> Result<()> + Send + 'static,
    {
        if !self.privileged {
            return Err(PrivsepError::NotRoot);
        }
        
        match fork()? {
            ForkResult::Parent { child } => Ok(ForkResult::Parent { child }),
            ForkResult::Child => {
                // In child, run the function
                if let Err(e) = f() {
                    eprintln!("Privileged child error: {}", e);
                    std::process::exit(1);
                }
                std::process::exit(0);
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn fork_privileged<F>(&self, _f: F) -> Result<ForkResult>
    where
        F: FnOnce() -> Result<()> + Send + 'static,
    {
        Err(PrivsepError::Unsupported)
    }
}

/// Privileged operations that require root (Linux only)
#[cfg(target_os = "linux")]
pub mod ops {
    use super::*;
    use nix::sys::socket::{setsockopt, sockopt::Broadcast};
    use socket2::{Domain, Protocol, Socket, Type};
    use std::net::SocketAddr;
    use std::os::unix::io::AsRawFd;
    
    /// Create and bind a raw socket (requires root)
    pub fn create_raw_socket(domain: Domain, protocol: Protocol, addr: &SocketAddr) -> Result<Socket> {
        let socket = Socket::new(domain, Type::DGRAM, Some(protocol))?;
        socket.set_reuse_address(true)?;
        
        if domain == Domain::IPV4 {
            socket.set_broadcast(true)?;
        }
        
        socket.bind(addr)?;
        Ok(socket)
    }
    
    /// Set socket options that require privileges
    pub fn set_socket_options(socket: &Socket, domain: Domain) -> Result<()> {
        if domain == Domain::IPV4 {
            setsockopt(socket.as_raw_fd(), Broadcast, &true)?;
        }
        Ok(())
    }
    
    /// Bind to privileged port (< 1024)
    pub fn bind_privileged_port(socket: &Socket, port: u16) -> Result<()> {
        use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};
        
        let addr = if socket.domain() == Domain::IPV4 {
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))
        } else {
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0))
        };
        
        socket.bind(&addr.into())?;
        Ok(())
    }
    
    /// Join multicast group
    pub fn join_multicast(socket: &Socket, multiaddr: &std::net::IpAddr, interface: u32) -> Result<()> {
        use socket2::SockRef;
        let sock_ref = SockRef::from(socket);
        
        match multiaddr {
            std::net::IpAddr::V4(addr) => {
                sock_ref.join_multicast_v4(addr, &std::net::Ipv4Addr::UNSPECIFIED)?;
            }
            std::net::IpAddr::V6(addr) => {
                sock_ref.join_multicast_v6(addr, interface)?;
            }
        }
        Ok(())
    }
    
    /// Set interface up/down
    pub fn set_interface_up(iface: &str, up: bool) -> Result<()> {
        use rtnetlink::{new_connection, Handle};
        use tokio::runtime::Runtime;
        
        let rt = Runtime::new()?;
        rt.block_on(async {
            let (connection, handle, _) = new_connection()?;
            tokio::spawn(connection);
            
            if up {
                handle.link().set(iface).up().execute().await?;
            } else {
                handle.link().set(iface).down().execute().await?;
            }
            
            Ok::<(), rtnetlink::Error>(())
        })?;
        
        Ok(())
    }
    
    /// Add/remove IP address
    pub fn add_ipv4_address(iface: &str, addr: std::net::Ipv4Addr, prefix_len: u8) -> Result<()> {
        use rtnetlink::{new_connection, Handle};
        use tokio::runtime::Runtime;
        
        let rt = Runtime::new()?;
        rt.block_on(async {
            let (connection, handle, _) = new_connection()?;
            tokio::spawn(connection);
            handle.addr().add(iface, addr, prefix_len).execute().await?;
            Ok::<(), rtnetlink::Error>(())
        })?;
        
        Ok(())
    }
    
    pub fn remove_ipv4_address(iface: &str, addr: std::net::Ipv4Addr, prefix_len: u8) -> Result<()> {
        use rtnetlink::{new_connection, Handle};
        use tokio::runtime::Runtime;
        
        let rt = Runtime::new()?;
        rt.block_on(async {
            let (connection, handle, _) = new_connection()?;
            tokio::spawn(connection);
            handle.addr().del(iface, addr, prefix_len).execute().await?;
            Ok::<(), rtnetlink::Error>(())
        })?;
        
        Ok(())
    }
    
    /// Add/remove routes
    pub fn add_ipv4_route(iface: &str, dest: std::net::Ipv4Addr, prefix_len: u8, gateway: Option<std::net::Ipv4Addr>, metric: u32) -> Result<()> {
        use rtnetlink::{new_connection, Handle};
        use tokio::runtime::Runtime;
        
        let rt = Runtime::new()?;
        rt.block_on(async {
            let (connection, handle, _) = new_connection()?;
            tokio::spawn(connection);
            
            let mut req = handle.route().add();
            req = req.v4()
                .destination_prefix(prefix_len)
                .destination(dest)
                .output_interface(iface)
                .metric(metric);
            
            if let Some(gw) = gateway {
                req = req.gateway(gw);
            }
            
            req.execute().await?;
            Ok::<(), rtnetlink::Error>(())
        })?;
        
        Ok(())
    }
    
    pub fn remove_ipv4_route(iface: &str, dest: std::net::Ipv4Addr, prefix_len: u8, gateway: Option<std::net::Ipv4Addr>) -> Result<()> {
        use rtnetlink::{new_connection, Handle};
        use tokio::runtime::Runtime;
        
        let rt = Runtime::new()?;
        rt.block_on(async {
            let (connection, handle, _) = new_connection()?;
            tokio::spawn(connection);
            
            let mut req = handle.route().del();
            req = req.v4()
                .destination_prefix(prefix_len)
                .destination(dest)
                .output_interface(iface);
            
            if let Some(gw) = gateway {
                req = req.gateway(gw);
            }
            
            req.execute().await?;
            Ok::<(), rtnetlink::Error>(())
        })?;
        
        Ok(())
    }
}

/// Capability-based privilege separation (Linux)
#[cfg(target_os = "linux")]
pub mod caps {
    use nix::sys::capability::{cap_set_proc, CapSet, CapFlag, Capability};
    use thiserror::Error;
    
    #[derive(Error, Debug)]
    pub enum CapError {
        #[error("Failed to set capabilities: {0}")]
        SetCap(#[from] nix::errno::Errno),
    }
    
    pub type Result<T> = std::result::Result<T, CapError>;
    
    /// Required capabilities for dhcpcd
    pub const REQUIRED_CAPS: &[Capability] = &[
        Capability::CAP_NET_RAW,    // Raw sockets for DHCP
        Capability::CAP_NET_ADMIN,  // Interface configuration
        Capability::CAP_NET_BIND_SERVICE, // Bind to ports < 1024
        Capability::CAP_DAC_OVERRIDE,     // File access
    ];
    
    /// Drop all capabilities except required ones
    pub fn drop_capabilities(keep: &[Capability]) -> Result<()> {
        // Get current capabilities
        // Clear all
        cap_set_proc(CapSet::Effective, CapFlag::Clear, &[])?;
        cap_set_proc(CapSet::Permitted, CapFlag::Clear, &[])?;
        cap_set_proc(CapSet::Inheritable, CapFlag::Clear, &[])?;
        
        // Set required capabilities
        for cap in keep {
            cap_set_proc(CapSet::Effective, CapFlag::Set, &[*cap])?;
            cap_set_proc(CapSet::Permitted, CapFlag::Set, &[*cap])?;
            cap_set_proc(CapSet::Inheritable, CapFlag::Set, &[*cap])?;
        }
        
        Ok(())
    }
    
    /// Keep only network capabilities
    pub fn keep_network_caps() -> Result<()> {
        drop_capabilities(&[
            Capability::CAP_NET_RAW,
            Capability::CAP_NET_ADMIN,
            Capability::CAP_NET_BIND_SERVICE,
        ])
    }
}