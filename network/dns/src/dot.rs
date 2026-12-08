//! DNS over TLS (DoT) client

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode};
use hickory_proto::rr::{Name, Record, RecordType};
use hickory_proto::serialize::binary::BinEncodable;
use rustls::{ClientConfig, RootCertStore, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use crate::{Error, Result};
use crate::config::{DoTConfig, DoTServerConfig, ServerConfig, ServerProtocol};

/// DoT client
pub struct DoTClient {
    tls_config: Arc<ClientConfig>,
    servers: Arc<tokio::sync::RwLock<HashMap<String, DoTServer>>>,
    default_server: String,
    bootstrap_dns: Vec<IpAddr>,
}

#[derive(Debug, Clone)]
struct DoTServer {
    config: DoTServerConfig,
    connection: Option<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>,
    last_used: Option<std::time::Instant>,
}

impl DoTClient {
    pub fn new(config: ServerConfig) -> Result<Self> {
        // Simplified constructor
        let tls_config = Self::create_tls_config(None)?;
        
        Ok(Self {
            tls_config: Arc::new(tls_config),
            servers: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
            default_server: String::new(),
            bootstrap_dns: Vec::new(),
        })
    }

    pub fn from_config(config: &DoTConfig) -> Result<Self> {
        let tls_config = Self::create_tls_config(config.tls_config.as_ref())?;
        
        let mut servers = HashMap::new();
        for server in &config.servers {
            servers.insert(server.name.clone(), DoTServer {
                config: server.clone(),
                connection: None,
                last_used: None,
            });
        }

        Ok(Self {
            tls_config: Arc::new(tls_config),
            servers: Arc::new(tokio::sync::RwLock::new(servers)),
            default_server: config.default_server.clone().unwrap_or_default(),
            bootstrap_dns: config.bootstrap_dns.clone(),
        })
    }

    fn create_tls_config(tls_config: Option<&crate::config::TlsConfig>) -> Result<ClientConfig> {
        let mut root_store = RootCertStore::empty();
        
        // Add webpki roots
        for cert in webpki_roots::TLS_SERVER_ROOTS.iter() {
            root_store.add(cert.clone())?;
        }

        // Add custom CA if provided
        if let Some(tls_cfg) = tls_config {
            if let Some(ca_file) = &tls_cfg.ca_file {
                let ca_cert = std::fs::read(ca_file)?;
                let certs = rustls_pemfile::certs(&mut std::io::Cursor::new(ca_cert))?;
                for cert in certs {
                    root_store.add(cert)?;
                }
            }
        }

        let mut config = ClientConfig::builder()
            .with_safe_defaults()
            .with_root_certificates(root_store)
            .with_no_client_auth();

        // Configure versions
        if let Some(tls_cfg) = tls_config {
            config.max_version = match tls_cfg.max_version {
                crate::config::TlsVersion::Tls12 => rustls::ProtocolVersion::TLSv1_2,
                crate::config::TlsVersion::Tls13 => rustls::ProtocolVersion::TLSv1_3,
            };
            config.min_version = match tls_cfg.min_version {
                crate::config::TlsVersion::Tls12 => rustls::ProtocolVersion::TLSv1_2,
                crate::config::TlsVersion::Tls13 => rustls::ProtocolVersion::TLSv1_3,
            };
        }

        Ok(config)
    }

    /// Resolve a domain name via DoT
    pub async fn resolve(&self, name: &Name, record_type: RecordType) -> Result<Vec<Record>> {
        let server_name = self.get_best_server().await?;
        let mut servers = self.servers.write().await;
        let server = servers.get_mut(&server_name)
            .ok_or(Error::DoT("Server not found".into()))?;

        // Get or create connection
        let stream = self.get_connection(&server.config).await?;
        
        // Create DNS query
        let mut query = Message::new();
        query.set_message_type(MessageType::Query);
        query.set_op_code(OpCode::Query);
        query.set_recursion_desired(true);
        query.add_query(hickory_client::op::LowerQuery::new(name.clone(), recordType, hickory_proto::rr::DNSClass::IN));

        // Send query over TLS
        let response = self.send_dot(stream, &query).await?;

        // Check response
        if response.response_code() != ResponseCode::NoError {
            return Err(Error::ServerFailed(format!("DoT server returned {:?}", response.response_code())));
        }

        Ok(response.answers().to_vec())
    }

    async fn get_connection(&self, config: &DoTServerConfig) -> Result<tokio_rustls::client::TlsStream<tokio::net::TcpStream>> {
        // Connect TCP
        let tcp_stream = TcpStream::connect(config.address).await
            .map_err(|e| Error::DoT(format!("TCP connect failed: {}", e)))?;

        // TLS handshake
        let server_name = config.tls_name.as_ref()
            .map(|n| ServerName::try_from(n.as_str()))
            .transpose()
            .map_err(|e| Error::DoT(format!("Invalid server name: {}", e)))?
            .unwrap_or_else(|| {
                // Use IP as server name
                let ip = config.address.ip();
                ServerName::try_from(ip.to_string().as_str()).unwrap()
            });

        let connector = TlsConnector::from(self.tls_config.clone());
        let tls_stream = connector.connect(server_name, tcp_stream).await
            .map_err(|e| Error::DoT(format!("TLS handshake failed: {}", e)))?;

        Ok(tls_stream)
    }

    async fn send_dot(
        &self,
        mut stream: tokio_rustls::client::TlsStream<tokio::net::TcpStream>,
        query: &Message,
    ) -> Result<Message> {
        // Serialize query
        let query_bytes = query.to_vec().map_err(|e| Error::DoT(e.to_string()))?;
        
        // Write length prefix (2 bytes, big-endian)
        let len = query_bytes.len() as u16;
        stream.write_all(&len.to_be_bytes()).await
            .map_err(|e| Error::DoT(format!("Write length failed: {}", e)))?;
        stream.write_all(&query_bytes).await
            .map_err(|e| Error::DoT(format!("Write query failed: {}", e)))?;
        stream.flush().await
            .map_err(|e| Error::DoT(format!("Flush failed: {}", e)))?;

        // Read response length
        let mut len_bytes = [0u8; 2];
        stream.read_exact(&mut len_bytes).await
            .map_err(|e| Error::DoT(format!("Read length failed: {}", e)))?;
        let resp_len = u16::from_be_bytes(len_bytes) as usize;

        // Read response
        let mut resp_bytes = vec![0u8; resp_len];
        stream.read_exact(&mut resp_bytes).await
            .map_err(|e| Error::DoT(format!("Read response failed: {}", e)))?;

        // Parse response
        Message::from_vec(&resp_bytes).map_err(|e| Error::DoT(e.to_string()))
    }

    /// Get the best available server
    async fn get_best_server(&self) -> Result<String> {
        let servers = self.servers.read().await;
        
        if !self.default_server.is_empty() && servers.contains_key(&self.default_server) {
            return Ok(self.default_server.clone());
        }

        servers.keys().next().cloned().ok_or(Error::DoT("No DoT servers configured".into()))
    }
}