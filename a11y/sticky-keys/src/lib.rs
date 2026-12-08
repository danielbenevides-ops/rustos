//! Sticky Keys Service for RustOS
//!
//! Provides sticky keys, slow keys, bounce keys, mouse keys, and toggle keys

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{StickyKeysConfig, StickyKeysDetail, SlowKeysDetail, BounceKeysDetail, MouseKeysDetail, ToggleKeysDetail};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, StickyKeys, ServiceHealth, StickyKeysOptions, MouseKeysOptions};
use a11y_core::utils::run_command;

/// Sticky keys service implementation
pub struct StickyKeysService {
    config: StickyKeysConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    sticky_enabled: Arc<RwLock<bool>>,
    slow_enabled: Arc<RwLock<bool>>,
    bounce_enabled: Arc<RwLock<bool>>,
    mouse_keys_enabled: Arc<RwLock<bool>>,
    toggle_keys_enabled: Arc<RwLock<bool>>,
    modifier_states: Arc<RwLock<HashMap<String, ModifierState>>>,
}

#[derive(Debug, Clone)]
struct ModifierState {
    pressed: bool,
    locked: bool,
    press_count: u32,
    last_press: u64,
}

impl StickyKeysService {
    /// Create a new sticky keys service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let sk_config: StickyKeysConfig = serde_json::from_value(config)?;

        let mut modifier_states = HashMap::new();
        for key in &sk_config.sticky_keys.modifier_keys {
            modifier_states.insert(key.clone(), ModifierState {
                pressed: false,
                locked: false,
                press_count: 0,
                last_press: 0,
            });
        }

