//! DNS over HTTPS (DoH) client

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode};
use hickory_proto::rr::{Name, Record, RecordType};
use hickory_proto::serialize::binary::BinEncodable;
use reqwest::{Client, ClientBuilder, Method};
use tokio::sync::RwLock;
use crate::{Error, Result};
use crate::config::{DoHConfig, DoHServerConfig, DoHMethod, ServerConfig, ServerProtocol};

/// DoH client
pub struct DoHClient {
    http_client: Client,
    servers: Arc<RwLock<HashMap<String, DoHServer>>>,
    default_server: String,
    bootstrap_dns: Vec<IpAddr>,
}

#[derive(Debug, Clone)]
struct DoHServer {
    config: DoHServerConfig,
    resolved_ips: Vec<IpAddr>,
    last_resolved: Option<std::time::Instant>,
}

impl DoHClient {
    pub fn new(config: ServerConfig) -> Result<Self> {
        // This is a simplified constructor - in reality would use DoHConfig
        let http_client = ClientBuilder::new()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| Error::DoH(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            http_client,
            servers: Arc::new(RwLock::new(HashMap::new())),
            default_server: String::new(),
            bootstrap_dns: Vec::new(),
        })
    }

    pub fn from_config(config: &DoHConfig) -> Result<Self> {
        let http_client = ClientBuilder::new()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| Error::DoH(format!("Failed to create HTTP client: {}", e)))?;

        let mut servers = HashMap::new();
        for server in &config.servers {
            let doh_server = DoHServer {
                config: server.clone(),
                resolved_ips: server.ip_addresses.clone(),
                last_resolved: None,
            };
            servers.insert(server.name.clone(), doh_server);
        }

        Ok(Self {
            http_client,
            servers: Arc::new(RwLock::new(servers)),
            default_server: config.default_server.clone().unwrap_or_default(),
            bootstrap_dns: config.bootstrap_dns.clone(),
        })
    }

    /// Resolve a domain name via DoH
    pub async fn resolve(&self, name: &Name, record_type: RecordType) -> Result<Vec<Record>> {
        let server_name = self.get_best_server().await?;
        let server = self.servers.read().await.get(&server_name)
            .ok_or(Error::DoH("Server not found".into()))?;

        // Create DNS query
        let mut query = Message::new();
        query.set_message_type(MessageType::Query);
        query.set_op_code(OpCode::Query);
        query.set_recursion_desired(true);
        query.add_query(hickory_client::op::LowerQuery::new(name.clone(), recordType, hickory_proto::rr::DNSClass::IN));

        // Send via DoH
        let response = self.send_doh(&server.config, &query).await?;

        // Check response
        if response.response_code() != ResponseCode::NoError {
            return Err(Error::ServerFailed(format!("DoH server returned {:?}", response.response_code())));
        }

        Ok(response.answers().to_vec())
    }

    async fn send_doh(&self, server: &DoHServerConfig, query: &Message) -> Result<Message> {
        let query_bytes = query.to_vec().map_err(|e| Error::DoH(e.to_string()))?;

        let request = match server.method {
            DoHMethod::Get => {
                let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&query_bytes);
                let url = format!("{}?dns={}", server.url, encoded);
                self.http_client.get(&url)
                    .header("Accept", "application/dns-message")
            }
            DoHMethod::Post => {
                self.http_client.post(&server.url)
                    .header("Content-Type", "application/dns-message")
                    .header("Accept", "application/dns-message")
                    .body(query_bytes)
            }
            DoHMethod::Json => {
                // JSON format for DoH
                let json = serde_json::json!({
                    "name": query.queries().first().map(|q| q.name().to_string()),
                    "type": query.queries().first().map(|q| q.query_type() as u16),
                });
                self.http_client.post(&server.url)
                    .header("Content-Type", "application/dns-json")
                    .header("Accept", "application/dns-json")
                    .json(&json)
            }
        };

        let response = request
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| Error::DoH(format!("HTTP request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::DoH(format!("HTTP error: {}", response.status())));
        }

        let body = response.bytes().await.map_err(|e| Error::DoH(e.to_string()))?;

        // Parse response based on content type
        let content_type = response.headers().get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");

        let message = if content_type.contains("dns-message") {
            Message::from_vec(&body).map_err(|e| Error::DoH(e.to_string()))?
        } else if content_type.contains("dns-json") {
            // Parse JSON response and convert to Message
            self.parse_json_response(&body)?
        } else {
            // Try binary first
            Message::from_vec(&body).map_err(|e| Error::DoH(e.to_string()))?
        };

        Ok(message)
    }

    fn parse_json_response(&self, body: &[u8]) -> Result<Message> {
        // Parse JSON format response
        let json: serde_json::Value = serde_json::from_slice(body).map_err(|e| Error::DoH(e.to_string()))?;
        
        // Convert JSON to Message
        // This is a simplified implementation
        let mut msg = Message::new();
        msg.set_message_type(MessageType::Response);
        msg.set_response_code(ResponseCode::NoError);
        
        // Would need full JSON parsing here
        // For now, return empty message
        Ok(msg)
    }

    /// Get the best available server
    async fn get_best_server(&self) -> Result<String> {
        let servers = self.servers.read().await;
        
        // Try default server first
        if !self.default_server.is_empty() && servers.contains_key(&self.default_server) {
            return Ok(self.default_server.clone());
        }

        // Return first available
        servers.keys().next().cloned().ok_or(Error::DoH("No DoH servers configured".into()))
    }

    /// Resolve server IP addresses using bootstrap DNS
    async fn resolve_server_ips(&self, server: &mut DoHServer) -> Result<()> {
        if server.last_resolved.is_some() {
            return Ok(());
        }

        // Resolve using system DNS or bootstrap
        // For now, just use configured IPs
        server.last_resolved = Some(std::time::Instant::now());
        Ok(())
    }
}

