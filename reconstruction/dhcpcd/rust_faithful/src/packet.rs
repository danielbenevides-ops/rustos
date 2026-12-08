use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::io::Read;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PacketError {
    #[error("Invalid packet: {0}")]
    Invalid(String),
    #[error("Buffer too small: need {need}, have {have}")]
    BufferTooSmall { need: usize, have: usize },
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, PacketError>;

/// DHCPv4 message types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Dhcpv4MessageType {
    Discover = 1,
    Offer = 2,
    Request = 3,
    Decline = 4,
    Ack = 5,
    Nak = 6,
    Release = 7,
    Inform = 8,
}

impl TryFrom<u8> for Dhcpv4MessageType {
    type Error = PacketError;
    fn try_from(v: u8) -> Result<Self> {
        match v {
            1 => Ok(Self::Discover),
            2 => Ok(Self::Offer),
            3 => Ok(Self::Request),
            4 => Ok(Self::Decline),
            5 => Ok(Self::Ack),
            6 => Ok(Self::Nak),
            7 => Ok(Self::Release),
            8 => Ok(Self::Inform),
            _ => Err(PacketError::Invalid(format!("Unknown DHCPv4 message type: {}", v))),
        }
    }
}

/// DHCPv6 message types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Dhcpv6MessageType {
    Solicit = 1,
    Advertise = 2,
    Request = 3,
    Confirm = 4,
    Renew = 5,
    Rebind = 6,
    Reply = 7,
    Release = 8,
    Decline = 9,
    Reconfigure = 10,
    InformationRequest = 11,
    RelayForward = 12,
    RelayReply = 13,
}

impl TryFrom<u8> for Dhcpv6MessageType {
    type Error = PacketError;
    fn try_from(v: u8) -> Result<Self> {
        match v {
            1 => Ok(Self::Solicit),
            2 => Ok(Self::Advertise),
            3 => Ok(Self::Request),
            4 => Ok(Self::Confirm),
            5 => Ok(Self::Renew),
            6 => Ok(Self::Rebind),
            7 => Ok(Self::Reply),
            8 => Ok(Self::Release),
            9 => Ok(Self::Decline),
            10 => Ok(Self::Reconfigure),
            11 => Ok(Self::InformationRequest),
            12 => Ok(Self::RelayForward),
            13 => Ok(Self::RelayReply),
            _ => Err(PacketError::Invalid(format!("Unknown DHCPv6 message type: {}", v))),
        }
    }
}

/// DHCPv4 option
#[derive(Debug, Clone)]
pub struct DhcpOption {
    code: u8,
    data: Vec<u8>,
}

impl DhcpOption {
    pub fn new(code: u8, data: Vec<u8>) -> Self {
        Self { code, data }
    }
    
    pub fn get_code(&self) -> u8 {
        self.code
    }
    
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }
}

/// DHCPv6 option
#[derive(Debug, Clone)]
pub struct Dhcpv6Option {
    code: u16,
    data: Vec<u8>,
}

impl Dhcpv6Option {
    pub fn new(code: u16, data: Vec<u8>) -> Self {
        Self { code, data }
    }
    
    pub fn get_code(&self) -> u16 {
        self.code
    }
    
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }
}

/// DHCPv4 packet structure
#[derive(Debug, Clone)]
pub struct Dhcpv4Packet {
    pub op: u8,
    pub htype: u8,
    pub hlen: u8,
    pub hops: u8,
    pub xid: u32,
    pub secs: u16,
    pub flags: u16,
    pub ciaddr: Ipv4Addr,
    pub yiaddr: Ipv4Addr,
    pub siaddr: Ipv4Addr,
    pub giaddr: Ipv4Addr,
    pub chaddr: [u8; 16],
    pub sname: [u8; 64],
    pub file: [u8; 128],
    pub magic_cookie: [u8; 4],
    pub options: Vec<DhcpOption>,
}

impl Dhcpv4Packet {
    pub const MIN_SIZE: usize = 240;
    pub const MAGIC_COOKIE: [u8; 4] = [99, 130, 83, 99];
    pub const SERVER_PORT: u16 = 67;
    pub const CLIENT_PORT: u16 = 68;

    pub fn new_request(mac: [u8; 6], xid: u32) -> Self {
        let mut chaddr = [0u8; 16];
        chaddr[..6].copy_from_slice(&mac);
        
        Self {
            op: 1, // BOOTREQUEST
            htype: 1, // Ethernet
            hlen: 6,
            hops: 0,
            xid,
            secs: 0,
            flags: 0x8000, // Broadcast flag
            ciaddr: Ipv4Addr::UNSPECIFIED,
            yiaddr: Ipv4Addr::UNSPECIFIED,
            siaddr: Ipv4Addr::UNSPECIFIED,
            giaddr: Ipv4Addr::UNSPECIFIED,
            chaddr,
            sname: [0; 64],
            file: [0; 128],
            magic_cookie: Self::MAGIC_COOKIE,
            options: Vec::new(),
        }
    }

