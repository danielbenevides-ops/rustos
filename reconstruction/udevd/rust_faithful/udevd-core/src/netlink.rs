use tokio::sync::mpsc;
use bytes::BytesMut;
use anyhow::Result;

pub const UEVENT_BUFFER_SIZE: usize = 8192;

#[derive(Debug, Clone)]
pub struct Uevent {
    pub action: String,
    pub syspath: String,
    pub devpath: String,
    pub subsystem: String,
    pub devtype: Option<String>,
    pub seqnum: u64,
    pub major: Option<u32>,
    pub minor: Option<u32>,
    pub properties: ahash::AHashMap<String, String>,
}

impl Uevent {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut action = String::new();
        let mut syspath = String::new();
        let mut devpath = String::new();
        let mut subsystem = String::new();
        let mut devtype = None;
        let mut seqnum = 0u64;
        let mut major = None;
        let mut minor = None;
        let mut properties = ahash::AHashMap::new();

        let parts: Vec<&[u8]> = data.split(|&b| b == 0).filter(|p| !p.is_empty()).collect();
        for part in parts {
            if let Ok(s) = std::str::from_utf8(part) {
                if let Some((key, value)) = s.split_once('=') {
                    match key {
                        "ACTION" => action = value.to_string(),
                        "DEVPATH" => devpath = value.to_string(),
                        "SUBSYSTEM" => subsystem = value.to_string(),
                        "DEVTYPE" => devtype = Some(value.to_string()),
                        "SEQNUM" => seqnum = value.parse().unwrap_or(0),
                        "MAJOR" => major = Some(value.parse().unwrap_or(0)),
                        "MINOR" => minor = Some(value.parse().unwrap_or(0)),
                        _ => {
                            properties.insert(key.to_string(), value.to_string());
                        }
                    }
                }
            }
        }

        syspath = format!("/sys{}", devpath);

        Ok(Self {
            action,
            syspath,
            devpath,
            subsystem,
            devtype,
            seqnum,
            major,
            minor,
            properties,
        })
    }
}

#[cfg(target_os = "linux")]
mod linux_netlink {
    use std::os::unix::io::AsRawFd;
    use nix::sys::socket::{socket, AddressFamily, SockType, SockFlag, SockProtocol, bind};
    use nix::sys::socket::NetlinkAddr;
    use libc::{NETLINK_KOBJECT_UEVENT, sockaddr_nl, getpid};
    use tokio::io::unix::AsyncFd;
    use tokio::sync::mpsc;
    use bytes::BytesMut;
    use anyhow::Result;
    use super::UEVENT_BUFFER_SIZE;

    pub struct NetlinkListener {
        socket: AsyncFd<std::os::unix::net::UnixDatagram>,
        sender: mpsc::Sender<super::Uevent>,
    }

    impl NetlinkListener {
        pub fn new() -> Result<(Self, mpsc::Receiver<super::Uevent>)> {
            let sock = socket(
                AddressFamily::Netlink,
                SockType::Datagram,
                SockFlag::SOCK_CLOEXEC,
                SockProtocol::NetlinkKobjectUevent,
            )?;

            let mut addr: sockaddr_nl = unsafe { std::mem::zeroed() };
            addr.nl_family = libc::AF_NETLINK as u16;
            addr.nl_pid = getpid() as u32;
            addr.nl_groups = 1;

            bind(sock, &NetlinkAddr::new(libc::AF_NETLINK as u16, getpid() as u32, 1))?;

            let std_sock: std::os::unix::net::UnixDatagram = unsafe { std::os::unix::io::FromRawFd::from_raw_fd(sock) };
            let async_sock = AsyncFd::new(std_sock)?;

            let (tx, rx) = mpsc::channel(1024);

            Ok((
                Self {
                    socket: async_sock,
                    sender: tx,
                },
                rx,
            ))
        }

        pub async fn run(mut self) -> Result<()> {
            let mut buf = BytesMut::zeroed(UEVENT_BUFFER_SIZE);
            loop {
                let mut guard = self.socket.readable().await?;
                match guard.try_io(|inner| {
                    inner.get_ref().recv(&mut buf)
                }) {
                    Ok(Ok(n)) => {
                        if n > 0 {
                            let uevent = super::Uevent::parse(&buf[..n])?;
                            if self.sender.send(uevent).await.is_err() {
                                break;
                            }
                        }
                    }
                    Ok(Err(e)) => {
                        tracing::error!("Netlink recv error: {}", e);
                    }
                    Err(_would_block) => {
                        continue;
                    }
                }
            }
            Ok(())
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod stub_netlink {
    use tokio::sync::mpsc;
    use anyhow::Result;
    use super::Uevent;

    pub struct NetlinkListener;

    impl NetlinkListener {
        pub fn new() -> Result<(Self, mpsc::Receiver<Uevent>)> {
            let (tx, rx) = mpsc::channel(1024);
            Ok((Self, rx))
        }

        pub async fn run(self) -> Result<()> {
            // Stub implementation for non-Linux platforms
            tracing::warn!("Netlink listener not available on this platform");
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux_netlink::NetlinkListener;

#[cfg(not(target_os = "linux"))]
pub use stub_netlink::NetlinkListener;