impl RecordType {
    /// Convert to u16 for JSON
    pub fn to_u16(&self) -> u16 {
        use hickory_proto::rr::RecordType::*;
        match self {
            A => 1,
            NS => 2,
            MD => 3,
            MF => 4,
            CNAME => 5,
            SOA => 6,
            MB => 7,
            MG => 8,
            MR => 9,
            NULL => 10,
            WKS => 11,
            PTR => 12,
            HINFO => 13,
            MINFO => 14,
            MX => 15,
            TXT => 16,
            RP => 17,
            AFSDB => 18,
            X25 => 19,
            ISDN => 20,
            RT => 21,
            NSAP => 22,
            NSAPPTR => 23,
            SIG => 24,
            KEY => 25,
            PX => 26,
            GPOS => 27,
            AAAA => 28,
            LOC => 29,
            NXT => 30,
            EID => 31,
            NIMLOC => 32,
            SRV => 33,
            ATMA => 34,
            NAPTR => 35,
            KX => 36,
            CERT => 37,
            A6 => 38,
            DNAME => 39,
            SINK => 40,
            OPT => 41,
            APL => 42,
            DS => 43,
            SSHFP => 44,
            IPSECKEY => 45,
            RRSIG => 46,
            NSEC => 47,
            DNSKEY => 48,
            DHCID => 49,
            NSEC3 => 50,
            NSEC3PARAM => 51,
            TLSA => 52,
            SMIMEA => 53,
            HIP => 55,
            NINFO => 56,
            RKEY => 57,
            TALINK => 58,
            CDS => 59,
            CDNSKEY => 60,
            OPENPGPKEY => 61,
            CSYNC => 62,
            ZONEMD => 63,
            SVCB => 64,
            HTTPS => 65,
            SPF => 99,
            UINFO => 100,
            UID => 101,
            GID => 102,
            UNSPEC => 103,
            NID => 104,
            L32 => 105,
            L64 => 106,
            LP => 107,
            EUI48 => 108,
            EUI64 => 109,
            TKEY => 249,
            TSIG => 250,
            IXFR => 251,
            AXFR => 252,
            MAILB => 253,
            MAILA => 254,
            ANY => 255,
            URI => 256,
            CAA => 257,
            AVC => 258,
            DOA => 259,
            AMTRELAY => 260,
            TA => 32768,
            DLV => 32769,
        }
    }
}

// Helper function to get RecordType from u16
fn record_type_from_u16(value: u16) -> RecordType {
    use hickory_proto::rr::RecordType::*;
    match value {
        1 => A,
        2 => NS,
        3 => MD,
        4 => MF,
        5 => CNAME,
        6 => SOA,
        7 => MB,
        8 => MG,
        9 => MR,
        10 => NULL,
        11 => WKS,
        12 => PTR,
        13 => HINFO,
        14 => MINFO,
        15 => MX,
        16 => TXT,
        17 => RP,
        18 => AFSDB,
        19 => X25,
        20 => ISDN,
        21 => RT,
        22 => NSAP,
        23 => NSAPPTR,
        24 => SIG,
        25 => KEY,
        26 => PX,
        27 => GPOS,
        28 => AAAA,
        29 => LOC,
        30 => NXT,
        31 => EID,
        32 => NIMLOC,
        33 => SRV,
        34 => ATMA,
        35 => NAPTR,
        36 => KX,
        37 => CERT,
        38 => A6,
        39 => DNAME,
        40 => SINK,
        41 => OPT,
        42 => APL,
        43 => DS,
        44 => SSHFP,
        45 => IPSECKEY,
        46 => RRSIG,
        47 => NSEC,
        48 => DNSKEY,
        49 => DHCID,
        50 => NSEC3,
        51 => NSEC3PARAM,
        52 => TLSA,
        53 => SMIMEA,
        55 => HIP,
        56 => NINFO,
        57 => RKEY,
        58 => TALINK,
        59 => CDS,
        60 => CDNSKEY,
        61 => OPENPGPKEY,
        62 => CSYNC,
        63 => ZONEMD,
        64 => SVCB,
        65 => HTTPS,
        99 => SPF,
        100 => UINFO,
        101 => UID,
        102 => GID,
        103 => UNSPEC,
        104 => NID,
        105 => L32,
        106 => L64,
        107 => LP,
        108 => EUI48,
        109 => EUI64,
        249 => TKEY,
        250 => TSIG,
        251 => IXFR,
        252 => AXFR,
        253 => MAILB,
        254 => MAILA,
        255 => ANY,
        256 => URI,
        257 => CAA,
        258 => AVC,
        259 => DOA,
        260 => AMTRELAY,
        32768 => TA,
        32769 => DLV,
        _ => ANY,
    }
}