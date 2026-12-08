//! Netlink communication with nftables kernel subsystem

use std::os::unix::io::AsRawFd;
use std::sync::{Arc, Mutex};
use bytes::{BufMut, BytesMut};
use nix::sys::socket::{socket, AddressFamily, SockFlag, SockType, bind, recvmsg, sendmsg, MsgFlags, ControlMessageOwned, SockaddrLike};
use nix::sys::socket::NetlinkAddr;
use nix::sys::uio::IoVec;
use libc::{c_int, socklen_t, nlmsghdr, NLM_F_REQUEST, NLM_F_ACK, NLM_F_DUMP, NLM_F_CREATE, NLM_F_EXCL, NLM_F_APPEND, NLM_F_ECHO, NLM_F_DUMP_INTR, NLM_F_DUMP_FILTERED, NETLINK_NETFILTER, NFNL_SUBSYS_NFTABLES};
use thiserror::Error;
use tracing::{debug, trace, warn};

/// Netlink message types for nftables
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NfNetlinkMsgType {
    // Table messages
    NewTable = 0,
    GetTable = 1,
    DelTable = 2,

    // Chain messages
    NewChain = 3,
    GetChain = 4,
    DelChain = 5,

    // Rule messages
    NewRule = 6,
    GetRule = 7,
    DelRule = 8,

    // Set messages
    NewSet = 9,
    GetSet = 10,
    DelSet = 11,

    // Set element messages
    NewSetElem = 12,
    GetSetElem = 13,
    DelSetElem = 14,

    // Genid
    GenidGet = 15,

    // Trace
    Trace = 16,

    // Batch
    BatchBegin = 17,
    BatchEnd = 18,
}

/// Netlink attribute types for nftables
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NftAttr {
    Table = 1,
    Chain = 2,
    Rule = 3,
    Set = 4,
    SetElem = 5,
    Genid = 6,
    Expr = 7,
    Obj = 8,
    FlowTable = 9,
}

/// Table attributes
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NftTableAttr {
    Name = 1,
    Family = 2,
    Flags = 3,
    Use = 4,
    Handle = 5,
}

/// Chain attributes
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NftChainAttr {
    Table = 1,
    Handle = 2,
    Name = 3,
    Hooknum = 4,
    Prio = 5,
    Use = 6,
    Type = 7,
    Policy = 8,
    Counter = 9,
}

/// Rule attributes
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NftRuleAttr {
    Table = 1,
    Chain = 2,
    Handle = 3,
    Expr = 4,
    Position = 5,
    Id = 6,
    Counter = 7,
}

/// Expression attributes
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NftExprAttr {
    Name = 1,
    Data = 2,
}

/// Family types
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NftFamily {
    Unspec = 0,
    Ipv4 = 2,
    Ipv6 = 10,
    Inet = 12,
    Arp = 11,
    Bridge = 7,
    Netdev = 13,
}

/// Netlink connection for nftables
pub struct NetlinkConn {
    fd: nix::sys::socket::FileDesc,
    seq: Arc<Mutex<u32>>,
    portid: u32,
}

impl NetlinkConn {
    /// Create a new netlink connection to nftables
    pub fn new() -> crate::Result<Self> {
        let fd = socket(
            AddressFamily::Netlink,
            SockType::Datagram,
            SockFlag::SOCK_CLOEXEC,
            Some(NETLINK_NETFILTER as c_int),
        )?;

        let addr = NetlinkAddr::new(0, 0);
        bind(fd.as_raw_fd(), &addr)?;

        // Get our port ID
        let portid = unsafe {
            let mut addr: libc::sockaddr_nl = std::mem::zeroed();
            let mut len: socklen_t = std::mem::size_of::<libc::sockaddr_nl>() as socklen_t;
            libc::getsockname(fd.as_raw_fd(), &mut addr as *mut _ as *mut _, &mut len);
            addr.nl_pid
        };

        Ok(Self {
            fd,
            seq: Arc::new(Mutex::new(1)),
            portid,
        })
    }

    /// Get the next sequence number
    fn next_seq(&self) -> u32 {
        let mut seq = self.seq.lock().unwrap();
        let s = *seq;
        *seq = seq.wrapping_add(1);
        s
    }

    /// Send a netlink message and receive response
    pub fn send_recv(&self, msg: &mut NlMessage) -> crate::Result<Vec<NlMessage>> {
        msg.header.nlmsg_seq = self.next_seq();
        msg.header.nlmsg_pid = self.portid;

        let buf = msg.serialize();
        trace!("Sending netlink message: {} bytes, type={}, flags=0x{:x}, seq={}",
            buf.len(), msg.header.nlmsg_type, msg.header.nlmsg_flags, msg.header.nlmsg_seq);

        let iov = IoVec::from_slice(&buf);
        sendmsg(self.fd.as_raw_fd(), &[iov], &[], MsgFlags::empty(), None)?;

        self.recv_multi()
    }

