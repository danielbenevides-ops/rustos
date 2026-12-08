//! Authentication for registry

use anyhow::Result;
use jsonwebtoken::{encode, decode, Header, Algorithm, Validation, EncodingKey, DecodingKey};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use bcrypt::{hash, verify, DEFAULT_COST};

/// Claims for JWT tokens
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,        // Subject (user)
    pub iss: String,        // Issuer
    pub aud: String,        // Audience (registry)
    pub exp: u64,           // Expiry
    pub iat: u64,           // Issued at
    pub nbf: u64,           // Not before
    pub access: Vec<Access>, // Access permissions
}

/// Access permission
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Access {
    pub r#type: String,     // "repository"
    pub name: String,       // Repository name
    pub actions: Vec<String>, // ["pull", "push", "*"]
}

/// Auth manager
pub struct AuthManager {
    config: AuthConfig,
    users: HashMap<String, User>,
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub enabled: bool,
    pub realm: String,
    pub issuer: String,
    pub jwt_secret: String,
    pub token_expiry: u64,
    pub allow_anonymous: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub username: String,
    pub password_hash: String,
    pub permissions: Vec<Access>,
}

impl AuthManager {
    pub fn new(config: &AuthConfig) -> Result<Self> {
        let encoding_key = EncodingKey::from_secret(config.jwt_secret.as_bytes());
        let decoding_key = DecodingKey::from_secret(config.jwt_secret.as_bytes());
        
        Ok(Self {
            config: config.clone(),
            users: HashMap::new(),
            encoding_key,
            decoding_key,
        })
    }

    /// Add a user
    pub fn add_user(&mut self, username: &str, password: &str, permissions: Vec<Access>) -> Result<()> {
        let password_hash = hash(password, DEFAULT_COST)?;
        let user = User {
            username: username.to_string(),
            password_hash,
            permissions,
        };
        self.users.insert(username.to_string(), user);
        Ok(())
    }

    /// Verify user credentials
    pub fn verify_user(&self, username: &str, password: &str) -> Result<bool> {
        if let Some(user) = self.users.get(username) {
            Ok(verify(password, &user.password_hash)?)
        } else {
            Ok(false)
        }
    }

    /// Generate token for user
    pub fn generate_token(&self, username: &str, audience: &str, permissions: Vec<Access>) -> Result<String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let exp = now + self.config.token_expiry;
        
        let claims = Claims {
            sub: username.to_string(),
            iss: self.config.issuer.clone(),
            aud: audience.to_string(),
            exp,
            iat: now,
            nbf: now,
            access: permissions,
        };
        
        let token = encode(&Header::default(), &claims, &self.encoding_key)?;
        Ok(token)
    }

    /// Validate token
    pub fn validate_token(&self, token: &str, audience: &str) -> Result<Claims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_audience(&[audience]);
        validation.set_issuer(&[&self.config.issuer]);
        
        let token_data = decode::<Claims>(token, &self.decoding_key, &validation)?;
        Ok(token_data.claims)
    }

    /// Check if token has permission for action on repository
    pub fn check_permission(&self, claims: &Claims, repository: &str, action: &str) -> bool {
        for access in &claims.access {
            if access.r#type == "repository" && (access.name == repository || access.name == "*") {
                if access.actions.contains(&action.to_string()) || access.actions.contains(&"*".to_string()) {
                    return true;
                }
            }
        }
        false
    }

    /// Extract token from Authorization header
    pub fn extract_bearer_token(&self, auth_header: &str) -> Option<String> {
        if auth_header.starts_with("Bearer ") {
            Some(auth_header[7..].to_string())
        } else {
            None
        }
    }

    /// Generate WWW-Authenticate header
    pub fn www_authenticate_header(&self, service: &str, scope: &str) -> String {
        format!(
            r#"Bearer realm="{}",service="{}",scope="{}""#,
            self.config.realm, service, scope
        )
    }
}

/// Anonymous access checker
pub fn allow_anonymous(config: &AuthConfig, action: &str) -> bool {
    config.allow_anonymous && (action == "pull" || action == "head")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_manager() {
        let config = AuthConfig {
            enabled: true,
            realm: "test".to_string(),
            issuer: "test".to_string(),
            jwt_secret: "secret".to_string(),
            token_expiry: 3600,
            allow_anonymous: false,
        };
        
        let mut auth = AuthManager::new(&config).unwrap();
        auth.add_user("user", "pass", vec![]).unwrap();
        
        assert!(auth.verify_user("user", "pass").unwrap());
        assert!(!auth.verify_user("user", "wrong").unwrap());
    }

    #[test]
    fn test_token_generation() {
        let config = AuthConfig {
            enabled: true,
            realm: "test".to_string(),
            issuer: "test".to_string(),
            jwt_secret: "secret".to_string(),
            token_expiry: 3600,
            allow_anonymous: false,
        };
        
        let auth = AuthManager::new(&config).unwrap();
        let token = auth.generate_token("user", "registry", vec![]).unwrap();
        
        let claims = auth.validate_token(&token, "registry").unwrap();
        assert_eq!(claims.sub, "user");
    }
}