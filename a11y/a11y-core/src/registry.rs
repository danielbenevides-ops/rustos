//! Service registry implementation

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::{A11yError, Result};
use crate::traits::{A11yService, ServiceRegistry};

/// Default service registry implementation
pub struct DefaultServiceRegistry {
    services: Arc<RwLock<HashMap<String, Box<dyn A11yService>>>>,
}

impl DefaultServiceRegistry {
    /// Create a new service registry
    pub fn new() -> Self {
        Self {
            services: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl Default for DefaultServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ServiceRegistry for DefaultServiceRegistry {
    fn register(&self, service: Box<dyn A11yService>) -> Result<()> {
        let name = service.name().to_string();
        let mut services = self.services.blocking_write();
        if services.contains_key(&name) {
            return Err(A11yError::ServiceAlreadyRegistered(name));
        }
        info!("Registering service: {}", name);
        services.insert(name, service);
        Ok(())
    }

    fn unregister(&self, name: &str) -> Result<()> {
        let mut services = self.services.blocking_write();
        if services.remove(name).is_some() {
            info!("Unregistered service: {}", name);
            Ok(())
        } else {
            Err(A11yError::ServiceNotFound(name.to_string()))
        }
    }

    fn get(&self, name: &str) -> Option<Box<dyn A11yService>> {
        let services = self.services.blocking_read();
        services.get(name).map(|s| {
            // We can't easily clone a Box<dyn Trait>, so we return None for now
            // In practice, we'd use Arc<dyn A11yService> instead
            panic!("get() not fully implemented - use Arc<dyn A11yService> in registry")
        })
    }

    fn list(&self) -> Vec<String> {
        let services = self.services.blocking_read();
        services.keys().cloned().collect()
    }

    fn has(&self, name: &str) -> bool {
        let services = self.services.blocking_read();
        services.contains_key(name)
    }

    fn count(&self) -> usize {
        let services = self.services.blocking_read();
        services.len()
    }
}

/// Arc-based service registry for shared access
pub struct SharedServiceRegistry {
    services: Arc<RwLock<HashMap<String, Arc<dyn A11yService>>>>,
}

impl SharedServiceRegistry {
    pub fn new() -> Self {
        Self {
            services: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn register(&self, service: Arc<dyn A11yService>) -> Result<()> {
        let name = service.name().to_string();
        let mut services = self.services.write().await;
        if services.contains_key(&name) {
            return Err(A11yError::ServiceAlreadyRegistered(name));
        }
        info!("Registering service: {}", name);
        services.insert(name, service);
        Ok(())
    }

    pub async fn unregister(&self, name: &str) -> Result<()> {
        let mut services = self.services.write().await;
        if services.remove(name).is_some() {
            info!("Unregistered service: {}", name);
            Ok(())
        } else {
            Err(A11yError::ServiceNotFound(name.to_string()))
        }
    }

    pub async fn get(&self, name: &str) -> Option<Arc<dyn A11yService>> {
        let services = self.services.read().await;
        services.get(name).cloned()
    }

    pub async fn list(&self) -> Vec<String> {
        let services = self.services.read().await;
        services.keys().cloned().collect()
    }

    pub async fn has(&self, name: &str) -> bool {
        let services = self.services.read().await;
        services.contains_key(name)
    }

    pub async fn count(&self) -> usize {
        let services = self.services.read().await;
        services.len()
    }

    pub async fn get_all(&self) -> Vec<Arc<dyn A11yService>> {
        let services = self.services.read().await;
        services.values().cloned().collect()
    }

    pub async fn start_all(&self) -> Result<()> {
        let services = self.get_all().await;
        for service in services {
            if !service.is_running() {
                service.start().await?;
            }
        }
        Ok(())
    }

    pub async fn stop_all(&self) -> Result<()> {
        let services = self.get_all().await;
        for service in services {
            if service.is_running() {
                service.stop().await?;
            }
        }
        Ok(())
    }

    pub async fn health_check_all(&self) -> HashMap<String, crate::traits::ServiceHealth> {
        let services = self.get_all().await;
        let mut results = HashMap::new();
        for service in services {
            match service.health_check().await {
                Ok(health) => {
                    results.insert(service.name().to_string(), health);
                }
                Err(e) => {
                    results.insert(
                        service.name().to_string(),
                        crate::traits::ServiceHealth::unhealthy(
                            "Health check failed",
                            [("error".to_string(), e.to_string())].into(),
                        ),
                    );
                }
            }
        }
        results
    }
}

impl Default for SharedServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Service factory for creating services from configuration
pub struct ServiceFactory;

impl ServiceFactory {
    /// Create a service by name
    pub async fn create(
        name: &str,
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<crate::events::EventBus>,
    ) -> Result<Arc<dyn A11yService>> {
        match name {
            "screen-reader" => {
                #[cfg(feature = "atspi")]
                {
                    let service = crate::screen_reader::ScreenReaderService::new(
                        config,
                        registry,
                        event_bus,
                    ).await?;
                    Ok(Arc::new(service))
                }
                #[cfg(not(feature = "atspi"))]
                {
                    Err(A11yError::Unsupported("screen-reader requires atspi feature".into()))
                }
            }
            "magnifier" => {
                #[cfg(feature = "wayland")]
                {
                    let service = crate::magnifier::MagnifierService::new(
                        config,
                        registry,
                        event_bus,
                    ).await?;
                    Ok(Arc::new(service))
                }
                #[cfg(not(feature = "wayland"))]
                {
                    Err(A11yError::Unsupported("magnifier requires wayland feature".into()))
                }
            }
            "onscreen-keyboard" => {
                #[cfg(feature = "gtk")]
                {
                    let service = crate::onscreen_keyboard::OnscreenKeyboardService::new(
                        config,
                        registry,
                        event_bus,
                    ).await?;
                    Ok(Arc::new(service))
                }
                #[cfg(not(feature = "gtk"))]
                {
                    Err(A11yError::Unsupported("onscreen-keyboard requires gtk feature".into()))
                }
            }
            "high-contrast" => {
                let service = crate::high_contrast::HighContrastService::new(
                    config,
                    registry,
                    event_bus,
                ).await?;
                Ok(Arc::new(service))
            }
            "cursor-themes" => {
                let service = crate::cursor_themes::CursorThemeService::new(
                    config,
                    registry,
                    event_bus,
                ).await?;
                Ok(Arc::new(service))
            }
            "sticky-keys" => {
                let service = crate::sticky_keys::StickyKeysService::new(
                    config,
                    registry,
                    event_bus,
                ).await?;
                Ok(Arc::new(service))
            }
            "voice-control" => {
                #[cfg(feature = "voice")]
                {
                    let service = crate::voice_control::VoiceControlService::new(
                        config,
                        registry,
                        event_bus,
                    ).await?;
                    Ok(Arc::new(service))
                }
                #[cfg(not(feature = "voice"))]
                {
                    Err(A11yError::Unsupported("voice-control requires voice feature".into()))
                }
            }
            "braille" => {
                #[cfg(feature = "braille")]
                {
                    let service = crate::braille::BrailleService::new(
                        config,
                        registry,
                        event_bus,
                    ).await?;
                    Ok(Arc::new(service))
                }
                #[cfg(not(feature = "braille"))]
                {
                    Err(A11yError::Unsupported("braille requires braille feature".into()))
                }
            }
            "sign-language" => {
                let service = crate::sign_language::SignLanguageService::new(
                    config,
                    registry,
                    event_bus,
                ).await?;
                Ok(Arc::new(service))
            }
            "testing-tools" => {
                let service = crate::testing_tools::TestingToolsService::new(
                    config,
                    registry,
                    event_bus,
                ).await?;
                Ok(Arc::new(service))
            }
            "wcag" => {
                let service = crate::wcag::WcagService::new(
                    config,
                    registry,
                    event_bus,
                ).await?;
                Ok(Arc::new(service))
            }
            "niri-integration" => {
                #[cfg(feature = "wayland")]
                {
                    let service = crate::niri_integration::NiriIntegrationService::new(
                        config,
                        registry,
                        event_bus,
                    ).await?;
                    Ok(Arc::new(service))
                }
                #[cfg(not(feature = "wayland"))]
                {
                    Err(A11yError::Unsupported("niri-integration requires wayland feature".into()))
                }
            }
            _ => Err(A11yError::ServiceNotFound(name.to_string())),
        }
    }

    /// Get all available service names
    pub fn available_services() -> Vec<&'static str> {
        vec![
            "screen-reader",
            "magnifier",
            "onscreen-keyboard",
            "high-contrast",
            "cursor-themes",
            "sticky-keys",
            "voice-control",
            "braille",
            "sign-language",
            "testing-tools",
            "wcag",
            "niri-integration",
        ]
    }
}