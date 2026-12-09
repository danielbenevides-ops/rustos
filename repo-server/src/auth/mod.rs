use crate::config::AuthConfig;
use crate::error::{RepoError, Result};
use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::Response,
};
use base64::{engine::general_purpose, Engine as _};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
}

pub struct AuthManager {
    config: AuthConfig,
    valid_tokens: Arc<RwLock<HashSet<String>>>,
}

impl AuthManager {
    pub fn new(config: AuthConfig) -> Self {
        let valid_tokens = config.tokens.iter().cloned().collect();
        
        Self {
            config,
            valid_tokens: Arc::new(RwLock::new(valid_tokens)),
        }
    }

    pub async fn verify_token(&self, token: &str) -> Result<Claims> {
        match self.config.auth_type.as_str() {
            "token" => self.verify_api_token(token).await,
            "jwt" => self.verify_jwt(token).await,
            "basic" => self.verify_basic_auth(token).await,
            _ => Err(RepoError::Auth(format!("Unsupported auth type: {}", self.config.auth_type))),
        }
    }

    async fn verify_api_token(&self, token: &str) -> Result<Claims> {
        let valid_tokens = self.valid_tokens.read().await;
        
        if valid_tokens.contains(token) {
            Ok(Claims {
                sub: "api_user".to_string(),
                exp: usize::MAX,
                iat: chrono::Utc::now().timestamp() as usize,
                roles: vec!["user".to_string()],
                permissions: vec!["read".to_string(), "write".to_string()],
            })
        } else {
            Err(RepoError::Auth("Invalid API token".to_string()))
        }
    }

    async fn verify_jwt(&self, token: &str) -> Result<Claims> {
        let decoding_key = DecodingKey::from_secret(self.config.jwt_secret.as_bytes());
        let validation = Validation::default();
        
        let token_data = decode::<Claims>(token, &decoding_key, &validation)
            .map_err(|e| RepoError::Auth(format!("JWT validation failed: {}", e)))?;
        
        Ok(token_data.claims)
    }

    async fn verify_basic_auth(&self, auth_header: &str) -> Result<Claims> {
        if !auth_header.starts_with("Basic ") {
            return Err(RepoError::Auth("Invalid basic auth format".to_string()));
        }
        
        let encoded = &auth_header[6..];
        let decoded = general_purpose::STANDARD.decode(encoded)
            .map_err(|e| RepoError::Auth(format!("Base64 decode failed: {}", e)))?;
        
        let credentials = String::from_utf8(decoded)
            .map_err(|e| RepoError::Auth(format!("UTF-8 decode failed: {}", e)))?;
        
        let parts: Vec<&str> = credentials.splitn(2, ':').collect();
        if parts.len() != 2 {
            return Err(RepoError::Auth("Invalid credentials format".to_string()));
        }
        
        let username = parts[0];
        let password = parts[1];
        
        let valid_tokens = self.valid_tokens.read().await;
        let expected = format!("{}:{}", username, password);
        
        if valid_tokens.contains(&expected) {
            Ok(Claims {
                sub: username.to_string(),
                exp: usize::MAX,
                iat: chrono::Utc::now().timestamp() as usize,
                roles: vec!["user".to_string()],
                permissions: vec!["read".to_string()],
            })
        } else {
            Err(RepoError::Auth("Invalid credentials".to_string()))
        }
    }

    pub fn create_jwt(&self, claims: Claims) -> Result<String> {
        let encoding_key = EncodingKey::from_secret(self.config.jwt_secret.as_bytes());
        let header = Header::default();
        
        encode(&header, &claims, &encoding_key)
            .map_err(|e| RepoError::Auth(format!("JWT creation failed: {}", e)))
    }

    pub async fn add_token(&self, token: String) {
        self.valid_tokens.write().await.insert(token);
    }

    pub async fn remove_token(&self, token: &str) {
        self.valid_tokens.write().await.remove(token);
    }

    pub async fn list_tokens(&self) -> Vec<String> {
        self.valid_tokens.read().await.iter().cloned().collect()
    }
}

pub async fn auth_middleware(
    State(auth_manager): State<Arc<AuthManager>>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> std::result::Result<Response, StatusCode> {
    let auth_manager = auth_manager;
    
    if !auth_manager.config.enabled {
        return Ok(next.run(request).await);
    }

    let auth_header = headers.get(&auth_manager.config.token_header)
        .or_else(|| headers.get("Authorization"))
        .and_then(|h| h.to_str().ok());

    let token = match auth_header {
        Some(h) if h.starts_with("Bearer ") => &h[7..],
        Some(h) if h.starts_with("Basic ") => h,
        Some(h) => h,
        None => return Err(StatusCode::UNAUTHORIZED),
    };

    match auth_manager.verify_token(token).await {
        Ok(claims) => {
            request.extensions_mut().insert(claims);
            Ok(next.run(request).await)
        }
        Err(_) => Err(StatusCode::UNAUTHORIZED),
    }
}

pub async fn optional_auth_middleware(
    State(auth_manager): State<Arc<AuthManager>>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> Response {
    if !auth_manager.config.enabled {
        return next.run(request).await;
    }

    let auth_header = headers.get(&auth_manager.config.token_header)
        .or_else(|| headers.get("Authorization"))
        .and_then(|h| h.to_str().ok());

    if let Some(token) = auth_header {
        let token = if token.starts_with("Bearer ") { &token[7..] } else { token };
        
        if let Ok(claims) = auth_manager.verify_token(token).await {
            request.extensions_mut().insert(claims);
        }
    }

    next.run(request).await
}

pub fn require_permission(permission: &str) -> impl Fn(&Claims) -> bool + Send + Sync {
    let perm = permission.to_string();
    move |claims: &Claims| claims.permissions.contains(&perm)
}

pub fn require_role(role: &str) -> impl Fn(&Claims) -> bool + Send + Sync {
    let r = role.to_string();
    move |claims: &Claims| claims.roles.contains(&r)
}