    pub fn parse(buf: &[u8]) -> Result<Self> {
        if buf.len() < Self::MIN_SIZE {
            return Err(PacketError::BufferTooSmall { need: Self::MIN_SIZE, have: buf.len() });
        }

        let mut cursor = std::io::Cursor::new(buf);
        use byteorder::{BigEndian, ReadBytesExt};

        let op = cursor.read_u8()?;
        let htype = cursor.read_u8()?;
        let hlen = cursor.read_u8()?;
        let hops = cursor.read_u8()?;
        let xid = cursor.read_u32::<BigEndian>()?;
        let secs = cursor.read_u16::<BigEndian>()?;
        let flags = cursor.read_u16::<BigEndian>()?;
        let ciaddr = Ipv4Addr::from(cursor.read_u32::<BigEndian>()?);
        let yiaddr = Ipv4Addr::from(cursor.read_u32::<BigEndian>()?);
        let siaddr = Ipv4Addr::from(cursor.read_u32::<BigEndian>()?);
        let giaddr = Ipv4Addr::from(cursor.read_u32::<BigEndian>()?);
        
        let mut chaddr = [0u8; 16];
        cursor.read_exact(&mut chaddr)?;
        let mut sname = [0u8; 64];
        cursor.read_exact(&mut sname)?;
        let mut file = [0u8; 128];
        cursor.read_exact(&mut file)?;
        let mut magic_cookie = [0u8; 4];
        cursor.read_exact(&mut magic_cookie)?;

        if magic_cookie != Self::MAGIC_COOKIE {
            return Err(PacketError::Invalid("Invalid magic cookie".to_string()));
        }

        // Parse options
        let mut options = Vec::new();
        let pos = cursor.position() as usize;
        let remaining = cursor.into_inner();
        let mut opt_cursor = std::io::Cursor::new(&remaining[pos..]);
        
        loop {
            if opt_cursor.position() as usize >= remaining.len() - pos {
                break;
            }
            let code = opt_cursor.read_u8()?;
            if code == 255 { // End option
                break;
            }
            if code == 0 { // Pad option
                continue;
            }
            let len = opt_cursor.read_u8()? as usize;
            let mut data = vec![0u8; len];
            opt_cursor.read_exact(&mut data)?;
            options.push(DhcpOption::new(code, data));
        }

        Ok(Self {
            op, htype, hlen, hops, xid, secs, flags,
            ciaddr, yiaddr, siaddr, giaddr,
            chaddr, sname, file, magic_cookie, options,
        })
    }

    pub fn build(&self) -> Bytes {
        let mut buf = BytesMut::with_capacity(512);
        buf.put_u8(self.op);
        buf.put_u8(self.htype);
        buf.put_u8(self.hlen);
        buf.put_u8(self.hops);
        buf.put_u32(self.xid);
        buf.put_u16(self.secs);
        buf.put_u16(self.flags);
        buf.put_u32(u32::from(self.ciaddr));
        buf.put_u32(u32::from(self.yiaddr));
        buf.put_u32(u32::from(self.siaddr));
        buf.put_u32(u32::from(self.giaddr));
        buf.put_slice(&self.chaddr);
        buf.put_slice(&self.sname);
        buf.put_slice(&self.file);
        buf.put_slice(&self.magic_cookie);
        
        for opt in &self.options {
            buf.put_u8(opt.get_code());
            buf.put_u8(opt.get_data().len() as u8);
            buf.put_slice(opt.get_data());
        }
        buf.put_u8(255); // End option
        
        buf.freeze()
    }

    pub fn get_message_type(&self) -> Option<Dhcpv4MessageType> {
        for opt in &self.options {
            if opt.get_code() == 53 {
                let data = opt.get_data();
                if !data.is_empty() {
                    return Dhcpv4MessageType::try_from(data[0]).ok();
                }
            }
        }
        None
    }

    pub fn get_option(&self, code: u8) -> Option<&DhcpOption> {
        self.options.iter().find(|o| o.get_code() == code)
    }

    pub fn get_server_id(&self) -> Option<Ipv4Addr> {
        self.get_option(54).and_then(|o| {
            let data = o.get_data();
            if data.len() == 4 {
                Some(Ipv4Addr::from(<[u8; 4]>::try_from(&data[..4]).ok()?))
            } else {
                None
            }
        })
    }

