//! GTK-based on-screen keyboard

#[cfg(feature = "gtk")]
use gtk4::prelude::*;
#[cfg(feature = "gtk")]
use gtk4::{Application, ApplicationWindow, Box as GtkBox, Button, Label, Grid, ScrolledWindow, Orientation, Align, PolicyType};
#[cfg(feature = "gtk")]
use gtk4_layer_schannel::LayerShell;
#[cfg(feature = "gtk")]
use std::sync::Arc;
#[cfg(feature = "gtk")]
use tokio::sync::RwLock;
#[cfg(feature = "gtk")]
use a11y_core::Result;
#[cfg(feature = "gtk")]
use crate::virtual_keyboard::VirtualKeyboard;
#[cfg(feature = "gtk")]
use crate::key_handler::KeyHandler;
#[cfg(feature = "gtk")]
use crate::key_layout::KeyLayoutManager;
#[cfg(feature = "gtk")]
use crate::types::{RuntimeKeyLayout, RuntimeKeyRow, RuntimeKeyDefinition, KeyType, KeyAction, KeyboardState, Rectangle, PanelPosition};
#[cfg(feature = "gtk")]
use crate::config::VisualConfig;
#[cfg(feature = "gtk")]
use tracing::{debug, info};

/// GTK-based on-screen keyboard
#[cfg(feature = "gtk")]
pub struct GtkKeyboard {
    config: Arc<RwLock<crate::config::GtkConfig>>,
    keyboard: Arc<VirtualKeyboard>,
    key_handler: Arc<KeyHandler>,
    layout_manager: Arc<KeyLayoutManager>,
    app: Option<Application>,
    window: Option<ApplicationWindow>,
    keyboard_grid: Option<Grid>,
    running: Arc<RwLock<bool>>,
}

