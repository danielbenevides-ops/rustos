//! D-Bus API for DNS resolver (systemd-resolved compatible)

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, RwLock};
use zbus::{dbus_interface, Connection, ConnectionBuilder};
use zvariant::{OwnedValue, Type, Value};
use crate::{Error, Result};
use crate::resolver::{DnsResolver, ResolveOptions, ResolveResult};
use crate::cache::DnsCache;

/// DNS resolver D-Bus service
pub struct DnsResolverDBus {
    resolver: Arc<DnsResolver>,
    cache: Arc<DnsCache>,
    connection: Option<Connection>,
}

impl DnsResolverDBus {
    pub fn new(resolver: Arc<DnsResolver>, cache: Arc<DnsCache>) -> Self {
        Self {
            resolver,
            cache,
            connection: None,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        let connection = ConnectionBuilder::system()?
            .name("org.rustOS.DNS")?
            .serve_at("/org/rustOS/DNS", self.clone())?
            .build()
            .await?;

        self.connection = Some(connection);

        // Request name
        self.connection.as_ref().unwrap().request_name("org.rustOS.DNS").await?;

        log::info!("DNS resolver D-Bus service started");

        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    }

    pub async fn stop(&mut self) -> Result<()> {
        if let Some(conn) = self.connection.take() {
            conn.close().await?;
        }
        Ok(())
    }
}

#[dbus_interface(name = "org.rustOS.DNS")]
impl DnsResolverDBus {
    // Properties
    #[dbus_property]
    async fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    #[dbus_property]
    async fn cache_size(&self) -> u32 {
        self.cache.stats().entries as u32
    }

    #[dbus_property]
    async fn cache_hits(&self) -> u64 {
        self.cache.stats().hits
    }

    #[dbus_property]
    async fn cache_misses(&self) -> u64 {
        self.cache.stats().misses
    }

    // Methods
    async fn resolve(&self, name: &str, record_type: u16) -> Result<Vec<HashMap<String, OwnedValue>>, zbus::fdo::Error> {
        let record_type = hickory_proto::rr::RecordType::from(record_type);
        let options = ResolveOptions {
            record_type,
            ..Default::default()
        };

        let result = self.resolver.resolve(name, options).await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;

        let mut answers = Vec::new();
        for record in result.answers {
            let mut map = HashMap::new();
            map.insert("name".to_string(), OwnedValue::try_from(record.name().to_string()).unwrap());
            map.insert("type".to_string(), OwnedValue::try_from(record.record_type() as u16).unwrap());
            map.insert("class".to_string(), OwnedValue::try_from(record.dns_class() as u16).unwrap());
            map.insert("ttl".to_string(), OwnedValue::try_from(record.ttl()).unwrap());
            
            // Convert rdata to string
            let rdata_str = record.data().map(|d| d.to_string()).unwrap_or_default();
            map.insert("data".to_string(), OwnedValue::try_from(rdata_str).unwrap());
            
            answers.push(map);
        }

        Ok(answers)
    }

    async fn resolve_ptr(&self, address: &str) -> Result<Vec<HashMap<String, OwnedValue>>, zbus::fdo::Error> {
        let ip = address.parse().map_err(|_| zbus::fdo::Error::Failed("Invalid IP address".into()))?;
        let result = self.resolver.reverse_lookup(ip).await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;

        let mut answers = Vec::new();
        for record in result.answers {
            let mut map = HashMap::new();
            map.insert("name".to_string(), OwnedValue::try_from(record.name().to_string()).unwrap());
            map.insert("type".to_string(), OwnedValue::try_from(record.record_type() as u16).unwrap());
            map.insert("class".to_string(), OwnedValue::try_from(record.dns_class() as u16).unwrap());
            map.insert("ttl".to_string(), OwnedValue::try_from(record.ttl()).unwrap());
            
            let rdata_str = record.data().map(|d| d.to_string()).unwrap_or_default();
            map.insert("data".to_string(), OwnedValue::try_from(rdata_str).unwrap());
            
            answers.push(map);
        }

        Ok(answers)
    }