    /// Send a message without waiting for response (for batch)
    pub fn send(&self, msg: &mut NlMessage) -> crate::Result<()> {
        msg.header.nlmsg_seq = self.next_seq();
        msg.header.nlmsg_pid = self.portid;

        let buf = msg.serialize();
        let iov = IoVec::from_slice(&buf);
        sendmsg(self.fd.as_raw_fd(), &[iov], &[], MsgFlags::empty(), None)?;
        Ok(())
    }

    /// Receive multiple messages
    fn recv_multi(&self) -> crate::Result<Vec<NlMessage>> {
        let mut msgs = Vec::new();
        loop {
            let msg = self.recv_single()?;
            let done = msg.header.nlmsg_type == libc::NLMSG_DONE;
            let error = msg.header.nlmsg_type == libc::NLMSG_ERROR;
            msgs.push(msg);
            if done || error {
                break;
            }
        }
        Ok(msgs)
    }

    /// Receive a single message
    fn recv_single(&self) -> crate::Result<NlMessage> {
        let mut buf = vec![0u8; 8192];
        let iov = IoVec::from_slice(&mut buf);
        let mut cmsg_space = nix::cmsg_space!([c_int; 1]);
        let (bytes_read, _, _, addr) = recvmsg(
            self.fd.as_raw_fd(),
            &mut [iov],
            Some(&mut cmsg_space),
            MsgFlags::empty(),
        )?;

        if bytes_read < std::mem::size_of::<nlmsghdr>() {
            return Err(crate::Error::InvalidConfig("Message too short".into()));
        }

        let msg = NlMessage::deserialize(&buf[..bytes_read])?;
        trace!("Received netlink message: type={}, flags=0x{:x}, seq={}, len={}",
            msg.header.nlmsg_type, msg.header.nlmsg_flags, msg.header.nlmsg_seq, bytes_read);

        if msg.header.nlmsg_type == libc::NLMSG_ERROR {
            let err = parse_nlmsgerr(&msg.payload)?;
            if err != 0 {
                return Err(nix::Error::from_raw(-err).into());
            }
        }

        Ok(msg)
    }

    /// Get file descriptor for polling
    pub fn as_raw_fd(&self) -> std::os::unix::io::RawFd {
        self.fd.as_raw_fd()
    }
}

/// Netlink message header
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct NlMsgHdr {
    pub nlmsg_len: u32,
    pub nlmsg_type: u16,
    pub nlmsg_flags: u16,
    pub nlmsg_seq: u32,
    pub nlmsg_pid: u32,
}

/// Netlink message
#[derive(Debug, Clone)]
pub struct NlMessage {
    pub header: NlMsgHdr,
    pub payload: Vec<u8>,
}

impl NlMessage {
    /// Create a new nftables message
    pub fn new(family: NftFamily, msg_type: NfNetlinkMsgType, flags: u16) -> Self {
        let mut payload = Vec::new();
        // NFNETLINK header: family, version, res_id
        payload.extend_from_slice(&(family as u32).to_ne_bytes());
        payload.extend_from_slice(&(0u16).to_ne_bytes()); // version
        payload.extend_from_slice(&(0u16).to_ne_bytes()); // res_id

        Self {
            header: NlMsgHdr {
                nlmsg_len: 0, // will be set in serialize
                nlmsg_type: (NFNL_SUBSYS_NFTABLES << 8) | (msg_type as u16),
                nlmsg_flags: NLM_F_REQUEST as u16 | flags,
                nlmsg_seq: 0,
                nlmsg_pid: 0,
            },
            payload,
        }
    }

    /// Add a nested attribute
    pub fn put_attr(&mut self, attr_type: u16, data: &[u8]) {
        let len = (std::mem::size_of::<libc::nlattr>() + data.len()) as u16;
        let padded_len = (len + 3) & !3;
        self.payload.extend_from_slice(&len.to_ne_bytes());
        self.payload.extend_from_slice(&attr_type.to_ne_bytes());
        self.payload.extend_from_slice(data);
        // Padding
        let pad = padded_len as usize - len as usize;
        self.payload.extend(std::iter::repeat(0).take(pad));
    }