    pub fn get_lease_time(&self) -> Option<u32> {
        self.get_option(51).and_then(|o| {
            let data = o.get_data();
            if data.len() == 4 {
                Some(u32::from_be_bytes(<[u8; 4]>::try_from(&data[..4]).ok()?))
            } else {
                None
            }
        })
    }

    pub fn get_subnet_mask(&self) -> Option<Ipv4Addr> {
        self.get_option(1).and_then(|o| {
            let data = o.get_data();
            if data.len() == 4 {
                Some(Ipv4Addr::from(<[u8; 4]>::try_from(&data[..4]).ok()?))
            } else {
                None
            }
        })
    }

    pub fn get_routers(&self) -> Vec<Ipv4Addr> {
        self.get_option(3).map(|o| {
            let data = o.get_data();
            data.chunks_exact(4)
                .filter_map(|c| <[u8; 4]>::try_from(c).ok().map(Ipv4Addr::from))
                .collect()
        }).unwrap_or_default()
    }

    pub fn get_dns_servers(&self) -> Vec<Ipv4Addr> {
        self.get_option(6).map(|o| {
            let data = o.get_data();
            data.chunks_exact(4)
                .filter_map(|c| <[u8; 4]>::try_from(c).ok().map(Ipv4Addr::from))
                .collect()
        }).unwrap_or_default()
    }

    pub fn get_hostname(&self) -> Option<String> {
        self.get_option(12).and_then(|o| String::from_utf8(o.get_data().to_vec()).ok())
    }

    pub fn get_domain_name(&self) -> Option<String> {
        self.get_option(15).and_then(|o| String::from_utf8(o.get_data().to_vec()).ok())
    }

    pub fn get_mtu(&self) -> Option<u16> {
        self.get_option(26).and_then(|o| {
            let data = o.get_data();
            if data.len() == 2 {
                Some(u16::from_be_bytes([data[0], data[1]]))
            } else {
                None
            }
        })
    }

    pub fn set_message_type(&mut self, msg_type: Dhcpv4MessageType) {
        self.options.retain(|o| o.get_code() != 53);
        self.options.push(DhcpOption::new(53, vec![msg_type as u8]));
    }

    pub fn add_option(&mut self, code: u8, data: Vec<u8>) {
        self.options.retain(|o| o.get_code() != code);
        self.options.push(DhcpOption::new(code, data));
    }

    pub fn add_client_id(&mut self, client_id: &[u8]) {
        let mut data = vec![1]; // Hardware type: Ethernet
        data.extend_from_slice(client_id);
        self.add_option(61, data);
    }
}

/// DHCPv6 packet structure
#[derive(Debug, Clone)]
pub struct Dhcpv6Packet {
    pub msg_type: Dhcpv6MessageType,
    pub transaction_id: [u8; 3],
    pub options: Vec<Dhcpv6Option>,
}

