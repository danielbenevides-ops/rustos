//! Wayland/Niri integration for accessibility

#[cfg(feature = "wayland")]
use smithay_client_toolkit::{
    compositor::{CompositorState, SurfaceData},
    layer_shell::{LayerShell, LayerSurface, Layer},
    output::{OutputState, Output},
    seat::{SeatState, Capability},
    shm::{Shm, Slot, slot::SlotPool},
    reexport::client::{protocol::wl_surface, Connection, QueueHandle},
    shell::wlr_layer::LayerShellHandler,
};
#[cfg(feature = "wayland")]
use wayland_client::{protocol::wl_output, Proxy, Dispatch};

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::{A11yError, Result};
use crate::config::WaylandConfig;
use crate::events::{EventBus, A11yEvent};
use crate::traits::{A11yService, ServiceHealth};
use crate::types::*;
use crate::geometry::Rect;

/// Wayland manager for accessibility overlays and integration
pub struct WaylandManager {
    config: WaylandConfig,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    #[cfg(feature = "wayland")]
    connection: Option<Connection>,
    #[cfg(feature = "wayland")]
    queue_handle: Option<QueueHandle<WaylandState>>,
    #[cfg(feature = "wayland")]
    state: Option<Arc<RwLock<WaylandState>>>,
    surfaces: Arc<RwLock<HashMap<String, WaylandSurface>>>,
}

#[cfg(feature = "wayland")]
struct WaylandState {
    compositor: CompositorState,
    layer_shell: LayerShell,
    output_state: OutputState,
    seat_state: SeatState,
    shm: Shm,
    outputs: HashMap<u32, OutputInfo>,
    seats: HashMap<u32, SeatInfo>,
    surfaces: HashMap<String, WaylandSurface>,
}

#[cfg(feature = "wayland")]
struct WaylandSurface {
    layer_surface: LayerSurface,
    slot: Option<Slot>,
    width: u32,
    height: u32,
    visible: bool,
}

#[cfg(feature = "wayland")]
#[derive(Debug, Clone)]
struct OutputInfo {
    name: String,
    width: u32,
    height: u32,
    scale: f32,
    transform: wl_output::Transform,
    logical_rect: Rect,
}

#[cfg(feature = "wayland")]
#[derive(Debug, Clone)]
struct SeatInfo {
    name: String,
    capabilities: Vec<Capability>,
    keyboard_focus: Option<String>,
    pointer_focus: Option<String>,
}

