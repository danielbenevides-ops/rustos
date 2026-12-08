//! User session management

use crate::{UserSession, SessionManager};
use runit_core::{Error, Result};
use nix::unistd::Uid;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use tracing::{debug, info};

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn create_session(&self, uid: Uid) -> Result<UserSession> {
        let session = UserSession::new(uid).await?;
        self.sessions.write().await.insert(uid, session.clone());
        Ok(session)
    }

    pub async fn get_session(&self, uid: Uid) -> Option<UserSession> {
        self.sessions.read().await.get(&uid).cloned()
    }

    pub async fn remove_session(&self, uid: Uid) {
        self.sessions.write().await.remove(&uid);
    }

    pub async fn list_sessions(&self) -> Vec<Uid> {
        self.sessions.read().await.keys().cloned().collect()
    }
}

impl UserSession {
    async fn new(uid: Uid) -> Result<Self> {
        let user = nix::unistd::User::from_uid(uid)?.ok_or_else(|| Error::Other("User not found".to_string()))?;
        Ok(Self {
            uid,
            username: user.name,
            session_id: Uuid::new_v4().to_string(),
            login_time: Utc::now(),
            service_manager: None,
        })
    }
}