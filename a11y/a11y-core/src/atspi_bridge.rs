//! AT-SPI Bridge for accessibility

#[cfg(feature = "atspi")]
use atspi::{
    Accessible, Application, Connection, EventListener, EventType,
    Role as AtspiRole, State as AtspiState, Text,
};
#[cfg(feature = "atspi")]
use zbus::ConnectionBuilder;
#[cfg(feature = "atspi")]
use futures::StreamExt;

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::{A11yError, Result};
use crate::config::AtspiConfig;
use crate::events::{EventBus, A11yEvent};
use crate::registry::SharedServiceRegistry;
use crate::traits::{A11yService, ServiceHealth};
use crate::types::*;

/// AT-SPI Bridge for connecting to accessibility bus
pub struct AtspiBridge {
    config: AtspiConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    connection: Option<Arc<Connection>>,
    event_listener: Option<EventListener>,
    running: Arc<RwLock<bool>>,
    cache: Arc<RwLock<HashMap<String, AccessibleInfo>>>,
}

impl AtspiBridge {
    /// Create a new AT-SPI bridge
    pub async fn new(
        config: AtspiConfig,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        Ok(Self {
            config,
            registry,
            event_bus,
            connection: None,
            event_listener: None,
            running: Arc::new(RwLock::new(false)),
            cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Start the bridge
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Connect to AT-SPI bus
        let connection = self.connect().await?;
        self.connection = Some(Arc::new(connection));

        // Start event listener if enabled
        if self.config.event_listener {
            self.start_event_listener().await?;
        }

        *self.running.write().await = true;
        info!("AT-SPI bridge started");
        Ok(())
    }

    /// Stop the bridge
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        if let Some(listener) = &self.event_listener {
            listener.close().await?;
        }

        if let Some(conn) = &self.connection {
            conn.close().await?;
        }

        *self.running.write().await = false;
        info!("AT-SPI bridge stopped");
        Ok(())
    }

    /// Connect to AT-SPI bus
    async fn connect(&self) -> Result<Connection> {
        let bus_address = self.config.bus_address.clone()
            .or_else(|| std::env::var("DBUS_SESSION_BUS_ADDRESS").ok())
            .unwrap_or_else(|| "unix:path=/run/user/1000/bus".to_string());

        let connection = ConnectionBuilder::session()?
            .build()
            .await?;

        info!("Connected to AT-SPI bus: {}", bus_address);
        Ok(connection)
    }

    /// Start event listener
    async fn start_event_listener(&self) -> Result<()> {
        let connection = self.connection.as_ref().unwrap().clone();
        let event_bus = self.event_bus.clone();
        let cache = self.cache.clone();

        let listener = EventListener::new(connection.clone()).await?;

        // Subscribe to relevant events
        listener.subscribe(EventType::Focus).await?;
        listener.subscribe(EventType::StateChange).await?;
        listener.subscribe(EventType::TextChanged).await?;
        listener.subscribe(EventType::TextSelectionChanged).await?;
        listener.subscribe(EventType::VisibleDataChanged).await?;
        listener.subscribe(EventType::ActiveDescendantChanged).await?;
        listener.subscribe(EventType::ChildrenChanged).await?;
        listener.subscribe(EventType::PropertyChange).await?;
        listener.subscribe(EventType::BoundsChanged).await?;

        self.event_listener = Some(listener.clone());

        // Process events
        tokio::spawn(async move {
            let mut stream = listener.stream().await;
            while let Some(event) = stream.next().await {
                if let Err(e) = Self::handle_event(event, &event_bus, &cache).await {
                    warn!("Error handling AT-SPI event: {}", e);
                }
            }
        });

        Ok(())
    }

    /// Handle AT-SPI event
    async fn handle_event(
        event: atspi::Event,
        event_bus: &EventBus,
        cache: &Arc<RwLock<HashMap<String, AccessibleInfo>>>,
    ) -> Result<()> {
        match event.event_type {
            EventType::Focus => {
                if let Some(accessible) = event.source {
                    let info = Self::accessible_to_info(&accessible).await?;
                    event_bus.emit_async(A11yEvent::ScreenReaderFocusChanged(crate::events::FocusEvent {
                        element_id: info.id.clone(),
                        element_role: info.role.to_string(),
                        element_name: info.name.unwrap_or_default(),
                        element_description: info.description,
                        window_title: info.window_title,
                        app_name: info.app_name,
                        timestamp: timestamp_ms(),
                    })).await;
                }
            }
            EventType::StateChange => {
                if let Some(accessible) = event.source {
                    let info = Self::accessible_to_info(&accessible).await?;
                    // Emit state change
                }
            }
            EventType::TextChanged => {
                if let Some(accessible) = event.source {
                    if let Ok(text_iface) = accessible.text().await {
                        let text = text_iface.get_text(0, -1).await?;
                        event_bus.emit_async(A11yEvent::ScreenReaderCaretMoved(crate::events::CaretEvent {
                            offset: 0,
                            text,
                            line: 0,
                            column: 0,
                            timestamp: timestamp_ms(),
                        })).await;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Convert AT-SPI accessible to our AccessibleInfo
    async fn accessible_to_info(accessible: &Accessible) -> Result<AccessibleInfo> {
        let role = accessible.get_role().await?;
        let states = accessible.get_states().await?;
        let name = accessible.get_name().await.ok();
        let description = accessible.get_description().await.ok();
        let bounds = accessible.get_extents(atspi::CoordinateType::Screen).await?;
        let parent = accessible.get_parent().await.ok();
        let children = accessible.get_children().await?;

        let rect = Rect::new(
            bounds.x as i32,
            bounds.y as i32,
            bounds.width as u32,
            bounds.height as u32,
        );

        let mut relations = Vec::new();
        let relation_set = accessible.get_relation_set().await?;
        for relation in relation_set.relations {
            for target in relation.targets {
                relations.push((
                    Self::convert_relation(relation.r#type),
                    target.get_object_path().await?.to_string(),
                ));
            }
        }

        Ok(AccessibleInfo {
            id: accessible.get_object_path().await?.to_string(),
            role: Self::convert_role(role),
            states: states.iter().map(|s| Self::convert_state(*s)).collect(),
            name,
            description,
            bounds: rect,
            parent: parent.map(|p| p.get_object_path().await.unwrap().to_string()),
            children: children.iter().map(|c| c.get_object_path().await.unwrap().to_string()).collect(),
            relations,
            attributes: HashMap::new(),
            app_name: "".to_string(),
            window_title: "".to_string(),
        })
    }

    /// Convert AT-SPI role to our Role
    fn convert_role(role: AtspiRole) -> Role {
        Role::from(role as u32)
    }

    /// Convert AT-SPI state to our State
    fn convert_state(state: AtspiState) -> State {
        State::from(state as u32)
    }

    /// Convert AT-SPI relation to our Relation
    fn convert_relation(relation: atspi::RelationType) -> Relation {
        use atspi::RelationType;
        match relation {
            RelationType::LabelFor => Relation::LabelFor,
            RelationType::LabelledBy => Relation::LabelledBy,
            RelationType::DescribedBy => Relation::DescribedBy,
            RelationType::DescriptionFor => Relation::DescriptionFor,
            RelationType::DetailsFor => Relation::DetailsFor,
            RelationType::Details => Relation::Details,
            RelationType::Parent => Relation::Parent,
            RelationType::Child => Relation::Child,
            RelationType::Sibling => Relation::Sibling,
            RelationType::FirstChild => Relation::FirstChild,
            RelationType::LastChild => Relation::LastChild,
            RelationType::PreviousSibling => Relation::PreviousSibling,
            RelationType::NextSibling => Relation::NextSibling,
            RelationType::MemberOf => Relation::MemberOf,
            RelationType::Controls => Relation::Controls,
            RelationType::ControlledBy => Relation::ControlledBy,
            RelationType::FlowsTo => Relation::FlowsTo,
            RelationType::FlowsFrom => Relation::FlowsFrom,
            RelationType::SubWindowOf => Relation::SubWindowOf,
            RelationType::SubWindow => Relation::SubWindow,
            RelationType::Embeds => Relation::Embeds,
            RelationType::EmbeddedBy => Relation::EmbeddedBy,
            RelationType::PopupFor => Relation::PopupFor,
            RelationType::Popup => Relation::Popup,
            RelationType::Next => Relation::Next,
            RelationType::Previous => Relation::Previous,
            RelationType::First => Relation::First,
            RelationType::Last => Relation::Last,
            RelationType::Selection => Relation::Selection,
            RelationType::SelectedBy => Relation::SelectedBy,
            RelationType::Causes => Relation::Causes,
            RelationType::CausedBy => Relation::CausedBy,
            _ => Relation::Unknown,
        }
    }

    /// Get accessible by path
    pub async fn get_accessible(&self, path: &str) -> Result<AccessibleInfo> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let accessible = conn.get_accessible(path).await?;
        Self::accessible_to_info(&accessible).await
    }

    /// Get root accessible for application
    pub async fn get_application_root(&self, app_id: &str) -> Result<AccessibleInfo> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let app = conn.get_application(app_id).await?;
        let root = app.get_root().await?;
        Self::accessible_to_info(&root).await
    }

    /// Get all applications
    pub async fn get_applications(&self) -> Result<Vec<ApplicationInfo>> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let apps = conn.get_applications().await?;

        let mut result = Vec::new();
        for app in apps {
            let id = app.get_object_path().await?.to_string();
            let name = app.get_name().await.unwrap_or_default();
            let version = app.get_version().await.unwrap_or_default();
            let pid = app.get_process_id().await.unwrap_or(0);

            result.push(ApplicationInfo {
                id,
                name,
                version,
                pid,
            });
        }

        Ok(result)
    }

    /// Find accessible by name/role
    pub async fn find_accessible(&self, app_id: &str, role: Role, name: &str) -> Result<Option<AccessibleInfo>> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let app = conn.get_application(app_id).await?;
        let root = app.get_root().await?;

        Self::find_recursive(&root, role, name).await
    }

    async fn find_recursive(accessible: &Accessible, role: Role, name: &str) -> Result<Option<AccessibleInfo>> {
        let accessible_role = accessible.get_role().await?;
        if Self::convert_role(accessible_role) == role {
            let accessible_name = accessible.get_name().await.unwrap_or_default();
            if accessible_name.contains(name) {
                return Ok(Some(Self::accessible_to_info(accessible).await?));
            }
        }

        let children = accessible.get_children().await?;
        for child in children {
            if let Some(found) = Self::find_recursive(&child, role, name).await? {
                return Ok(Some(found));
            }
        }

        Ok(None)
    }

    /// Perform action on accessible
    pub async fn perform_action(&self, path: &str, action: &str) -> Result<()> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let accessible = conn.get_accessible(path).await?;
        let action_iface = accessible.action().await?;
        action_iface.do_action(action).await?;
        Ok(())
    }

    /// Get text from accessible
    pub async fn get_text(&self, path: &str) -> Result<String> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let accessible = conn.get_accessible(path).await?;
        let text_iface = accessible.text().await?;
        text_iface.get_text(0, -1).await.map_err(Into::into)
    }

    /// Set text caret position
    pub async fn set_caret_position(&self, path: &str, position: i32) -> Result<()> {
        let conn = self.connection.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
        let accessible = conn.get_accessible(path).await?;
        let text_iface = accessible.text().await?;
        text_iface.set_caret_position(position).await?;
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for AtspiBridge {
    fn name(&self) -> &str {
        "atspi-bridge"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "AT-SPI accessibility bridge"
    }

    async fn initialize(&mut self) -> Result<()> {
        Ok(())
    }

    async fn start(&mut self) -> Result<()> {
        self.start().await
    }

    async fn stop(&mut self) -> Result<()> {
        self.stop().await
    }

    fn is_running(&self) -> bool {
        self.is_running()
    }

    async fn health_check(&self) -> Result<ServiceHealth> {
        if self.is_running() {
            Ok(ServiceHealth::healthy("AT-SPI bridge running"))
        } else {
            Ok(ServiceHealth::unhealthy("AT-SPI bridge not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "bus_address": {"type": "string"},
                "event_listener": {"type": "boolean"},
                "cache_timeout_ms": {"type": "integer"},
            }
        })
    }

    async fn update_config(&mut self, _config: serde_json::Value) -> Result<()> {
        Ok(())
    }

    fn event_filter(&self) -> crate::events::EventFilter {
        crate::events::EventFilter::new().with_category(crate::events::EventCategory::ScreenReader)
    }

    async fn handle_event(&mut self, _event: &crate::events::A11yEvent) -> Result<()> {
        Ok(())
    }
}

/// Application info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ApplicationInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub pid: u32,
}

#[cfg(not(feature = "atspi"))]
pub struct AtspiBridge;

#[cfg(not(feature = "atspi"))]
impl AtspiBridge {
    pub async fn new(_config: crate::config::AtspiConfig, _registry: Arc<crate::registry::SharedServiceRegistry>, _event_bus: Arc<crate::events::EventBus>) -> Result<Self> {
        Err(A11yError::Unsupported("atspi feature not enabled".into()))
    }
}