impl WaylandManager {
    /// Create a new Wayland manager
    pub async fn new(
        config: WaylandConfig,
        registry: Arc<crate::registry::SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        Ok(Self {
            config,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            #[cfg(feature = "wayland")]
            connection: None,
            #[cfg(feature = "wayland")]
            queue_handle: None,
            #[cfg(feature = "wayland")]
            state: None,
            surfaces: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Start Wayland connection
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        #[cfg(feature = "wayland")]
        {
            let (connection, queue_handle) = self.connect().await?;
            let state = self.initialize_state(&connection, &queue_handle).await?;

            self.connection = Some(connection);
            self.queue_handle = Some(queue_handle);
            self.state = Some(Arc::new(RwLock::new(state)));

            // Start event loop
            self.run_event_loop().await?;
        }

        *self.running.write().await = true;
        info!("Wayland manager started");
        Ok(())
    }

    /// Stop Wayland connection
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        #[cfg(feature = "wayland")]
        {
            if let Some(conn) = &self.connection {
                conn.flush().ok();
            }
        }

        *self.running.write().await = false;
        info!("Wayland manager stopped");
        Ok(())
    }

    #[cfg(feature = "wayland")]
    async fn connect(&self) -> Result<(Connection, QueueHandle<WaylandState>)> {
        let conn = Connection::connect_to_env()?;
        let (globals, queue_handle) = conn.new_queue();
        Ok((conn, queue_handle))
    }

    #[cfg(feature = "wayland")]
    async fn initialize_state(
        &self,
        connection: &Connection,
        queue_handle: &QueueHandle<WaylandState>,
    ) -> Result<WaylandState> {
        let compositor = CompositorState::bind(connection, queue_handle)?;
        let layer_shell = LayerShell::bind(connection, queue_handle)?;
        let output_state = OutputState::new(connection, queue_handle)?;
        let seat_state = SeatState::new(connection, queue_handle)?;
        let shm = Shm::bind(connection, queue_handle)?;

        Ok(WaylandState {
            compositor,
            layer_shell,
            output_state,
            seat_state,
            shm,
            outputs: HashMap::new(),
            seats: HashMap::new(),
            surfaces: HashMap::new(),
        })
    }

    #[cfg(feature = "wayland")]
    async fn run_event_loop(&self) -> Result<()> {
        let connection = self.connection.as_ref().unwrap().clone();
        let state = self.state.as_ref().unwrap().clone();
        let event_bus = self.event_bus.clone();
        let running = self.running.clone();

        tokio::spawn(async move {
            let mut event_queue = connection.event_queue();
            while *running.read().await {
                match event_queue.blocking_dispatch(state.clone()) {
                    Ok(_) => {}
                    Err(e) => {
                        warn!("Wayland dispatch error: {}", e);
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    /// Create accessibility overlay layer
    pub async fn create_overlay_layer(
        &self,
        name: &str,
        layer: Layer,
        keyboard_interactivity: KeyboardMode,
        width: u32,
        height: u32,
    ) -> Result<String> {
        #[cfg(feature = "wayland")]
        {
            let state = self.state.as_ref().ok_or(A11yError::NotInitialized("Not connected".into()))?;
            let queue_handle = self.queue_handle.as_ref().unwrap();

            let surface = state.compositor.create_surface(queue_handle);
            let layer_surface = state.layer_shell.create_layer_surface(
                queue_handle,
                surface,
                layer,
                Some(name),
                None,
            );

            layer_surface.set_keyboard_interactivity(keyboard_interactivity);
            layer_surface.set_size(width, height);
            layer_surface.set_anchor(LayerSurface::anchor_top() | LayerSurface::anchor_bottom() |
                                     LayerSurface::anchor_left() | LayerSurface::anchor_right());
            layer_surface.set_exclusive_zone(-1);

            let shm = state.shm.clone();
            let pool = shm.create_pool(queue_handle, 4096);
            let slot = pool.create_slot(width, height, width * 4, wl_shm::Format::Argb8888);

            let wayland_surface = WaylandSurface {
                layer_surface,
                slot: Some(slot),
                width,
                height,
                visible: true,
            };

            let id = generate_id();
            self.surfaces.write().await.insert(id.clone(), wayland_surface);
            Ok(id)
        }

        #[cfg(not(feature = "wayland"))]
        {
            Err(A11yError::Unsupported("wayland feature not enabled".into()))
        }
    }

    /// Create magnifier lens layer
    pub async fn create_magnifier_lens(&self, width: u32, height: u32) -> Result<String> {
        self.create_overlay_layer(
            "magnifier-lens",
            Layer::Overlay,
            KeyboardMode::None,
            width,
            height,
        ).await
    }

    /// Create on-screen keyboard layer
    pub async fn create_keyboard_layer(&self, width: u32, height: u32) -> Result<String> {
        self.create_overlay_layer(
            "onscreen-keyboard",
            Layer::Overlay,
            KeyboardMode::Exclusive,
            width,
            height,
        ).await
    }

    /// Create sign language avatar layer
    pub async fn create_avatar_layer(&self, width: u32, height: u32) -> Result<String> {
        self.create_overlay_layer(
            "sign-language-avatar",
            Layer::Overlay,
            KeyboardMode::None,
            width,
            height,
        ).await
    }

    /// Update surface content
    pub async fn update_surface(&self, id: &str, buffer: &[u8]) -> Result<()> {
        #[cfg(feature = "wayland")]
        {
            let mut surfaces = self.surfaces.write().await;
            if let Some(surface) = surfaces.get_mut(id) {
                if let Some(slot) = &mut surface.slot {
                    slot.bytes_mut().copy_from_slice(buffer);
                    surface.layer_surface.wl_surface().damage_buffer(0, 0, i32::MAX, i32::MAX);
                    surface.layer_surface.wl_surface().frame(
                        self.queue_handle.as_ref().unwrap(),
                        surface.layer_surface.wl_surface().clone(),
                    );
                    surface.layer_surface.wl_surface().commit();
                }
            }
        }
        Ok(())
    }

    /// Set surface position
    pub async fn set_surface_position(&self, id: &str, x: i32, y: i32) -> Result<()> {
        #[cfg(feature = "wayland")]
        {
            let mut surfaces = self.surfaces.write().await;
            if let Some(surface) = surfaces.get_mut(id) {
                surface.layer_surface.set_margin(x, 0, 0, y);
                surface.layer_surface.wl_surface().commit();
            }
        }
        Ok(())
    }

    /// Show/hide surface
    pub async fn set_surface_visible(&self, id: &str, visible: bool) -> Result<()> {
        #[cfg(feature = "wayland")]
        {
            let mut surfaces = self.surfaces.write().await;
            if let Some(surface) = surfaces.get_mut(id) {
                surface.visible = visible;
                if visible {
                    surface.layer_surface.set_size(surface.width, surface.height);
                } else {
                    surface.layer_surface.set_size(0, 0);
                }
                surface.layer_surface.wl_surface().commit();
            }
        }
        Ok(())
    }

    /// Destroy surface
    pub async fn destroy_surface(&self, id: &str) -> Result<()> {
        self.surfaces.write().await.remove(id);
        Ok(())
    }

    /// Get output info
    pub async fn get_outputs(&self) -> Result<Vec<OutputInfo>> {
        #[cfg(feature = "wayland")]
        {
            let state = self.state.read().await;
            Ok(state.outputs.values().cloned().collect())
        }
        #[cfg(not(feature = "wayland"))]
        Ok(Vec::new())
    }

    /// Get seat info
    pub async fn get_seats(&self) -> Result<Vec<SeatInfo>> {
        #[cfg(feature = "wayland")]
        {
            let state = self.state.read().await;
            Ok(state.seats.values().cloned().collect())
        }
        #[cfg(not(feature = "wayland"))]
        Ok(Vec::new())
    }

    /// Send virtual keyboard event
    pub async fn send_key(&self, key: u32, pressed: bool) -> Result<()> {
        #[cfg(feature = "wayland")]
        {
            // Use virtual keyboard protocol
            // This would require zwp_virtual_keyboard_v1 implementation
        }
        Ok(())
    }

    /// Send pointer event
    pub async fn send_pointer(&self, x: f64, y: f64, button: Option<u32>, pressed: bool) -> Result<()> {
        #[cfg(feature = "wayland")]
        {
            // Use pointer constraints or relative pointer protocol
        }
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl crate::traits::A11yService for WaylandManager {
    fn name(&self) -> &str {
        "wayland-manager"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Wayland/Niri accessibility integration"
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
            Ok(ServiceHealth::healthy("Wayland manager running"))
        } else {
            Ok(ServiceHealth::unhealthy("Wayland manager not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "compositor": {"type": "string", "enum": ["niri", "hyprland", "sway", "kwin", "mutter", "weston"]},
                "enable_layer_shell": {"type": "boolean"},
                "enable_virtual_keyboard": {"type": "boolean"},
                "enable_pointer_constraints": {"type": "boolean"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: WaylandConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> crate::events::EventFilter {
        crate::events::EventFilter::new().with_category(crate::events::EventCategory::Wayland)
    }

    async fn handle_event(&mut self, event: &crate::events::A11yEvent) -> Result<()> {
        use crate::events::A11yEvent;
        match event {
            A11yEvent::WorkspaceChanged(e) => {
                self.event_bus.emit_async(A11yEvent::WorkspaceChanged(e.clone())).await;
            }
            A11yEvent::WindowFocused(e) => {
                self.event_bus.emit_async(A11yEvent::WindowFocused(e.clone())).await;
            }
            _ => {}
        }
        Ok(())
    }
}

fn generate_id() -> String {
    uuid::Uuid::new_v4().to_string()
}