impl Dhcpv6Packet {
    pub const SERVER_PORT: u16 = 547;
    pub const CLIENT_PORT: u16 = 546;
    pub const ALL_SERVERS: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 0x1234);
    pub const ALL_RELAY_AGENTS: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 0x1235);

    pub fn new(msg_type: Dhcpv6MessageType, transaction_id: [u8; 3]) -> Self {
        Self {
            msg_type,
            transaction_id,
            options: Vec::new(),
        }
    }

    pub fn parse(buf: &[u8]) -> Result<Self> {
        if buf.len() < 4 {
            return Err(PacketError::BufferTooSmall { need: 4, have: buf.len() });
        }

        let msg_type = Dhcpv6MessageType::try_from(buf[0])?;
        let transaction_id = [buf[1], buf[2], buf[3]];
        
        let mut options = Vec::new();
        let mut cursor = std::io::Cursor::new(&buf[4..]);
        use byteorder::{BigEndian, ReadBytesExt};

        while cursor.position() < cursor.get_ref().len() as u64 - 1 {
            let code = cursor.read_u16::<BigEndian>()?;
            let len = cursor.read_u16::<BigEndian>()? as usize;
            let mut data = vec![0u8; len];
            cursor.read_exact(&mut data)?;
            options.push(Dhcpv6Option::new(code, data));
        }

        Ok(Self {
            msg_type,
            transaction_id,
            options,
        })
    }

    pub fn build(&self) -> Bytes {
        let mut buf = BytesMut::new();
        buf.put_u8(self.msg_type as u8);
        buf.put_slice(&self.transaction_id);
        
        for opt in &self.options {
            buf.put_u16(opt.get_code());
            buf.put_u16(opt.get_data().len() as u16);
            buf.put_slice(opt.get_data());
        }
        
        buf.freeze()
    }

    pub fn get_option(&self, code: u16) -> Option<&Dhcpv6Option> {
        self.options.iter().find(|o| o.get_code() == code)
    }

    pub fn get_client_id(&self) -> Option<Vec<u8>> {
        self.get_option(1).map(|o| o.get_data().to_vec())
    }

    pub fn get_server_id(&self) -> Option<Vec<u8>> {
        self.get_option(2).map(|o| o.get_data().to_vec())
    }

    pub fn get_ia_na(&self) -> Option<&Dhcpv6Option> {
        self.get_option(3)
    }

    pub fn get_ia_ta(&self) -> Option<&Dhcpv6Option> {
        self.get_option(4)
    }

    pub fn get_ia_pd(&self) -> Option<&Dhcpv6Option> {
        self.get_option(25)
    }

    pub fn get_option_request(&self) -> Option<Vec<u16>> {
        self.get_option(6).map(|o| {
            let data = o.get_data();
            data.chunks_exact(2)
                .filter_map(|c| <[u8; 2]>::try_from(c).ok().map(u16::from_be_bytes))
                .collect()
        })
    }

    pub fn get_preference(&self) -> Option<u8> {
        self.get_option(7).and_then(|o| {
            let data = o.get_data();
            if !data.is_empty() { Some(data[0]) } else { None }
        })
    }

    pub fn get_elapsed_time(&self) -> Option<u16> {
        self.get_option(8).and_then(|o| {
            let data = o.get_data();
            if data.len() == 2 {
                Some(u16::from_be_bytes([data[0], data[1]]))
            } else {
                None
            }
        })
    }

    pub fn get_status_code(&self) -> Option<u16> {
        self.get_option(13).and_then(|o| {
            let data = o.get_data();
            if data.len() >= 2 {
                Some(u16::from_be_bytes([data[0], data[1]]))
            } else {
                None
            }
        })
    }

    pub fn get_dns_servers(&self) -> Vec<Ipv6Addr> {
        self.get_option(23).map(|o| {
            let data = o.get_data();
            data.chunks_exact(16)
                .filter_map(|c| <[u8; 16]>::try_from(c).ok().map(Ipv6Addr::from))
                .collect()
        }).unwrap_or_default()
    }

    pub fn get_domain_search(&self) -> Vec<String> {
        self.get_option(24).map(|o| {
            let data = o.get_data();
            let mut result = Vec::new();
            let mut pos = 0;
            while pos < data.len() {
                let len = data[pos] as usize;
                pos += 1;
                if pos + len <= data.len() {
                    if let Ok(s) = String::from_utf8(data[pos..pos+len].to_vec()) {
                        result.push(s);
                    }
                }
                pos += len;
            }
            result
        }).unwrap_or_default()
    }

    pub fn add_option(&mut self, code: u16, data: Vec<u8>) {
        self.options.retain(|o| o.get_code() != code);
        self.options.push(Dhcpv6Option::new(code, data));
    }

    pub fn add_client_id(&mut self, duid: &[u8]) {
        self.add_option(1, duid.to_vec());
    }

    pub fn add_server_id(&mut self, duid: &[u8]) {
        self.add_option(2, duid.to_vec());
    }

    pub fn add_elapsed_time(&mut self, elapsed: u16) {
        self.add_option(8, elapsed.to_be_bytes().to_vec());
    }

    pub fn add_option_request(&mut self, options: &[u16]) {
        let mut data = Vec::new();
        for opt in options {
            data.extend_from_slice(&opt.to_be_bytes());
        }
        self.add_option(6, data);
    }

    pub fn add_ia_na(&mut self, iaid: u32, t1: u32, t2: u32) {
        let mut data = Vec::new();
        data.extend_from_slice(&iaid.to_be_bytes());
        data.extend_from_slice(&t1.to_be_bytes());
        data.extend_from_slice(&t2.to_be_bytes());
        self.add_option(3, data);
    }
}

/// Build socket address for DHCPv4
pub fn dhcpv4_server_addr() -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, Dhcpv4Packet::SERVER_PORT))
}

pub fn dhcpv4_client_addr() -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, Dhcpv4Packet::CLIENT_PORT))
}

/// Build socket address for DHCPv6
pub fn dhcpv6_server_addr() -> SocketAddr {
    SocketAddr::V6(SocketAddrV6::new(Dhcpv6Packet::ALL_SERVERS, Dhcpv6Packet::SERVER_PORT, 0, 0))
}

pub fn dhcpv6_client_addr() -> SocketAddr {
    SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, Dhcpv6Packet::CLIENT_PORT, 0, 0))
}