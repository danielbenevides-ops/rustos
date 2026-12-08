//! BuildKit session management - authentication, secrets, SSH forwarding

pub mod auth;
pub mod secrets;
pub mod ssh;
pub mod grpc;

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use uuid::Uuid;
use tracing::{debug, info};

/// Session manager
pub struct SessionManager {
    sessions: Arc<RwLock<HashMap<String, Session>>>,
    auth_providers: Vec<Arc<dyn AuthProvider>>,
    secret_providers: Vec<Arc<dyn SecretProvider>>,
    ssh_providers: Vec<Arc<dyn SshProvider>>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            auth_providers: Vec::new(),
            secret_providers: Vec::new(),
            ssh_providers: Vec::new(),
        }
    }
    
    pub fn add_auth_provider(&mut self, provider: Arc<dyn AuthProvider>) {
        self.auth_providers.push(provider);
    }
    
    pub fn add_secret_provider(&mut self, provider: Arc<dyn SecretProvider>) {
        self.secret_providers.push(provider);
    }
    
    pub fn add_ssh_provider(&mut self, provider: Arc<dyn SshProvider>) {
        self.ssh_providers.push(provider);
    }
    
    pub async fn create_session(&self, id: Option<String>) -> Session {
        let id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let session = Session {
            id: id.clone(),
            auth_configs: HashMap::new(),
            secrets: HashMap::new(),
            ssh_agents: HashMap::new(),
            created_at: chrono::Utc::now(),
        };
        
        self.sessions.write().await.insert(id.clone(), session.clone());
        session
    }
    
    pub async fn get_session(&self, id: &str) -> Option<Session> {
        self.sessions.read().await.get(id).cloned()
    }
    
    pub async fn delete_session(&self, id: &str) {
        self.sessions.write().await.remove(id);
    }
    
    pub async fn get_auth(&self, registry: &str) -> Option<AuthConfig> {
        for provider in &self.auth_providers {
            if let Some(auth) = provider.get_auth(registry).await {
                return Some(auth);
            }
        }
        None
    }
    
    pub async fn get_secret(&self, id: &str) -> Option<Secret> {
        for provider in &self.secret_providers {
            if let Some(secret) = provider.get_secret(id).await {
                return Some(secret);
            }
        }
        None
    }
    
    pub async fn get_ssh_agent(&self, id: &str) -> Option<SshAgent> {
        for provider in &self.ssh_providers {
            if let Some(agent) = provider.get_agent(id).await {
                return Some(agent);
            }
        }
        None
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub auth_configs: HashMap<String, AuthConfig>,
    pub secrets: HashMap<String, Secret>,
    pub ssh_agents: HashMap<String, SshAgent>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Auth provider trait
#[async_trait::async_trait]
pub trait AuthProvider: Send + Sync {
    async fn get_auth(&self, registry: &str) -> Option<AuthConfig>;
}

/// Secret provider trait
#[async_trait::async_trait]
pub trait SecretProvider: Send + Sync {
    async fn get_secret(&self, id: &str) -> Option<Secret>;
}

/// SSH provider trait
#[async_trait::async_trait]
pub trait SshProvider: Send + Sync {
    async fn get_agent(&self, id: &str) -> Option<SshAgent>;
}

/// Auth configuration
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub username: String,
    pub password: String,
    pub identity_token: Option<String>,
    pub registry_token: Option<String>,
}

/// Secret
#[derive(Debug, Clone)]
pub struct Secret {
    pub id: String,
    pub data: Vec<u8>,
    pub filename: Option<String>,
}

/// SSH agent
#[derive(Debug, Clone)]
pub struct SshAgent {
    pub id: String,
    pub socket: String,
    pub identities: Vec<SshIdentity>,
}

#[derive(Debug, Clone)]
pub struct SshIdentity {
    pub public_key: Vec<u8>,
    pub comment: String,
}

/// Built-in providers
pub mod builtin {
    use super::*;
    use std::env;
    
    /// Environment-based auth provider
    pub struct EnvAuthProvider;
    
    #[async_trait::async_trait]
    impl AuthProvider for EnvAuthProvider {
        async fn get_auth(&self, registry: &str) -> Option<AuthConfig> {
            let user_key = format!("DOCKER_AUTH_{}_USER", registry.to_uppercase().replace(['.', ':'], "_"));
            let pass_key = format!("DOCKER_AUTH_{}_PASS", registry.to_uppercase().replace(['.', ':'], "_"));
            
            if let (Ok(user), Ok(pass)) = (env::var(&user_key), env::var(&pass_key)) {
                return Some(AuthConfig {
                    username: user,
                    password: pass,
                    identity_token: None,
                    registry_token: None,
                });
            }
            
            // Check for generic DOCKER_AUTH_CONFIG
            if let Ok(config) = env::var("DOCKER_AUTH_CONFIG") {
                if let Ok(auth) = serde_json::from_str::<AuthConfig>(&config) {
                    return Some(auth);
                }
            }
            
            None
        }
    }
    
    /// File-based secret provider
    pub struct FileSecretProvider {
        pub dir: std::path::PathBuf,
    }
    
    #[async_trait::async_trait]
    impl SecretProvider for FileSecretProvider {
        async fn get_secret(&self, id: &str) -> Option<Secret> {
            let path = self.dir.join(id);
            if path.exists() {
                if let Ok(data) = tokio::fs::read(&path).await {
                    return Some(Secret {
                        id: id.to_string(),
                        data,
                        filename: Some(id.to_string()),
                    });
                }
            }
            None
        }
    }
    
    /// SSH agent provider
    pub struct SystemSshProvider;
    
    #[async_trait::async_trait]
    impl SshProvider for SystemSshProvider {
        async fn get_agent(&self, id: &str) -> Option<SshAgent> {
            if let Ok(socket) = env::var("SSH_AUTH_SOCK") {
                return Some(SshAgent {
                    id: id.to_string(),
                    socket,
                    identities: Vec::new(),
                });
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_session_manager() {
        let manager = SessionManager::new();
        let session = manager.create_session(None).await;
        
        assert!(!session.id.is_empty());
        
        let got = manager.get_session(&session.id).await;
        assert!(got.is_some());
    }
}