#[cfg(feature = "gtk")]
impl GtkKeyboard {
    /// Create a new GTK keyboard
    pub async fn new(
        config: crate::config::GtkConfig,
        keyboard: Arc<VirtualKeyboard>,
        key_handler: Arc<KeyHandler>,
    ) -> Result<Self> {
        let layout_manager = keyboard.layout_manager();
        
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            keyboard,
            key_handler,
            layout_manager,
            app: None,
            window: None,
            keyboard_grid: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Start the GTK keyboard
    pub async fn start(&mut self) -> Result<()> {
        *self.running.write().await = true;
        
        // Initialize GTK application
        let app = Application::builder()
            .application_id("org.rustos.OnScreenKeyboard")
            .build();
        
        app.connect_activate(glib::clone!(@weak self as this => move |app| {
            this.create_window(app);
        }));
        
        self.app = Some(app);
        
        // Run GTK in background
        let running = self.running.clone();
        tokio::spawn(async move {
            // Note: In reality, GTK needs to run on the main thread
            // This is a simplified version
        });
        
        info!("GTK keyboard started");
        Ok(())
    }

    /// Stop the GTK keyboard
    pub async fn stop(&mut self) -> Result<()> {
        *self.running.write().await = false;
        
        if let Some(window) = &self.window {
            window.close();
        }
        
        if let Some(app) = &self.app {
            app.quit();
        }
        
        info!("GTK keyboard stopped");
        Ok(())
    }

    /// Create the keyboard window
    fn create_window(&self, app: &Application) {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("On-Screen Keyboard")
            .decorated(false)
            .resizable(false)
            .build();
        
        // Set up layer shell
        LayerShell::init_for_window(&window);
        LayerShell::set_layer(&window, gtk4_layer_shell::Layer::Overlay);
        LayerShell::set_anchor(&window, gtk4_layer_shell::Edge::Bottom, true);
        LayerShell::set_anchor(&window, gtk4_layer_shell::Edge::Left, true);
        LayerShell::set_anchor(&window, gtk4_layer_shell::Edge::Right, true);
        LayerShell::set_keyboard_mode(&window, gtk4_layer_shell::KeyboardMode::Exclusive);
        
        // Create keyboard UI
        let grid = self.create_keyboard_grid().await;
        window.set_child(Some(&grid));
        
        self.window = Some(window.clone());
        self.keyboard_grid = Some(grid);
        
        // Connect to keyboard state changes
        let keyboard = self.keyboard.clone();
        let window_clone = window.clone();
        keyboard.on_state_change(Box::new(move |state| {
            match state {
                KeyboardState::Visible | KeyboardState::Showing => {
                    window_clone.present();
                }
                KeyboardState::Hidden | KeyboardState::Hiding => {
                    window_clone.hide();
                }
            }
        }));
        
        window.present();
    }

    /// Create keyboard grid
    async fn create_keyboard_grid(&self) -> Grid {
        let grid = Grid::new();
        grid.set_row_homogeneous(false);
        grid.set_column_homogeneous(false);
        grid.set_row_spacing(4);
        grid.set_column_spacing(4);
        grid.set_margin_top(8);
        grid.set_margin_bottom(8);
        grid.set_margin_start(8);
        grid.set_margin_end(8);
        
        // Get current layout
        let layout = self.layout_manager.current_layout().await;
        let visual = self.config.read().await.visual.clone(); // Would need to add visual to GtkConfig
        
        // Build rows
        for (row_idx, row) in layout.rows.iter().enumerate() {
            for (col_idx, key) in row.keys.iter().enumerate() {
                let button = self.create_key_button(key, &visual).await;
                grid.attach(&button, col_idx as i32, row_idx as i32, 1, 1);
            }
        }
        
        grid
    }

    /// Create a key button
    async fn create_key_button(&self, key: &RuntimeKeyDefinition, visual: &VisualConfig) -> Button {
        let button = Button::new();
        button.set_hexpand(true);
        button.set_vexpand(true);
        button.set_can_focus(false);
        
        // Set label
        let label = Label::new(Some(&key.label));
        label.set_xalign(0.5);
        label.set_yalign(0.5);
        button.set_child(Some(&label));
        
        // Apply styling based on key type
        let style_class = match key.key_type {
            KeyType::Modifier => "key-modifier",
            KeyType::Special => "key-special",
            KeyType::Function => "key-function",
            KeyType::Navigation => "key-navigation",
            KeyType::Symbol => "key-symbol",
            KeyType::Numeric => "key-numeric",
            KeyType::Space => "key-space",
            _ => "key-character",
        };
        button.add_css_class(style_class);
        
        // Set size
        let key_size = 48.0 * visual.key_size;
        button.set_size_request((key_size * key.bounds.width as f32) as i32, key_size as i32);
        
        // Connect click handler
        let key_handler = self.key_handler.clone();
        let key_def = key.clone();
        button.connect_clicked(move |_| {
            let key_handler = key_handler.clone();
            let key_def = key_def.clone();
            
            let event = crate::types::KeyEvent {
                code: key_def.code.clone(),
                label: key_def.label.clone(),
                modifiers: vec![],
                key_type: key_def.key_type,
                is_repeat: false,
                timestamp: current_timestamp(),
            };
            
            tokio::spawn(async move {
                let _ = key_handler.handle_key_press(event.clone()).await;
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                let _ = key_handler.handle_key_release(event).await;
            });
        });
        
        // Connect long press for alternatives
        if !key.alternatives.is_empty() {
            let gesture = gtk4::GestureLongPress::new();
            let key_handler = self.key_handler.clone();
            let key_def = key.clone();
            gesture.connect_pressed(move |_, _, _| {
                // Show alternatives popup
                debug!("Long press on key: {}", key_def.code);
            });
            button.add_controller(gesture);
        }
        
        button
    }

    /// Update keyboard layout
    pub async fn update_layout(&self) -> Result<()> {
        if let Some(grid) = &self.keyboard_grid {
            // Remove all children
            while let Some(child) = grid.first_child() {
                grid.remove(&child);
            }
            
            // Rebuild with new layout
            let layout = self.layout_manager.current_layout().await;
            let visual = self.config.read().await.visual.clone();
            
            for (row_idx, row) in layout.rows.iter().enumerate() {
                for (col_idx, key) in row.keys.iter().enumerate() {
                    let button = self.create_key_button(key, &visual).await;
                    grid.attach(&button, col_idx as i32, row_idx as i32, 1, 1);
                }
            }
            
            grid.queue_draw();
        }
        Ok(())
    }

    /// Apply visual settings
    pub async fn apply_visual(&self, visual: &VisualConfig) -> Result<()> {
        // Update CSS
        if let Some(window) = &self.window {
            // Would apply CSS classes based on theme
        }
        Ok(())
    }
}

#[cfg(feature = "gtk")]
fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// Stub for when GTK is not enabled
#[cfg(not(feature = "gtk"))]
pub struct GtkKeyboard;

#[cfg(not(feature = "gtk"))]
impl GtkKeyboard {
    pub async fn new(
        _config: crate::config::GtkConfig,
        _keyboard: Arc<VirtualKeyboard>,
        _key_handler: Arc<KeyHandler>,
    ) -> Result<Self> {
        Err(a11y_core::A11yError::FeatureDisabled("gtk".to_string()))
    }

    pub async fn start(&mut self) -> Result<()> { Ok(()) }
    pub async fn stop(&mut self) -> Result<()> { Ok(()) }
}