    /// Start a nested attribute
    pub fn nest_start(&mut self, attr_type: u16) -> NestedAttr {
        let start = self.payload.len();
        // Reserve space for attribute header
        self.payload.extend_from_slice(&[0u8; 4]); // len + type
        self.payload.extend_from_slice(&attr_type.to_ne_bytes());
        NestedAttr { buffer: self, start }
    }

    /// Serialize the message
    pub fn serialize(&mut self) -> Vec<u8> {
        let total_len = std::mem::size_of::<NlMsgHdr>() + self.payload.len();
        self.header.nlmsg_len = total_len as u32;

        let mut buf = BytesMut::with_capacity(total_len);
        buf.put_slice(&self.header.nlmsg_len.to_ne_bytes());
        buf.put_slice(&self.header.nlmsg_type.to_ne_bytes());
        buf.put_slice(&self.header.nlmsg_flags.to_ne_bytes());
        buf.put_slice(&self.header.nlmsg_seq.to_ne_bytes());
        buf.put_slice(&self.header.nlmsg_pid.to_ne_bytes());
        buf.put_slice(&self.payload);
        buf.to_vec()
    }

    /// Deserialize a message
    pub fn deserialize(data: &[u8]) -> crate::Result<Self> {
        if data.len() < std::mem::size_of::<NlMsgHdr>() {
            return Err(crate::Error::InvalidConfig("Message too short".into()));
        }

        let header = NlMsgHdr {
            nlmsg_len: u32::from_ne_bytes(data[0..4].try_into().unwrap()),
            nlmsg_type: u16::from_ne_bytes(data[4..6].try_into().unwrap()),
            nlmsg_flags: u16::from_ne_bytes(data[6..8].try_into().unwrap()),
            nlmsg_seq: u32::from_ne_bytes(data[8..12].try_into().unwrap()),
            nlmsg_pid: u32::from_ne_bytes(data[12..16].try_into().unwrap()),
        };

        let payload = data[16..].to_vec();
        Ok(Self { header, payload })
    }
}

/// Helper for nested attributes
pub struct NestedAttr<'a> {
    buffer: &'a mut NlMessage,
    start: usize,
}

impl<'a> NestedAttr<'a> {
    /// Finish the nested attribute
    pub fn finish(self) {
        let end = self.buffer.payload.len();
        let len = end - self.start;
        let padded_len = (len + 3) & !3;
        // Write length and type at start position
        self.buffer.payload[self.start..self.start + 2].copy_from_slice(&(padded_len as u16).to_ne_bytes());
        // Type already written
        // Add padding
        let pad = padded_len - len;
        self.buffer.payload.extend(std::iter::repeat(0).take(pad));
    }
}

/// Parse NLMSG_ERROR payload
fn parse_nlmsgerr(payload: &[u8]) -> crate::Result<i32> {
    if payload.len() < std::mem::size_of::<libc::nlmsgerr>() {
        return Err(crate::Error::InvalidConfig("Error message too short".into()));
    }
    // nlmsgerr: int error; struct nlmsghdr msg;
    let error = i32::from_ne_bytes(payload[0..4].try_into().unwrap());
    Ok(error)
}

/// Batch operations for atomic rule updates
pub struct Batch {
    conn: Arc<NetlinkConn>,
    messages: Vec<NlMessage>,
    started: bool,
}

impl Batch {
    /// Create a new batch
    pub fn new(conn: Arc<NetlinkConn>) -> Self {
        Self {
            conn,
            messages: Vec::new(),
            started: false,
        }
    }

    /// Start the batch
    pub fn begin(&mut self) -> crate::Result<()> {
        if self.started {
            return Err(crate::Error::InvalidConfig("Batch already started".into()));
        }
        let mut msg = NlMessage::new(NftFamily::Unspec, NfNetlinkMsgType::BatchBegin, 0);
        self.conn.send(&mut msg)?;
        self.started = true;
        Ok(())
    }

    /// Add a message to the batch
    pub fn add(&mut self, mut msg: NlMessage) -> crate::Result<()> {
        if !self.started {
            return Err(crate::Error::InvalidConfig("Batch not started".into()));
        }
        self.conn.send(&mut msg)?;
        Ok(())
    }

    /// End the batch and execute
    pub fn end(&mut self) -> crate::Result<Vec<NlMessage>> {
        if !self.started {
            return Err(crate::Error::InvalidConfig("Batch not started".into()));
        }
        let mut msg = NlMessage::new(NftFamily::Unspec, NfNetlinkMsgType::BatchEnd, 0);
        self.conn.send(&mut msg)?;
        self.started = false;
        self.conn.recv_multi()
    }
}