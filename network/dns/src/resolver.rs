//! DNS resolver implementation

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode};
use hickory_proto::rr::{Name, RecordType, Record, RData};
use hickory_proto::serialize::binary::BinEncodable;
use hickory_client::client::{Client, ClientHandle, Signer};
use hickory_client::op::LowerQuery;
use hickory_resolver::config::{ResolverConfig, ResolverOpts, NameServerConfig, Protocol};
use hickory_resolver::TokioAsyncResolver;
use hickory_resolver::name_server::{TokioConnectionProvider, ConnectionProvider};
use hickory_resolver::ResolveError;
use tokio::sync::mpsc;
use crate::{Error, Result};
use crate::config::{ResolverConfig, ServerConfig, ServerProtocol, DoHConfig, DoTConfig, GlobalConfig};
use crate::cache::DnsCache;
use crate::doh::DoHClient;
use crate::dot::DoTClient;

/// Resolve options
#[derive(Debug, Clone, Default)]
pub struct ResolveOptions {
    pub record_type: RecordType,
    pub dnssec_ok: bool,
    pub bypass_cache: bool,
    pub use_tcp: bool,
    pub timeout: Option<Duration>,
}

/// Resolve result
#[derive(Debug, Clone)]
pub struct ResolveResult {
    pub answers: Vec<Record>,
    pub authoritative: bool,
    pub from_cache: bool,
    pub dnssec_secure: bool,
    pub server: Option<SocketAddr>,
    pub rtt: Duration,
}

/// DNS resolver
pub struct DnsResolver {
    config: ResolverConfig,
    global_config: GlobalConfig,
    cache: Arc<DnsCache>,
    udp_clients: HashMap<SocketAddr, ClientHandle>,
    tcp_clients: HashMap<SocketAddr, ClientHandle>,
    doh_client: Option<DoHClient>,
    dot_client: Option<DoTClient>,
    stats: Arc<RwLock<ResolverStats>>,
}

#[derive(Debug, Default, Clone)]
pub struct ResolverStats {
    pub queries: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub errors: u64,
    pub total_rtt: Duration,
}

impl DnsResolver {
    pub fn new(config: ResolverConfig, global_config: GlobalConfig, cache: Arc<DnsCache>) -> Result<Self> {
        let doh_client = if global_config.enable_doh {
            Some(DoHClient::new(config.clone())?)
        } else {
            None
        };

        let dot_client = if global_config.enable_dot {
            Some(DoTClient::new(config.clone())?)
        } else {
            None
        };

        Ok(Self {
            config,
            global_config,
            cache,
            udp_clients: HashMap::new(),
            tcp_clients: HashMap::new(),
            doh_client,
            dot_client,
            stats: Arc::new(RwLock::new(ResolverStats::default())),
        })
    }

    /// Resolve a domain name
    pub async fn resolve(&self, name: &str, options: ResolveOptions) -> Result<ResolveResult> {
        let start = Instant::now();
        let fqdn = self.qualify_name(name)?;

        // Check cache first
        if !options.bypass_cache && self.global_config.enable_cache {
            if let Some(cached) = self.cache.get(&fqdn, options.record_type) {
                if !cached.is_expired() {
                    let mut stats = self.stats.write().unwrap();
                    stats.cache_hits += 1;
                    return Ok(ResolveResult {
                        answers: cached.records,
                        authoritative: false,
                        from_cache: true,
                        dnssec_secure: cached.dnssec_secure,
                        server: cached.server,
                        rtt: start.elapsed(),
                    });
                }
            }
        }

        let mut stats = self.stats.write().unwrap();
        stats.cache_misses += 1;
        stats.queries += 1;

        // Try DoH first if enabled
        if self.global_config.enable_doh && options.record_type != RecordType::PTR {
            if let Some(doh) = &self.doh_client {
                match doh.resolve(&fqdn, options.record_type).await {
                    Ok(records) => {
                        self.cache_response(&fqdn, options.record_type, &records, None, true).await?;
                        stats.total_rtt += start.elapsed();
                        return Ok(ResolveResult {
                            answers: records,
                            authoritative: false,
                            from_cache: false,
                            dnssec_secure: false, // DoH doesn't provide DNSSEC by default
                            server: None,
                            rtt: start.elapsed(),
                        });
                    }
                    Err(e) => {
                        log::debug!("DoH resolution failed: {}", e);
                    }
                }
            }
        }

        // Try DoT
        if self.global_config.enable_dot {
            if let Some(dot) = &self.dot_client {
                match dot.resolve(&fqdn, options.record_type).await {
                    Ok(records) => {
                        self.cache_response(&fqdn, options.record_type, &records, None, true).await?;
                        stats.total_rtt += start.elapsed();
                        return Ok(ResolveResult {
                            answers: records,
                            authoritative: false,
                            from_cache: false,
                            dnssec_secure: false,
                            server: None,
                            rtt: start.elapsed(),
                        });
                    }
                    Err(e) => {
                        log::debug!("DoT resolution failed: {}", e);
                    }
                }
            }
        }

        // Try UDP/TCP servers
        for server in &self.config.servers {
            match self.resolve_with_server(&fqdn, options.record_type, server, options.use_tcp).await {
                Ok(records) => {
                    self.cache_response(&fqdn, options.record_type, &records, Some(server.address), false).await?;
                    stats.total_rtt += start.elapsed();
                    return Ok(ResolveResult {
                        answers: records,
                        authoritative: false,
                        from_cache: false,
                        dnssec_secure: false,
                        server: Some(server.address),
                        rtt: start.elapsed(),
                    });
                }
                Err(e) => {
                    log::debug!("Server {} resolution failed: {}", server.address, e);
                }
            }
        }

        // Try fallback DNS
        for fallback in &self.global_config.fallback_dns {
            let server = ServerConfig {
                address: SocketAddr::new(*fallback, 53),
                protocol: ServerProtocol::Udp,
                tls_name: None,
                doh_path: None,
                bootstrap_dns: false,
                weight: 0,
            };
            match self.resolve_with_server(&fqdn, options.record_type, &server, options.use_tcp).await {
                Ok(records) => {
                    self.cache_response(&fqdn, options.record_type, &records, Some(server.address), false).await?;
                    stats.total_rtt += start.elapsed();
                    return Ok(ResolveResult {
                        answers: records,
                        authoritative: false,
                        from_cache: false,
                        dnssec_secure: false,
                        server: Some(server.address),
                        rtt: start.elapsed(),
                    });
                }
                Err(e) => {
                    log::debug!("Fallback {} resolution failed: {}", fallback, e);
                }
            }
        }

        stats.errors += 1;
        Err(Error::ResolutionFailed(format!("Failed to resolve {}", name)))
    }

