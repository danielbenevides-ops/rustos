//! mDNS (Multicast DNS) responder and querier

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode};
use hickory_proto::rr::{Name, Record, RecordType, RData, rdata::A, rdata::AAAA, rdata::PTR, rdata::TXT, rdata::SRV};
use hickory_proto::serialize::binary::BinEncodable;
use hickory_proto::rr::DNSClass;
use tokio::net::UdpSocket as TokioUdpSocket;
use crate::{Error, Result};
use crate::config::MdnsConfig;

/// mDNS multicast addresses
const MDNS_IPV4_ADDR: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const MDNS_IPV6_ADDR: Ipv6Addr = Ipv6Addr::new(0xFF02, 0, 0, 0, 0, 0, 0, 0xFB);
const MDNS_PORT: u16 = 5353;

/// mDNS responder
pub struct MdnsResponder {
    config: MdnsConfig,
    hostname: String,
    records: Arc<RwLock<HashMap<Name, Vec<Record>>>>,
    socket_v4: Option<Arc<TokioUdpSocket>>,
    socket_v6: Option<Arc<TokioUdpSocket>>,
    running: Arc<RwLock<bool>>,
}

impl MdnsResponder {
    pub fn new(config: MdnsConfig, hostname: String) -> Result<Self> {
        Ok(Self {
            config,
            hostname,
            records: Arc::new(RwLock::new(HashMap::new())),
            socket_v4: None,
            socket_v6: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Start the mDNS responder
    pub async fn start(&mut self) -> Result<()> {
        if *self.running.read().unwrap() {
            return Ok(());
        }

        // Create IPv4 socket
        let socket_v4 = TokioUdpSocket::bind("0.0.0.0:5353").await
            .map_err(|e| Error::Mdns(format!("Failed to bind IPv4 socket: {}", e)))?;
        
        // Join multicast group
        socket_v4.join_multicast_v4(MDNS_IPV4_ADDR, Ipv4Addr::UNSPECIFIED)
            .map_err(|e| Error::Mdns(format!("Failed to join IPv4 multicast: {}", e)))?;
        socket_v4.set_multicast_loop_v4(true).ok();
        socket_v4.set_multicast_ttl_v4(255).ok();

        self.socket_v4 = Some(Arc::new(socket_v4));

        // Create IPv6 socket
        let socket_v6 = TokioUdpSocket::bind("[::]:5353").await
            .map_err(|e| Error::Mdns(format!("Failed to bind IPv6 socket: {}", e)))?;
        
        socket_v6.join_multicast_v6(&MDNS_IPV6_ADDR, 0)
            .map_err(|e| Error::Mdns(format!("Failed to join IPv6 multicast: {}", e)))?;
        socket_v6.set_multicast_loop_v6(true).ok();
        socket_v6.set_multicast_hops_v6(255).ok();

        self.socket_v6 = Some(Arc::new(socket_v6));

        // Add default records
        self.add_default_records().await?;

        *self.running.write().unwrap() = true;

        // Start listener tasks
        self.start_listeners();

        Ok(())
    }

    /// Stop the mDNS responder
    pub async fn stop(&mut self) -> Result<()> {
        *self.running.write().unwrap() = false;
        self.socket_v4 = None;
        self.socket_v6 = None;
        Ok(())
    }

    fn start_listeners(&self) {
        // IPv4 listener
        if let Some(socket) = &self.socket_v4 {
            let socket = socket.clone();
            let records = self.records.clone();
            let hostname = self.hostname.clone();
            let running = self.running.clone();

            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                while *running.read().unwrap() {
                    match socket.recv_from(&mut buf).await {
                        Ok((len, src)) => {
                            if let Err(e) = Self::handle_query(&socket, &buf[..len], src, &records, &hostname).await {
                                log::debug!("mDNS query error: {}", e);
                            }
                        }
                        Err(e) => {
                            if *running.read().unwrap() {
                                log::warn!("mDNS IPv4 recv error: {}", e);
                            }
                            break;
                        }
                    }
                }
            });
        }

        // IPv6 listener
        if let Some(socket) = &self.socket_v6 {
            let socket = socket.clone();
            let records = self.records.clone();
            let hostname = self.hostname.clone();
            let running = self.running.clone();

            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                while *running.read().unwrap() {
                    match socket.recv_from(&mut buf).await {
                        Ok((len, src)) => {
                            if let Err(e) = Self::handle_query(&socket, &buf[..len], src, &records, &hostname).await {
                                log::debug!("mDNS query error: {}", e);
                            }
                        }
                        Err(e) => {
                            if *running.read().unwrap() {
                                log::warn!("mDNS IPv6 recv error: {}", e);
                            }
                            break;
                        }
                    }
                }
            });
        }
    }

    async fn handle_query(
        socket: &TokioUdpSocket,
        data: &[u8],
        src: SocketAddr,
        records: &Arc<RwLock<HashMap<Name, Vec<Record>>>>,
        hostname: &str,
    ) -> Result<()> {
        let query = Message::from_vec(data).map_err(|e| Error::Mdns(e.to_string()))?;

        if query.message_type() != MessageType::Query {
            return Ok(());
        }

        let mut response = Message::new();
        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_authoritative(true);
        response.set_recursion_available(false);

        // Copy query ID
        response.set_id(query.id());

        for question in query.queries() {
            let name = question.name();
            let qtype = question.query_type();
            let qclass = question.query_class();

            // Check if we have records for this name
            let records_map = records.read().unwrap();
            
            if let Some(answers) = records_map.get(name) {
                for record in answers {
                    if record.record_type() == qtype || qtype == RecordType::ANY {
                        if record.dns_class() == qclass || qclass == DNSClass::ANY {
                            response.add_answer(record.clone());
                        }
                    }
                }
            } else if name.to_string() == format!("{}.local.", hostname) {
                // Respond to hostname.local queries
                match qtype {
                    RecordType::A => {
                        if let Some(ip) = Self::get_local_ipv4() {
                            let mut record = Record::new();
                            record.set_name(name.clone());
                            record.set_record_type(RecordType::A);
                            record.set_dns_class(DNSClass::IN);
                            record.set_ttl(120);
                            record.set_data(Some(RData::A(A::new(ip.octets()))));
                            response.add_answer(record);
                        }
                    }
                    RecordType::AAAA => {
                        if let Some(ip) = Self::get_local_ipv6() {
                            let mut record = Record::new();
                            record.set_name(name.clone());
                            record.set_record_type(RecordType::AAAA);
                            record.set_dns_class(DNSClass::IN);
                            record.set_ttl(120);
                            record.set_data(Some(RData::AAAA(AAAA::new(ip.segments()))));
                            response.add_answer(record);
                        }
                    }
                    RecordType::PTR => {
                        // Reverse lookup
                    }
                    _ => {}
                }
            }
        }

        // Send response
        let response_bytes = response.to_vec().map_err(|e| Error::Mdns(e.to_string()))?;
        
        // Determine destination (multicast for queries with multicast flag, unicast otherwise)
        let dest = if src.port() == MDNS_PORT {
            // Reply to multicast
            if src.ip().is_ipv4() {
                SocketAddr::new(IpAddr::V4(MDNS_IPV4_ADDR), MDNS_PORT)
            } else {
                SocketAddr::new(IpAddr::V6(MDNS_IPV6_ADDR), MDNS_PORT)
            }
        } else {
            src
        };

        socket.send_to(&response_bytes, dest).await
            .map_err(|e| Error::Mdns(format!("Failed to send response: {}", e)))?;

        Ok(())
    }

    fn get_local_ipv4() -> Option<Ipv4Addr> {
        // Get first non-loopback IPv4
        for iface in netif::get_if_addrs().ok()? {
            if let IpAddr::V4(ip) = iface.addr {
                if !ip.is_loopback() {
                    return Some(ip);
                }
            }
        }
        None
    }

    fn get_local_ipv6() -> Option<Ipv6Addr> {
        for iface in netif::get_if_addrs().ok()? {
            if let IpAddr::V6(ip) = iface.addr {
                if !ip.is_loopback() {
                    return Some(ip);
                }
            }
        }
        None
    }

    /// Add default records for hostname
    async fn add_default_records(&self) -> Result<()> {
        let mut records = self.records.write().unwrap();
        
        let local_name = Name::from_str(&format!("{}.local.", self.hostname))?;
        
        // A record
        if self.config.publish_addresses {
            if let Some(ip) = Self::get_local_ipv4() {
                let mut record = Record::new();
                record.set_name(local_name.clone());
                record.set_record_type(RecordType::A);
                record.set_dns_class(DNSClass::IN);
                record.set_ttl(120);
                record.set_data(Some(RData::A(A::new(ip.octets()))));
                records.entry(local_name.clone()).or_default().push(record);
            }
        }

        // AAAA record
        if self.config.publish_addresses {
            if let Some(ip) = Self::get_local_ipv6() {
                let mut record = Record::new();
                record.set_name(local_name.clone());
                record.set_record_type(RecordType::AAAA);
                record.set_dns_class(DNSClass::IN);
                record.set_ttl(120);
                record.set_data(Some(RData::AAAA(AAAA::new(ip.segments()))));
                records.entry(local_name.clone()).or_default().push(record);
            }
        }

        // TXT record (workstation info)
        if self.config.publish_workstation {
            let mut record = Record::new();
            record.set_name(local_name.clone());
            record.set_record_type(RecordType::TXT);
            record.set_dns_class(DNSClass::IN);
            record.set_ttl(120);
            record.set_data(Some(RData::TXT(TXT::new(vec![b"workstation=true".to_vec()]))));
            records.entry(local_name.clone()).or_default().push(record);
        }

        // HINFO record
        if self.config.publish_hinfo {
            let mut record = Record::new();
            record.set_name(local_name.clone());
            record.set_record_type(RecordType::HINFO);
            record.set_dns_class(DNSClass::IN);
            record.set_ttl(120);
            // HINFO would need CPU/OS info
            records.entry(local_name.clone()).or_default().push(record);
        }

        // PTR record for reverse lookup (if we have IP)
        if let Some(ip) = Self::get_local_ipv4() {
            let ptr_name = Name::from_str(&format!("{}.{}.{}.{}.in-addr.arpa.", 
                ip.octets()[3], ip.octets()[2], ip.octets()[1], ip.octets()[0]))?;
            
            let mut record = Record::new();
            record.set_name(ptr_name);
            record.set_record_type(RecordType::PTR);
            record.set_dns_class(DNSClass::IN);
            record.set_ttl(120);
            record.set_data(Some(RData::PTR(PTR(local_name.clone()))));
            records.entry(record.name().clone()).or_default().push(record);
        }

        Ok(())
    }

    /// Add a custom record
    pub fn add_record(&self, record: Record) {
        let mut records = self.records.write().unwrap();
        records.entry(record.name().clone()).or_default().push(record);
    }

    /// Remove a record
    pub fn remove_record(&self, name: &Name, record_type: RecordType) {
        let mut records = self.records.write().unwrap();
        if let Some(vec) = records.get_mut(name) {
            vec.retain(|r| r.record_type() != record_type);
            if vec.is_empty() {
                records.remove(name);
            }
        }
    }

    /// Announce a new record (send unsolicited announcement)
    pub async fn announce(&self, record: Record) -> Result<()> {
        self.add_record(record.clone());
        
        // Send announcement to multicast
        let mut msg = Message::new();
        msg.set_message_type(MessageType::Response);
        msg.set_op_code(OpCode::Query);
        msg.set_authoritative(true);
        msg.add_answer(record);

        let msg_bytes = msg.to_vec().map_err(|e| Error::Mdns(e.to_string()))?;

        if let Some(socket) = &self.socket_v4 {
            let dest = SocketAddr::new(IpAddr::V4(MDNS_IPV4_ADDR), MDNS_PORT);
            socket.send_to(&msg_bytes, dest).await
                .map_err(|e| Error::Mdns(format!("Failed to send announcement: {}", e)))?;
        }

        if let Some(socket) = &self.socket_v6 {
            let dest = SocketAddr::new(IpAddr::V6(MDNS_IPV6_ADDR), MDNS_PORT);
            socket.send_to(&msg_bytes, dest).await
                .map_err(|e| Error::Mdns(format!("Failed to send announcement: {}", e)))?;
        }

        Ok(())
    }

    /// Query for a name
    pub async fn query(&self, name: &Name, record_type: RecordType) -> Result<Vec<Record>> {
        // Send query and wait for responses
        // Simplified implementation
        let mut msg = Message::new();
        msg.set_message_type(MessageType::Query);
        msg.set_op_code(OpCode::Query);
        msg.set_recursion_desired(true);
        msg.add_query(hickory_client::op::LowerQuery::new(name.clone(), recordType, DNSClass::IN));

        let query_bytes = msg.to_vec().map_err(|e| Error::Mdns(e.to_string()))?;

        // Send to multicast
        if let Some(socket) = &self.socket_v4 {
            let dest = SocketAddr::new(IpAddr::V4(MDNS_IPV4_ADDR), MDNS_PORT);
            socket.send_to(&query_bytes, dest).await
                .map_err(|e| Error::Mdns(format!("Failed to send query: {}", e)))?;
        }

        // Wait for responses (would need a listener for responses)
        tokio::time::sleep(Duration::from_millis(500)).await;

        // Check cache for answers
        let records = self.records.read().unwrap();
        Ok(records.get(name).cloned().unwrap_or_default())
    }
}