        Ok(Self {
            config: sk_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            sticky_enabled: Arc::new(RwLock::new(sk_config.sticky_keys.enabled)),
            slow_enabled: Arc::new(RwLock::new(sk_config.slow_keys.enabled)),
            bounce_enabled: Arc::new(RwLock::new(sk_config.bounce_keys.enabled)),
            mouse_keys_enabled: Arc::new(RwLock::new(sk_config.mouse_keys.enabled)),
            toggle_keys_enabled: Arc::new(RwLock::new(sk_config.toggle_keys.enabled)),
            modifier_states: Arc::new(RwLock::new(modifier_states)),
        })
    }

    /// Start the sticky keys service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Apply XKB/AccessX settings
        self.apply_accessx_settings().await?;

        *self.running.write().await = true;
        info!("Sticky keys service started");
        Ok(())
    }

    /// Stop the sticky keys service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        // Disable AccessX
        run_command("xkbset", &["-accessx"]).ok();

        *self.running.write().await = false;
        info!("Sticky keys service stopped");
        Ok(())
    }

    /// Apply AccessX settings
    async fn apply_accessx_settings(&self) -> Result<()> {
        let mut args = vec!["accessx"];

        if *self.sticky_enabled.read().await {
            args.push("sticky");
            if self.config.sticky_keys.lock_modifier_on_double_press {
                args.push("twokey");
            }
            if self.config.sticky_keys.unlock_modifier_on_key_press {
                args.push("latchlock");
            }
        }

        if *self.slow_enabled.read().await {
            args.push("slow");
            args.push(&format!("slowkeys={}", self.config.slow_keys.delay_ms));
        }

        if *self.bounce_enabled.read().await {
            args.push("bounce");
            args.push(&format!("bouncekeys={}", self.config.bounce_keys.delay_ms));
        }

        if *self.mouse_keys_enabled.read().await {
            args.push("mousekeys");
            if let Some(mod_key) = &self.config.mouse_keys.modifier_key {
                args.push(&format!("modkey={}", mod_key.to_lowercase()));
            }
        }

        if *self.toggle_keys_enabled.read().await {
            args.push("togglekeys");
        }

        run_command("xkbset", &args).ok();

        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for StickyKeysService {
    fn name(&self) -> &str {
        "sticky-keys"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Sticky keys, slow keys, bounce keys, mouse keys, toggle keys"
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
            Ok(ServiceHealth::healthy("Sticky keys service running"))
        } else {
            Ok(ServiceHealth::unhealthy("Sticky keys service not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "sticky_keys": {"type": "object"},
                "slow_keys": {"type": "object"},
                "bounce_keys": {"type": "object"},
                "mouse_keys": {"type": "object"},
                "toggle_keys": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: StickyKeysConfig = serde_json::from_value(config)?;
        self.config = new_config;
        if self.is_running() {
            self.apply_accessx_settings().await?;
        }
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::StickyKeys)
    }

    async fn handle_event(&mut self, _event: &A11yEvent) -> Result<()> {
        Ok(())
    }
}

impl StickyKeys for StickyKeysService {
    async fn set_sticky_keys(&self, enabled: bool) -> Result<()> {
        *self.sticky_enabled.write().await = enabled;
        self.config.sticky_keys.enabled = enabled;
        self.apply_accessx_settings().await?;
        self.event_bus.emit_async(A11yEvent::StickyKeysToggled(enabled)).await;
        Ok(())
    }

    async fn set_slow_keys(&self, enabled: bool) -> Result<()> {
        *self.slow_enabled.write().await = enabled;
        self.config.slow_keys.enabled = enabled;
        self.apply_accessx_settings().await?;
        self.event_bus.emit_async(A11yEvent::SlowKeysToggled(enabled)).await;
        Ok(())
    }

    async fn set_bounce_keys(&self, enabled: bool) -> Result<()> {
        *self.bounce_enabled.write().await = enabled;
        self.config.bounce_keys.enabled = enabled;
        self.apply_accessx_settings().await?;
        self.event_bus.emit_async(A11yEvent::BounceKeysToggled(enabled)).await;
        Ok(())
    }

    async fn set_mouse_keys(&self, enabled: bool) -> Result<()> {
        *self.mouse_keys_enabled.write().await = enabled;
        self.config.mouse_keys.enabled = enabled;
        self.apply_accessx_settings().await?;
        self.event_bus.emit_async(A11yEvent::MouseKeysToggled(enabled)).await;
        Ok(())
    }

    async fn set_toggle_keys(&self, enabled: bool) -> Result<()> {
        *self.toggle_keys_enabled.write().await = enabled;
        self.config.toggle_keys.enabled = enabled;
        self.apply_accessx_settings().await?;
        self.event_bus.emit_async(A11yEvent::ToggleKeysToggled(enabled)).await;
        Ok(())
    }

    async fn set_sticky_keys_options(&self, options: StickyKeysOptions) -> Result<()> {
        self.config.sticky_keys.lock_modifier_on_double_press = options.lock_modifier_on_double_press;
        self.config.sticky_keys.unlock_modifier_on_key_press = options.unlock_modifier_on_key_press;
        self.config.sticky_keys.show_indicator = options.show_indicator;
        self.config.sticky_keys.play_sound = options.play_sound;
        self.config.sticky_keys.modifier_keys = options.modifier_keys;

        // Update modifier states
        let mut states = self.modifier_states.write().await;
        for key in &options.modifier_keys {
            states.entry(key.clone()).or_insert(ModifierState {
                pressed: false,
                locked: false,
                press_count: 0,
                last_press: 0,
            });
        }

        self.apply_accessx_settings().await?;
        Ok(())
    }

    async fn set_slow_keys_delay(&self, delay_ms: u32) -> Result<()> {
        self.config.slow_keys.delay_ms = delay_ms;
        self.apply_accessx_settings().await?;
        Ok(())
    }

    async fn set_bounce_keys_delay(&self, delay_ms: u32) -> Result<()> {
        self.config.bounce_keys.delay_ms = delay_ms;
        self.apply_accessx_settings().await?;
        Ok(())
    }

    async fn set_mouse_keys_options(&self, options: MouseKeysOptions) -> Result<()> {
        self.config.mouse_keys.max_speed = options.max_speed;
        self.config.mouse_keys.acceleration = options.acceleration;
        self.config.mouse_keys.threshold = options.threshold;
        self.config.mouse_keys.use_numpad = options.use_numpad;
        self.config.mouse_keys.modifier_key = options.modifier_key;
        self.apply_accessx_settings().await?;
        Ok(())
    }
}