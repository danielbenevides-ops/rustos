//! LLMNR (Link-Local Multicast Name Resolution) responder and querier

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode};
use hickory_proto::rr::{Name, Record, RecordType, RData, rdata::A, rdata::AAAA, rdata::PTR};
use hickory_proto::serialize::binary::BinEncodable;
use hickory_proto::rr::DNSClass;
use tokio::net::UdpSocket as TokioUdpSocket;
use crate::{Error, Result};
use crate::config::LlmnrConfig;

/// LLMNR multicast addresses
const LLMNR_IPV4_ADDR: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 252);
const LLMNR_IPV6_ADDR: Ipv6Addr = Ipv6Addr::new(0xFF02, 0, 0, 0, 0, 0, 0, 0xFC);
const LLMNR_PORT: u16 = 5355;

/// LLMNR responder
pub struct LlmnrResponder {
    config: LlmnrConfig,
    hostname: String,
    records: Arc<RwLock<HashMap<Name, Vec<Record>>>>,
    socket_v4: Option<Arc<TokioUdpSocket>>,
    socket_v6: Option<Arc<TokioUdpSocket>>,
    running: Arc<RwLock<bool>>,
}

impl LlmnrResponder {
    pub fn new(config: LlmnrConfig, hostname: String) -> Result<Self> {
        Ok(Self {
            config,
            hostname,
            records: Arc::new(RwLock::new(HashMap::new())),
            socket_v4: None,
            socket_v6: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Start the LLMNR responder
    pub async fn start(&mut self) -> Result<()> {
        if *self.running.read().unwrap() {
            return Ok(());
        }

        // Create IPv4 socket
        let socket_v4 = TokioUdpSocket::bind("0.0.0.0:5355").await
            .map_err(|e| Error::Llmnr(format!("Failed to bind IPv4 socket: {}", e)))?;
        
        socket_v4.join_multicast_v4(LLMNR_IPV4_ADDR, Ipv4Addr::UNSPECIFIED)
            .map_err(|e| Error::Llmnr(format!("Failed to join IPv4 multicast: {}", e)))?;
        socket_v4.set_multicast_loop_v4(true).ok();
        socket_v4.set_multicast_ttl_v4(255).ok();

        self.socket_v4 = Some(Arc::new(socket_v4));

        // Create IPv6 socket
        let socket_v6 = TokioUdpSocket::bind("[::]:5355").await
            .map_err(|e| Error::Llmnr(format!("Failed to bind IPv6 socket: {}", e)))?;
        
        socket_v6.join_multicast_v6(&LLMNR_IPV6_ADDR, 0)
            .map_err(|e| Error::Llmnr(format!("Failed to join IPv6 multicast: {}", e)))?;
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

    /// Stop the LLMNR responder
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
                                log::debug!("LLMNR query error: {}", e);
                            }
                        }
                        Err(e) => {
                            if *running.read().unwrap() {
                                log::warn!("LLMNR IPv4 recv error: {}", e);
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
                                log::debug!("LLMNR query error: {}", e);
                            }
                        }
                        Err(e) => {
                            if *running.read().unwrap() {
                                log::warn!("LLMNR IPv6 recv error: {}", e);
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
        let query = Message::from_vec(data).map_err(|e| Error::Llmnr(e.to_string()))?;

        if query.message_type() != MessageType::Query {
            return Ok(());
        }

        // LLMNR only responds to queries for single-label names
        for question in query.queries() {
            let name = question.name();
            let labels = name.iter().count();
            if labels > 1 {
                // LLMNR only for single-label names
                continue;
            }
        }

        let mut response = Message::new();
        response.set_message_type(MessageType::Response);
        response.set_op_code(OpCode::Query);
        response.set_authoritative(true);
        response.set_recursion_available(false);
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
            } else if name.to_string() == hostname {
                // Respond to hostname queries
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

        // Send response (unicast to querier)
        let response_bytes = response.to_vec().map_err(|e| Error::Llmnr(e.to_string()))?;
        socket.send_to(&response_bytes, src).await
            .map_err(|e| Error::Llmnr(format!("Failed to send response: {}", e)))?;

        Ok(())
    }

    fn get_local_ipv4() -> Option<Ipv4Addr> {
        for iface in netif::get_if_addrs().ok()? {
            if let IpAddr::V4(ip) = iface.addr {
                if !ip.is_loopback() && !ip.is_link_local() {
                    return Some(ip);
                }
            }
        }
        None
    }

    fn get_local_ipv6() -> Option<Ipv6Addr> {
        for iface in netif::get_if_addrs().ok()? {
            if let IpAddr::V6(ip) = iface.addr {
                if !ip.is_loopback() && !ip.is_link_local() {
                    return Some(ip);
                }
            }
        }
        None
    }

    /// Add default records for hostname
    async fn add_default_records(&self) -> Result<()> {
        let mut records = self.records.write().unwrap();
        
        let name = Name::from_str(&self.hostname)?;

        // A record
        if let Some(ip) = Self::get_local_ipv4() {
            let mut record = Record::new();
            record.set_name(name.clone());
            record.set_record_type(RecordType::A);
            record.set_dns_class(DNSClass::IN);
            record.set_ttl(120);
            record.set_data(Some(RData::A(A::new(ip.octets()))));
            records.entry(name.clone()).or_default().push(record);
        }

        // AAAA record
        if let Some(ip) = Self::get_local_ipv6() {
            let mut record = Record::new();
            record.set_name(name.clone());
            record.set_record_type(RecordType::AAAA);
            record.set_dns_class(DNSClass::IN);
            record.set_ttl(120);
            record.set_data(Some(RData::AAAA(AAAA::new(ip.segments()))));
            records.entry(name.clone()).or_default().push(record);
        }

        // PTR record for reverse lookup
        if let Some(ip) = Self::get_local_ipv4() {
            let ptr_name = Name::from_str(&format!("{}.{}.{}.{}.in-addr.arpa.", 
                ip.octets()[3], ip.octets()[2], ip.octets()[1], ip.octets()[0]))?;
            
            let mut record = Record::new();
            record.set_name(ptr_name);
            record.set_record_type(RecordType::PTR);
            record.set_dns_class(DNSClass::IN);
            record.set_ttl(120);
            record.set_data(Some(RData::PTR(PTR(name.clone()))));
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
}

/// LLMNR querier
pub struct LlmnrQuerier {
    socket_v4: Option<Arc<TokioUdpSocket>>,
    socket_v6: Option<Arc<TokioUdpSocket>>,
    pending: Arc<RwLock<HashMap<u16, tokio::sync::oneshot::Sender<Vec<Record>>>>>,
}

impl LlmnrQuerier {
    pub fn new() -> Result<Self> {
        Ok(Self {
            socket_v4: None,
            socket_v6: None,
            pending: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        let socket_v4 = TokioUdpSocket::bind("0.0.0.0:0").await
            .map_err(|e| Error::Llmnr(format!("Failed to bind IPv4: {}", e)))?;
        socket_v4.join_multicast_v4(LLMNR_IPV4_ADDR, Ipv4Addr::UNSPECIFIED)?;
        self.socket_v4 = Some(Arc::new(socket_v4));

        let socket_v6 = TokioUdpSocket::bind("[::]:0").await
            .map_err(|e| Error::Llmnr(format!("Failed to bind IPv6: {}", e)))?;
        socket_v6.join_multicast_v6(&LLMNR_IPV6_ADDR, 0)?;
        self.socket_v6 = Some(Arc::new(socket_v6));

        Ok(())
    }

    pub async fn resolve(&self, name: &Name, record_type: RecordType) -> Result<Vec<Record>> {
        // LLMNR only for single-label names
        if name.iter().count() > 1 {
            return Err(Error::Llmnr("LLMNR only supports single-label names".into()));
        }

        let mut msg = Message::new();
        msg.set_message_type(MessageType::Query);
        msg.set_op_code(OpCode::Query);
        msg.set_recursion_desired(true);
        msg.add_query(hickory_client::op::LowerQuery::new(name.clone(), recordType, DNSClass::IN));

        let query_bytes = msg.to_vec().map_err(|e| Error::Llmnr(e.to_string()))?;
        let query_id = msg.id();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.write().unwrap().insert(query_id, tx);

        // Send to multicast
        if let Some(socket) = &self.socket_v4 {
            let dest = SocketAddr::new(IpAddr::V4(LLMNR_IPV4_ADDR), LLMNR_PORT);
            socket.send_to(&query_bytes, dest).await
                .map_err(|e| Error::Llmnr(format!("Failed to send query: {}", e)))?;
        }

        match tokio::time::timeout(Duration::from_secs(5), rx).await {
            Ok(Ok(records)) => Ok(records),
            Ok(Err(_)) => Err(Error::Llmnr("Channel closed".into())),
            Err(_) => Err(Error::Llmnr("Query timeout".into())),
        }
    }
}