/// mDNS querier for resolving .local names
pub struct MdnsQuerier {
    socket_v4: Option<Arc<TokioUdpSocket>>,
    socket_v6: Option<Arc<TokioUdpSocket>>,
    pending: Arc<RwLock<HashMap<u16, tokio::sync::oneshot::Sender<Vec<Record>>>>>,
}

impl MdnsQuerier {
    pub fn new() -> Result<Self> {
        Ok(Self {
            socket_v4: None,
            socket_v6: None,
            pending: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        // Create sockets for sending/receiving queries
        let socket_v4 = TokioUdpSocket::bind("0.0.0.0:0").await
            .map_err(|e| Error::Mdns(format!("Failed to bind IPv4: {}", e)))?;
        socket_v4.join_multicast_v4(MDNS_IPV4_ADDR, Ipv4Addr::UNSPECIFIED)?;
        self.socket_v4 = Some(Arc::new(socket_v4));

        let socket_v6 = TokioUdpSocket::bind("[::]:0").await
            .map_err(|e| Error::Mdns(format!("Failed to bind IPv6: {}", e)))?;
        socket_v6.join_multicast_v6(&MDNS_IPV6_ADDR, 0)?;
        self.socket_v6 = Some(Arc::new(socket_v6));

        Ok(())
    }

    pub async fn resolve(&self, name: &Name, record_type: RecordType) -> Result<Vec<Record>> {
        let mut msg = Message::new();
        msg.set_message_type(MessageType::Query);
        msg.set_op_code(OpCode::Query);
        msg.set_recursion_desired(true);
        msg.add_query(hickory_client::op::LowerQuery::new(name.clone(), recordType, DNSClass::IN));

        let query_bytes = msg.to_vec().map_err(|e| Error::Mdns(e.to_string()))?;
        let query_id = msg.id();

        // Create channel for response
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.write().unwrap().insert(query_id, tx);

        // Send query
        if let Some(socket) = &self.socket_v4 {
            let dest = SocketAddr::new(IpAddr::V4(MDNS_IPV4_ADDR), MDNS_PORT);
            socket.send_to(&query_bytes, dest).await
                .map_err(|e| Error::Mdns(format!("Failed to send query: {}", e)))?;
        }

        // Wait for response with timeout
        match tokio::time::timeout(Duration::from_secs(5), rx).await {
            Ok(Ok(records)) => Ok(records),
            Ok(Err(_)) => Err(Error::Mdns("Channel closed".into())),
            Err(_) => Err(Error::Mdns("Query timeout".into())),
        }
    }
}