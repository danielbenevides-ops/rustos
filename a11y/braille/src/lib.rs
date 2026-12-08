//! Braille Display Service for RustOS
//!
//! Provides braille display support using BRLTTY

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{BrailleConfig, BrailleDeviceConfig, BrailleTranslationConfig, BrailleDisplayConfig, BrailleDriver, BrailleGrade};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, Braille, ServiceHealth};
use a11y_core::utils::run_command;

/// Braille service implementation
pub struct BrailleService {
    config: BrailleConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    connected: Arc<RwLock<bool>>,
    brltty_process: Arc<RwLock<Option<tokio::process::Child>>>,
    display_text: Arc<RwLock<String>>,
}

impl BrailleService {
    /// Create a new braille service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let braille_config: BrailleConfig = serde_json::from_value(config)?;

        Ok(Self {
            config: braille_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            connected: Arc::new(RwLock::new(false)),
            brltty_process: Arc::new(RwLock::new(None)),
            display_text: Arc::new(RwLock::new(String::new())),
        })
    }

    /// Start the braille service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        if self.config.device.auto_detect {
            self.auto_detect_device().await?;
        }

        self.connect_brltty().await?;

        *self.running.write().await = true;
        self.event_bus.emit_async(A11yEvent::BrailleConnected("auto".to_string())).await;
        info!("Braille service started");
        Ok(())
    }

    /// Stop the braille service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        self.disconnect_brltty().await?;

        *self.running.write().await = false;
        *self.connected.write().await = false;
        self.event_bus.emit_async(A11yEvent::BrailleDisconnected("auto".to_string())).await;
        info!("Braille service stopped");
        Ok(())
    }

    /// Auto-detect braille device
    async fn auto_detect_device(&self) -> Result<()> {
        // Check common device paths
        let paths = [
            "/dev/ttyUSB0",
            "/dev/ttyUSB1",
            "/dev/ttyACM0",
            "/dev/ttyACM1",
            "/dev/braille0",
            "/dev/braille1",
        ];

        for path in paths {
            if tokio::fs::metadata(path).await.is_ok() {
                self.config.device.port = Some(path.to_string());
                break;
            }
        }

        Ok(())
    }

    /// Connect to BRLTTY
    async fn connect_brltty(&self) -> Result<()> {
        let mut cmd = tokio::process::Command::new("brltty");

        if let Some(port) = &self.config.device.port {
            cmd.arg("-d").arg(port);
        }

        cmd.arg("-b").arg(match self.config.device.driver {
            BrailleDriver::Brlapi => "brlapi",
            BrailleDriver::Brltty => "brltty",
            _ => "auto",
        });

        let child = cmd.spawn()
            .map_err(|e| A11yError::Internal(format!("Failed to start BRLTTY: {}", e)))?;

        *self.brltty_process.write().await = Some(child);
        *self.connected.write().await = true;

        // Wait for BRLTTY to initialize
        tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;

        // Set translation table
        self.set_translation_table(&self.config.translation.table).await?;

        Ok(())
    }

    /// Disconnect from BRLTTY
    async fn disconnect_brltty(&self) -> Result<()> {
        if let Some(mut child) = self.brltty_process.write().await.take() {
            child.kill().await.ok();
        }

        run_command("pkill", &["brltty"]).ok();
        Ok(())
    }

    /// Set translation table
    async fn set_translation_table(&self, table: &str) -> Result<()> {
        run_command("brlapi", &["-t", table]).ok();
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for BrailleService {
    fn name(&self) -> &str {
        "braille"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Braille display (BRLTTY)"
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
        if self.is_running() && *self.connected.read().await {
            Ok(ServiceHealth::healthy("Braille service running"))
        } else {
            Ok(ServiceHealth::unhealthy("Braille service not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "device": {"type": "object"},
                "translation": {"type": "object"},
                "display": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: BrailleConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::Braille)
    }

    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()> {
        match event {
            A11yEvent::ScreenReaderFocusChanged(e) => {
                // Update braille display with focused element
                self.write_text(&format!("{}, {}", e.element_role, e.element_name)).await?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl Braille for BrailleService {
    async fn connect(&self, device: Option<&str>) -> Result<()> {
        if let Some(dev) = device {
            self.config.device.port = Some(dev.to_string());
        }
        self.connect_brltty().await?;
        *self.connected.write().await = true;
        self.event_bus.emit_async(A11yEvent::BrailleConnected(device.unwrap_or("auto").to_string())).await;
        Ok(())
    }

    async fn disconnect(&self) -> Result<()> {
        self.disconnect_brltty().await?;
        *self.connected.write().await = false;
        self.event_bus.emit_async(A11yEvent::BrailleDisconnected("manual".to_string())).await;
        Ok(())
    }

    async fn is_connected(&self) -> Result<bool> {
        Ok(*self.connected.read().await)
    }

    async fn write_text(&self, text: &str) -> Result<()> {
        *self.display_text.write().await = text.to_string();

        // Send to BRLTTY via brlapi
        run_command("brlapi", &["-w", text]).ok();

        self.event_bus.emit_async(A11yEvent::BrailleTextUpdated(text.to_string())).await;
        Ok(())
    }

    async fn clear(&self) -> Result<()> {
        self.write_text("").await
    }

    async fn set_table(&self, table: &str) -> Result<()> {
        self.config.translation.table = table.to_string();
        self.set_translation_table(table).await
    }

    async fn set_grade(&self, grade: BrailleGrade) -> Result<()> {
        self.config.translation.grade = grade;
        let grade_str = match grade {
            BrailleGrade::Grade1 => "1",
            BrailleGrade::Grade2 => "2",
            BrailleGrade::ComputerBraille => "computer",
        };
        run_command("brlapi", &["-g", grade_str]).ok();
        Ok(())
    }

    async fn set_cursor(&self, show: bool) -> Result<()> {
        self.config.translation.show_cursor = show;
        run_command("brlapi", &["-c", if show { "on" } else { "off" }]).ok();
        Ok(())
    }

    async fn pan_left(&self) -> Result<()> {
        run_command("brlapi", &["-p", "left"]).ok();
        self.event_bus.emit_async(A11yEvent::BrailleCursorMoved(0)).await;
        Ok(())
    }

    async fn pan_right(&self) -> Result<()> {
        run_command("brlapi", &["-p", "right"]).ok();
        self.event_bus.emit_async(A11yEvent::BrailleCursorMoved(1)).await;
        Ok(())
    }

    async fn top_of_window(&self) -> Result<()> {
        run_command("brlapi", &["-p", "top"]).ok();
        Ok(())
    }

    async fn bottom_of_window(&self) -> Result<()> {
        run_command("brlapi", &["-p", "bottom"]).ok();
        Ok(())
    }

    async fn set_backlight(&self, brightness: u32) -> Result<()> {
        self.config.display.backlight_brightness = brightness.clamp(0, 100);
        run_command("brlapi", &["-b", &brightness.to_string()]).ok();
        Ok(())
    }

    async fn set_vibration(&self, enabled: bool, strength: u32) -> Result<()> {
        self.config.display.vibration = enabled;
        self.config.display.vibration_strength = strength.clamp(0, 100);
        Ok(())
    }
}