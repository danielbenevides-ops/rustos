//! Magnifier configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{WaylandConfig, KeybindingConfig};

/// Magnifier configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagnifierConfig {
    /// Engine configuration
    pub engine: EngineConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// wl-magnifier protocol configuration
    pub wl_magnifier: WlMagnifierConfig,
    /// Magnus compatibility configuration
    pub magnus: MagnusConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
    /// Visual settings
    pub visual: VisualConfig,
    /// Tracking settings
    pub tracking: TrackingConfig,
}

/// Engine configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    /// Initial zoom level
    pub initial_zoom: f32,
    /// Minimum zoom level
    pub min_zoom: f32,
    /// Maximum zoom level
    pub max_zoom: f32,
    /// Zoom step for keyboard shortcuts
    pub zoom_step: f32,
    /// Smooth zoom animation
    pub smooth_zoom: bool,
    /// Animation duration (ms)
    pub animation_duration: u32,
    /// Rendering backend
    pub backend: RenderBackend,
    /// Use hardware acceleration
    pub hardware_acceleration: bool,
    /// Frame rate limit
    pub max_fps: u32,
}

/// Rendering backend
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenderBackend {
    /// Vulkan (via wgpu)
    Vulkan,
    /// OpenGL
    OpenGL,
    /// Software rendering
    Software,
    /// Auto-detect
    Auto,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            initial_zoom: 1.0,
            min_zoom: 1.0,
            max_zoom: 32.0,
            zoom_step: 0.25,
            smooth_zoom: true,
            animation_duration: 200,
            backend: RenderBackend::Auto,
            hardware_acceleration: true,
            max_fps: 60,
        }
    }
}

/// wl-magnifier protocol configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WlMagnifierConfig {
    /// Enable wl-magnifier protocol
    pub enabled: bool,
    /// Magnifier region follows cursor
    pub follow_cursor: bool,
    /// Magnifier region follows keyboard focus
    pub follow_focus: bool,
    /// Magnifier region follows text caret
    pub follow_caret: bool,
    /// Source output (monitor) name
    pub source_output: Option<String>,
    /// Magnifier window width
    pub width: u32,
    /// Magnifier window height
    pub height: u32,
    /// Magnifier window position
    pub position: Option<(i32, i32)>,
}

impl Default for WlMagnifierConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            follow_cursor: true,
            follow_focus: true,
            follow_caret: true,
            source_output: None,
            width: 800,
            height: 600,
            position: None,
        }
    }
}

/// Magnus compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagnusConfig {
    /// Enable Magnus compatibility
    pub enabled: bool,
    /// Magnus configuration directory
    pub config_dir: Option<String>,
    /// Use Magnus keybindings
    pub use_magnus_keybindings: bool,
    /// Migrate settings from Magnus
    pub migrate_settings: bool,
}

impl Default for MagnusConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_magnus_keybindings: true,
            migrate_settings: true,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable magnifier on startup
    pub enabled: bool,
    /// Start minimized
    pub start_minimized: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            start_minimized: false,
            autostart: true,
            debug: false,
            config_path: None,
        }
    }
}

/// Visual settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualConfig {
    /// Color filter mode
    pub color_filter: ColorFilterMode,
    /// Custom color matrix (for color blindness)
    pub color_matrix: Option<[f32; 20]>,
    /// Invert colors
    pub invert_colors: bool,
    /// High contrast mode
    pub high_contrast: bool,
    /// Contrast level (0.0 - 2.0)
    pub contrast: f32,
    /// Brightness level (0.0 - 2.0)
    pub brightness: f32,
    /// Crosshair at cursor
    pub crosshair: bool,
    /// Crosshair color (RGBA)
    pub crosshair_color: [f32; 4],
    /// Crosshair size
    pub crosshair_size: u32,
    /// Show magnification border
    pub show_border: bool,
    /// Border color (RGBA)
    pub border_color: [f32; 4],
    /// Border width
    pub border_width: u32,
    /// Smoothing filter
    pub smoothing: SmoothingFilter,
}

/// Color filter mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorFilterMode {
    /// No filter
    None,
    /// Grayscale
    Grayscale,
    /// Invert
    Invert,
    /// Protanopia (red-blind)
    Protanopia,
    /// Deuteranopia (green-blind)
    Deuteranopia,
    /// Tritanopia (blue-blind)
    Tritanopia,
    /// Custom matrix
    Custom,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            color_filter: ColorFilterMode::None,
            color_matrix: None,
            invert_colors: false,
            high_contrast: false,
            contrast: 1.0,
            brightness: 1.0,
            crosshair: false,
            crosshair_color: [1.0, 1.0, 1.0, 1.0],
            crosshair_size: 20,
            show_border: true,
            border_color: [0.0, 0.5, 1.0, 1.0],
            border_width: 2,
            smoothing: SmoothingFilter::Linear,
        }
    }
}

/// Smoothing filter
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmoothingFilter {
    /// Nearest neighbor (pixelated)
    Nearest,
    /// Bilinear
    Linear,
    /// Bicubic
    Cubic,
    /// Lanczos
    Lanczos,
}

/// Tracking settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackingConfig {
    /// Follow mouse cursor
    pub follow_mouse: bool,
    /// Follow keyboard focus
    pub follow_focus: bool,
    /// Follow text caret
    pub follow_caret: bool,
    /// Tracking speed (0.0 - 1.0)
    pub speed: f32,
    /// Edge behavior
    pub edge_behavior: EdgeBehavior,
    /// Margin around tracked object (pixels)
    pub margin: u32,
    /// Lock to current window
    pub lock_to_window: bool,
}

impl Default for TrackingConfig {
    fn default() -> Self {
        Self {
            follow_mouse: true,
            follow_focus: true,
            follow_caret: true,
            speed: 1.0,
            edge_behavior: EdgeBehavior::Clamp,
            margin: 50,
            lock_to_window: false,
        }
    }
}

/// Edge behavior when magnifier reaches screen edge
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeBehavior {
    /// Clamp to edge
    Clamp,
    /// Wrap around
    Wrap,
    /// Stop tracking
    Stop,
    /// Pan screen
    Pan,
}

impl Default for MagnifierConfig {
    fn default() -> Self {
        Self {
            engine: EngineConfig::default(),
            wayland: WaylandConfig::default(),
            wl_magnifier: WlMagnifierConfig::default(),
            magnus: MagnusConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
            visual: VisualConfig::default(),
            tracking: TrackingConfig::default(),
        }
    }
}