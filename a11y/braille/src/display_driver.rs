//! Display driver for braille

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{BrailleCell, BrailleDisplayStatus, BrailleEvent, BrailleKey};
use crate::config::DriverConfig;
use crate::traits::{DisplayDriver, BrailleDevice};
use tracing::{debug, info};

/// Display driver implementation
pub struct DisplayDriverImpl {
    config: Arc<RwLock<DriverConfig>>,
    devices: Arc<RwLock<HashMap<String, Arc<dyn BrailleDevice>>>>,
    current_device: Arc<RwLock<Option<String>>>,
    current_cells: Arc<RwLock<Vec<BrailleCell>>>,
    cursor_position: Arc<RwLock<Option<u32>>>,
    cursor_visible: Arc<RwLock<bool>>,
    table: Arc<RwLock<String>>,
    contracted: Arc<RwLock<bool>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(BrailleEvent) + Send + Sync>>>>,
}

impl DisplayDriverImpl {
    /// Create a new display driver
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(DriverConfig::default())),
            devices: Arc::new(RwLock::new(HashMap::new())),
            current_device: Arc::new(RwLock::new(None)),
            current_cells: Arc::new(RwLock::new(Vec::new())),
            cursor_position: Arc::new(RwLock::new(None)),
            cursor_visible: Arc::new(RwLock::new(true)),
            table: Arc::new(RwLock::new("en-us-g2.ctb".to_string())),
            contracted: Arc::new(RwLock::new(true)),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Notify event
    async fn notify(&self, event: BrailleEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }
}

#[async_trait::async_trait]
impl DisplayDriver for DisplayDriverImpl {
    async fn initialize(&self, config: &DriverConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        if config.auto_detect {
            let devices = self.detect_devices().await?;
            let mut device_map = self.devices.write().await;
            for device in devices {
                device_map.insert(device.path.clone(), Arc::new(MockBrailleDevice::new(device)));
            }
        }
        
        info!("Display driver initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Auto-connect to default device
        let config = self.config.read().await;
        if let Some(default) = &config.default_device {
            if let Some(device) = self.devices.read().await.get(default) {
                let _ = device.write_cells(&[]).await;
                *self.current_device.write().await = Some(default.clone());
            }
        }
        
        info!("Display driver started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        
        if let Some(device_path) = self.current_device.read().await.clone() {
            if let Some(device) = self.devices.read().await.get(&device_path) {
                let _ = device.write_cells(&[]).await;
            }
        }
        
        info!("Display driver stopped");
        Ok(())
    }

    async fn detect_devices(&self) -> Result<Vec<crate::config::BrailleDevice>> {
        // In reality, would scan serial/USB ports for braille displays
        // For now, return mock devices
        Ok(vec![
            crate::config::BrailleDevice {
                name: "Mock Braille Display".to_string(),
                path: "/dev/ttyUSB0".to_string(),
                cells: 40,
                cursor_routing: true,
                status_cells: true,
                vendor_id: Some(0x1234),
                product_id: Some(0x5678),
            }
        ])
    }

    async fn open_device(&self, path: &str) -> Result<Box<dyn BrailleDevice>> {
        if let Some(device) = self.devices.read().await.get(path) {
            Ok(Box::new(device.clone()))
        } else {
            Err(a11y_core::A11yError::NotFound(format!("Device not found: {}", path)))
        }
    }

    async fn current_device(&self) -> Option<crate::config::BrailleDevice> {
        if let Some(path) = self.current_device.read().await.clone() {
            self.devices.read().await.get(&path).map(|d| crate::config::BrailleDevice {
                name: d.info().await.name.clone(),
                path: d.info().await.path.clone(),
                cells: d.info().await.cells,
                cursor_routing: d.info().await.cursor_routing,
                status_cells: d.info().await.status_cells,
                vendor_id: d.info().await.vendor_id,
                product_id: d.info().await.product_id,
            })
        } else {
            None
        }
    }
}

/// Mock braille device for testing
struct MockBrailleDevice {
    info: crate::config::BrailleDevice,
    cells: Vec<BrailleCell>,
    cursor_position: Option<u32>,
    cursor_visible: bool,
}

impl MockBrailleDevice {
    fn new(info: crate::config::BrailleDevice) -> Self {
        Self {
            cells: vec![BrailleCell::empty(); info.cells as usize],
            info,
            cursor_position: None,
            cursor_visible: true,
        }
    }
}

#[async_trait::async_trait]
impl BrailleDevice for MockBrailleDevice {
    async fn write_cells(&self, cells: &[BrailleCell]) -> Result<()> {
        debug!("Writing {} cells to braille display", cells.len());
        Ok(())
    }

    async fn set_cursor(&self, position: u32, visible: bool) -> Result<()> {
        debug!("Setting cursor: position={}, visible={}", position, visible);
        Ok(())
    }

    async fn read_keys(&self) -> Result<Vec<BrailleKey>> {
        Ok(vec![])
    }

    async fn info(&self) -> crate::config::BrailleDevice {
        self.info.clone()
    }
}

impl Default for DisplayDriverImpl {
    fn default() -> Self {
        Self::new()
    }
}