//! Socket activator

use crate::{SocketActivator, ActivationConfig, SocketListener};
use runit_core::{Error, Result, Service};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info};

impl SocketActivator {
    /// Create activation config from service
    pub fn service_config(service: &Service) -> Option<ActivationConfig> {
        if service.service_type != runit_core::ServiceType::Socket {
            return None;
        }
        
        // Would load from service directory
        None
    }
}