    async fn flush_cache(&self) -> Result<(), zbus::fdo::Error> {
        self.resolver.flush_cache().await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn get_statistics(&self) -> Result<HashMap<String, OwnedValue>, zbus::fdo::Error> {
        let cache_stats = self.cache.stats();
        let resolver_stats = self.resolver.stats();

        let mut map = HashMap::new();
        map.insert("cache_entries".to_string(), OwnedValue::try_from(cache_stats.entries).unwrap());
        map.insert("cache_hits".to_string(), OwnedValue::try_from(cache_stats.hits).unwrap());
        map.insert("cache_misses".to_string(), OwnedValue::try_from(cache_stats.misses).unwrap());
        map.insert("queries".to_string(), OwnedValue::try_from(resolver_stats.queries).unwrap());
        map.insert("errors".to_string(), OwnedValue::try_from(resolver_stats.errors).unwrap());
        
        if resolver_stats.queries > 0 {
            let avg_rtt = resolver_stats.total_rtt / resolver_stats.queries as u32;
            map.insert("avg_rtt_ms".to_string(), OwnedValue::try_from(avg_rtt.as_millis() as u64).unwrap());
        }

        Ok(map)
    }

    async fn set_dns_servers(&self, servers: Vec<String>) -> Result<(), zbus::fdo::Error> {
        // Would update resolver configuration
        Ok(())
    }

    async fn get_dns_servers(&self) -> Result<Vec<String>, zbus::fdo::Error> {
        // Return current DNS servers
        Ok(Vec::new())
    }

    async fn set_domains(&self, domains: Vec<String>) -> Result<(), zbus::fdo::Error> {
        // Would update search domains
        Ok(())
    }

    async fn get_domains(&self) -> Result<Vec<String>, zbus::fdo::Error> {
        Ok(Vec::new())
    }
}

/// Manager D-Bus interface (for per-interface DNS configuration)
pub struct DnsManagerDBus {
    resolver: Arc<DnsResolver>,
    cache: Arc<DnsCache>,
}

#[dbus_interface(name = "org.rustOS.DNS.Manager")]
impl DnsManagerDBus {
    #[dbus_property]
    async fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    async fn get_link_dns(&self, interface: u32) -> Result<Vec<String>, zbus::fdo::Error> {
        // Return DNS servers for interface
        Ok(Vec::new())
    }

    async fn set_link_dns(&self, interface: u32, dns: Vec<String>, domains: Vec<String>) -> Result<(), zbus::fdo::Error> {
        // Set DNS servers for interface
        Ok(())
    }

    async fn revert_link_dns(&self, interface: u32) -> Result<(), zbus::fdo::Error> {
        // Revert to default
        Ok(())
    }

    async fn get_link_domains(&self, interface: u32) -> Result<Vec<String>, zbus::fdo::Error> {
        Ok(Vec::new())
    }

    async fn set_link_domains(&self, interface: u32, domains: Vec<String>) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn get_link_llmnr(&self, interface: u32) -> Result<bool, zbus::fdo::Error> {
        Ok(true)
    }

    async fn set_link_llmnr(&self, interface: u32, enabled: bool) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn get_link_mdns(&self, interface: u32) -> Result<bool, zbus::fdo::Error> {
        Ok(true)
    }

    async fn set_link_mdns(&self, interface: u32, enabled: bool) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn get_link_dnssec(&self, interface: u32) -> Result<String, zbus::fdo::Error> {
        Ok("allow-downgrade".to_string())
    }

    async fn set_link_dnssec(&self, interface: u32, mode: &str) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }

    async fn get_link_dns_over_tls(&self, interface: u32) -> Result<bool, zbus::fdo::Error> {
        Ok(false)
    }

    async fn set_link_dns_over_tls(&self, interface: u32, enabled: bool) -> Result<(), zbus::fdo::Error> {
        Ok(())
    }
}