    /// Resolve using a specific server
    async fn resolve_with_server(
        &self,
        name: &Name,
        record_type: RecordType,
        server: &ServerConfig,
        use_tcp: bool,
    ) -> Result<Vec<Record>> {
        // Create query
        let mut query = Message::new();
        query.set_message_type(MessageType::Query);
        query.set_op_code(OpCode::Query);
        query.set_recursion_desired(true);
        query.add_query(LowerQuery::new(name.clone(), record_type, hickory_proto::rr::DNSClass::IN));

        // Send query
        let response = if use_tcp || server.protocol == ServerProtocol::Tcp {
            self.send_tcp(server.address, &query).await?
        } else {
            self.send_udp(server.address, &query).await?
        };

        // Check response
        if response.response_code() != ResponseCode::NoError {
            return Err(Error::ServerFailed(format!("Server returned {:?}", response.response_code())));
        }

        // Extract answers
        let answers = response.answers().to_vec();
        Ok(answers)
    }

    /// Send UDP query
    async fn send_udp(&self, server: SocketAddr, query: &Message) -> Result<Message> {
        // Get or create UDP client
        let client = self.get_udp_client(server).await?;
        
        // Send query
        let response = client.send(query.to_vec()?).await?;
        
        // Parse response
        Message::from_vec(&response).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Send TCP query
    async fn send_tcp(&self, server: SocketAddr, query: &Message) -> Result<Message> {
        // Get or create TCP client
        let client = self.get_tcp_client(server).await?;
        
        // Send query
        let response = client.send(query.to_vec()?).await?;
        
        // Parse response
        Message::from_vec(&response).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Get or create UDP client
    async fn get_udp_client(&self, server: SocketAddr) -> Result<Arc<dyn Client>> {
        // Implementation would create/use UDP client
        // Using hickory-resolver's connection provider
        Err(Error::Config("UDP client not implemented".into()))
    }

    /// Get or create TCP client
    async fn get_tcp_client(&self, server: SocketAddr) -> Result<Arc<dyn Client>> {
        Err(Error::Config("TCP client not implemented".into()))
    }

    /// Qualify name with search domains
    fn qualify_name(&self, name: &str) -> Result<Name> {
        let name = name.trim_end_matches('.');
        
        // If ends with dot, it's absolute
        if name.ends_with('.') {
            return Ok(Name::from_str(name)?);
        }

        // Try search domains
        for domain in &self.config.search_domains {
            let fqdn = format!("{}.{}", name, domain.trim_end_matches('.'));
            if let Ok(n) = Name::from_str(&fqdn) {
                return Ok(n);
            }
        }

        // Try as-is
        Name::from_str(name).map_err(|e| Error::Protocol(e.to_string()))
    }

    /// Cache response
    async fn cache_response(
        &self,
        name: &Name,
        record_type: RecordType,
        records: &[Record],
        server: Option<SocketAddr>,
        dnssec_secure: bool,
    ) -> Result<()> {
        if !self.global_config.enable_cache {
            return Ok(());
        }

        // Calculate TTL
        let ttl = records.iter()
            .map(|r| r.ttl())
            .min()
            .unwrap_or(300) as u64;

        self.cache.put(name.clone(), record_type, records.to_vec(), ttl, server, dnssec_secure).await
    }

    /// Get statistics
    pub fn stats(&self) -> ResolverStats {
        self.stats.read().unwrap().clone()
    }

    /// Reverse lookup (PTR)
    pub async fn reverse_lookup(&self, ip: IpAddr) -> Result<ResolveResult> {
        let name = match ip {
            IpAddr::V4(ip) => {
                let octets = ip.octets();
                Name::from_str(&format!("{}.{}.{}.{}.in-addr.arpa", octets[3], octets[2], octets[1], octets[0]))?
            }
            IpAddr::V6(ip) => {
                let mut parts = Vec::new();
                for segment in ip.segments().iter().rev() {
                    let hex = format!("{:04x}", segment);
                    for c in hex.chars().rev() {
                        parts.push(c.to_string());
                    }
                }
                Name::from_str(&format!("{}.ip6.arpa", parts.join(".")))?
            }
        };

        self.resolve(&name.to_string(), ResolveOptions {
            record_type: RecordType::PTR,
            ..Default::default()
        }).await
    }

    /// Flush cache
    pub async fn flush_cache(&self) -> Result<()> {
        self.cache.clear().await
    }
}

/// Simple client trait for sending DNS queries
#[async_trait::async_trait]
trait Client: Send + Sync {
    async fn send(&self, query: Vec<u8>) -> Result<Vec<u8>>;
}