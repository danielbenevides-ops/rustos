//! RustOS UFW - Pure Rust Uncomplicated Firewall implementation
//! UFW-compatible with simple rule syntax

mod rules;
mod config;
mod application;
mod logging;
mod runit;

pub use rules::{UfwRule, RuleAction, RuleDirection, RuleProtocol, RuleInterface};
pub use config::{UfwConfig, DefaultPolicy, LoggingLevel, Ipv6Enabled};
pub use application::{Application, ApplicationProfile};
pub use logging::{LogConfig, LogPrefix};
pub use error::{UfwError, Result};
pub use runit::{UfwRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main UFW service manager
pub struct UfwService {
    config: Arc<RwLock<UfwConfig>>,
    rules: Arc<tokio::sync::RwLock<Vec<UfwRule>>>,
    applications: Arc<tokio::sync::RwLock<Vec<Application>>>,
    nftables: rustos_nftables::NftablesHandle,
}

impl UfwService {
    pub fn new(config: UfwConfig) -> Result<Self> {
        let nftables = rustos_nftables::NftablesHandle::new()?;
        
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            rules: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            applications: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            nftables,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting UFW service");
        
        // Load configuration
        let config = self.config.read().await.clone();
        
        // Apply default policies
        self.apply_default_policies(&config).await?;
        
        // Load application profiles
        self.load_applications().await?;
        
        // Apply user rules
        self.apply_rules().await?;
        
        // Enable logging if configured
        if config.logging != LoggingLevel::Off {
            self.enable_logging(&config).await?;
        }

        info!("UFW service started - status: {}", if config.enabled { "active" } else { "inactive" });
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping UFW service");
        
        // Flush all rules
        self.flush_rules().await?;
        
        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading UFW configuration");
        
        // Flush and re-apply
        self.flush_rules().await?;
        self.start().await?;
        
        Ok(())
    }

    pub async fn add_rule(&self, rule: UfwRule) -> Result<()> {
        let mut rules = self.rules.write().await;
        rules.push(rule);
        self.apply_rules().await
    }

    pub async fn delete_rule(&self, index: usize) -> Result<()> {
        let mut rules = self.rules.write().await;
        if index < rules.len() {
            rules.remove(index);
            self.apply_rules().await
        } else {
            Err(UfwError::InvalidRuleIndex(index))
        }
    }

    pub async fn enable(&self) -> Result<()> {
        let mut config = self.config.write().await;
        config.enabled = true;
        drop(config);
        self.apply_rules().await
    }

    pub async fn disable(&self) -> Result<()> {
        let mut config = self.config.write().await;
        config.enabled = false;
        drop(config);
        self.flush_rules().await
    }

    pub async fn status(&self) -> UfwStatus {
        let config = self.config.read().await;
        let rules = self.rules.read().await;
        
        UfwStatus {
            enabled: config.enabled,
            default_input_policy: config.default_input_policy,
            default_output_policy: config.default_output_policy,
            default_forward_policy: config.default_forward_policy,
            rules: rules.clone(),
            logging: config.logging,
        }
    }

    async fn apply_default_policies(&self, config: &UfwConfig) -> Result<()> {
        // Apply default policies via nftables
        self.nftables.set_default_policy("input", config.default_input_policy.into()).await?;
        self.nftables.set_default_policy("output", config.default_output_policy.into()).await?;
        self.nftables.set_default_policy("forward", config.default_forward_policy.into()).await?;
        Ok(())
    }

    async fn load_applications(&self) -> Result<()> {
        // Load application profiles from /etc/ufw/applications.d/
        let apps = Application::load_profiles().await?;
        *self.applications.write().await = apps;
        Ok(())
    }

    async fn apply_rules(&self) -> Result<()> {
        let config = self.config.read().await;
        if !config.enabled {
            return Ok(());
        }
        
        let rules = self.rules.read().await;
        self.nftables.apply_ufw_rules(&rules).await
    }

    async fn flush_rules(&self) -> Result<()> {
        self.nftables.flush_ufw_rules().await
    }

    async fn enable_logging(&self, config: &UfwConfig) -> Result<()> {
        self.nftables.enable_logging(config.logging.into(), config.log_prefix.clone()).await
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check nftables backend
        if let Err(e) = self.nftables.health_check().await {
            status.add_check("nftables", false, &format!("nftables error: {}", e));
        } else {
            status.add_check("nftables", true, "nftables backend healthy");
        }
        
        // Check if enabled
        let config = self.config.read().await;
        if config.enabled {
            status.add_check("status", true, "UFW active");
        } else {
            status.add_check("status", false, "UFW inactive");
        }

        status
    }
}

/// UFW status for CLI/D-Bus
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UfwStatus {
    pub enabled: bool,
    pub default_input_policy: DefaultPolicy,
    pub default_output_policy: DefaultPolicy,
    pub default_forward_policy: DefaultPolicy,
    pub rules: Vec<UfwRule>,
    pub logging: LoggingLevel,
}

/// Health status for runit supervision
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthStatus {
    pub healthy: bool,
    pub checks: Vec<HealthCheck>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthCheck {
    pub name: String,
    pub healthy: bool,
    pub message: String,
}

impl HealthStatus {
    pub fn healthy() -> Self {
        Self {
            healthy: true,
            checks: Vec::new(),
            timestamp: chrono::Utc::now(),
        }
    }

    pub fn add_check(&mut self, name: &str, healthy: bool, message: &str) {
        self.checks.push(HealthCheck {
            name: name.to_string(),
            healthy,
            message: message.to_string(),
        });
        if !healthy {
            self.healthy = false;
        }
    }
}