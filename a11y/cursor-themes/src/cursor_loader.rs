//! Cursor loader implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use a11y_core::Result;
use crate::types::{CursorTheme, CursorInfo, CursorImage, CursorShape};
use crate::traits::CursorLoader;
use xcursor::parser::parse_xcursor;
use image::{ImageFormat, DynamicImage};
use tracing::{debug, warn};

/// Cursor loader implementation
pub struct CursorLoaderImpl {
    cache: Arc<RwLock<HashMap<String, CursorTheme>>>,
    image_cache: Arc<RwLock<HashMap<String, CursorImage>>>,
}

impl CursorLoaderImpl {
    /// Create a new cursor loader
    pub fn new() -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            image_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Load cursor theme from directory
    pub async fn load_theme_from_dir(&self, dir: &Path) -> Result<CursorTheme> {
        let theme_name = dir.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let cursors_dir = dir.join("cursors");
        if !cursors_dir.exists() {
            return Err(a11y_core::A11yError::NotFound(format!("Cursors directory not found: {:?}", cursors_dir)));
        }

        let mut cursors = HashMap::new();
        let mut sizes = std::collections::HashSet::new();

        // Read cursor files
        if let Ok(entries) = std::fs::read_dir(&cursors_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |ext| ext == "cursor" || ext == "png" || ext == "xbm") {
                    if let Some(cursor_name) = path.file_stem().and_then(|s| s.to_str()) {
                        if let Ok(cursor_info) = self.load_cursor_file(&path, cursor_name).await {
                            sizes.insert(cursor_info.size);
                            cursors.insert(cursor_name.to_string(), cursor_info);
                        }
                    }
                }
            }
        }

        // Check for index.theme file
        let index_file = dir.join("index.theme");
        let (comment, inherits) = if index_file.exists() {
            self.parse_index_theme(&index_file).await?
        } else {
            (None, None)
        };

        let default_size = if sizes.contains(&24) { 24 } else if sizes.contains(&32) { 32 } else { sizes.iter().min().copied().unwrap_or(24) };

        Ok(CursorTheme {
            name: theme_name,
            comment,
            inherits,
            cursors,
            default_size,
            sizes: sizes.into_iter().collect(),
        })
    }

    /// Load cursor file
    async fn load_cursor_file(&self, path: &Path, name: &str) -> Result<CursorInfo> {
        // Try XCursor format first
        if path.extension().map_or(false, |ext| ext == "cursor") {
            return self.load_xcursor(path, name).await;
        }
        
        // Try PNG
        if path.extension().map_or(false, |ext| ext == "png") {
            return self.load_png_cursor(path, name).await;
        }

        Err(a11y_core::A11yError::InvalidInput(format!("Unsupported cursor format: {:?}", path)))
    }

    /// Load XCursor file
    async fn load_xcursor(&self, path: &Path, name: &str) -> Result<CursorInfo> {
        let data = std::fs::read(path)?;
        let cursor = parse_xcursor(&data)
            .map_err(|e| a11y_core::A11yError::Internal(format!("Failed to parse XCursor: {}", e)))?;

        let frame = cursor.frames.first()
            .ok_or_else(|| a11y_core::A11yError::Internal("No frames in cursor".to_string()))?;

        Ok(CursorInfo {
            name: name.to_string(),
            size: frame.width as u32,
            hotspot_x: frame.hotspot_x as u32,
            hotspot_y: frame.hotspot_y as u32,
            delay: frame.delay as u32,
            image_data: Some(frame.pixels_rgba.clone()),
            width: frame.width as u32,
            height: frame.height as u32,
        })
    }

    /// Load PNG cursor
    async fn load_png_cursor(&self, path: &Path, name: &str) -> Result<CursorInfo> {
        let img = image::open(path)
            .map_err(|e| a11y_core::A11yError::Internal(format!("Failed to load PNG: {}", e)))?;

        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();

        // Try to find hotspot from companion file
        let hotspot_file = path.with_extension("hotspot");
        let (hotspot_x, hotspot_y) = if hotspot_file.exists() {
            let content = std::fs::read_to_string(&hotspot_file)?;
            let parts: Vec<&str> = content.split_whitespace().collect();
            if parts.len() >= 2 {
                (parts[0].parse().unwrap_or(width/2), parts[1].parse().unwrap_or(height/2))
            } else {
                (width / 2, height / 2)
            }
        } else {
            (width / 2, height / 2)
        };

        Ok(CursorInfo {
            name: name.to_string(),
            size: width.max(height),
            hotspot_x,
            hotspot_y,
            delay: 0,
            image_data: Some(rgba.into_raw()),
            width,
            height,
        })
    }

    /// Parse index.theme file
    async fn parse_index_theme(&self, path: &Path) -> Result<(Option<String>, Option<String>)> {
        let content = std::fs::read_to_string(path)?;
        let mut comment = None;
        let mut inherits = None;

        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "Comment" => comment = Some(value.trim().to_string()),
                    "Inherits" => inherits = Some(value.trim().to_string()),
                    _ => {}
                }
            }
        }

        Ok((comment, inherits))
    }
}

#[async_trait::async_trait]
impl CursorLoader for CursorLoaderImpl {
    async fn load_theme(&self, path: &str) -> Result<CursorTheme> {
        // Check cache first
        if let Some(theme) = self.cache.read().await.get(path) {
            return Ok(theme.clone());
        }

        let theme = self.load_theme_from_dir(Path::new(path)).await?;
        self.cache.write().await.insert(path.to_string(), theme.clone());
        Ok(theme)
    }

    async fn load_system_themes(&self, dirs: &[String]) -> Result<Vec<CursorTheme>> {
        let mut themes = Vec::new();

        for dir in dirs {
            let expanded = shellexpand::tilde(dir).to_string();
            let path = Path::new(&expanded);
            
            if path.exists() && path.is_dir() {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let theme_path = entry.path();
                        if theme_path.is_dir() {
                            let cursors_dir = theme_path.join("cursors");
                            if cursors_dir.exists() {
                                match self.load_theme_from_dir(&theme_path).await {
                                    Ok(theme) => themes.push(theme),
                                    Err(e) => warn!("Failed to load theme {:?}: {}", theme_path, e),
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(themes)
    }

    async fn get_cursor_image(&self, theme: &str, cursor: &str, size: u32) -> Result<CursorImage> {
        let cache_key = format!("{}::{}:{}", theme, cursor, size);
        
        if let Some(image) = self.image_cache.read().await.get(&cache_key) {
            return Ok(image.clone());
        }

        // Load theme if not cached
        let theme_obj = self.load_theme(theme).await?;
        
        if let Some(cursor_info) = theme_obj.cursors.get(cursor) {
            let image = CursorImage {
                data: cursor_info.image_data.clone().unwrap_or_default(),
                width: cursor_info.width,
                height: cursor_info.height,
                hotspot_x: cursor_info.hotspot_x,
                hotspot_y: cursor_info.hotspot_y,
                delay: cursor_info.delay,
            };
            
            self.image_cache.write().await.insert(cache_key, image.clone());
            Ok(image)
        } else {
            Err(a11y_core::A11yError::NotFound(format!("Cursor {} not found in theme {}", cursor, theme)))
        }
    }

    async fn get_cursor_for_shape(&self, shape: CursorShape, size: u32) -> Result<CursorImage> {
        // Map shape to standard cursor name
        let cursor_name = match shape {
            CursorShape::Default => "default",
            CursorShape::ContextMenu => "context-menu",
            CursorShape::Help => "help",
            CursorShape::Pointer => "pointer",
            CursorShape::Progress => "progress",
            CursorShape::Wait => "wait",
            CursorShape::Cell => "cell",
            CursorShape::Crosshair => "crosshair",
            CursorShape::Text => "text",
            CursorShape::VerticalText => "vertical-text",
            CursorShape::Alias => "alias",
            CursorShape::Copy => "copy",
            CursorShape::Move => "move",
            CursorShape::NoDrop => "no-drop",
            CursorShape::NotAllowed => "not-allowed",
            CursorShape::Grab => "grab",
            CursorShape::Grabbing => "grabbing",
            CursorShape::AllScroll => "all-scroll",
            CursorShape::ColResize => "col-resize",
            CursorShape::RowResize => "row-resize",
            CursorShape::NResize => "n-resize",
            CursorShape::EResize => "e-resize",
            CursorShape::SResize => "s-resize",
            CursorShape::WResize => "w-resize",
            CursorShape::NeResize => "ne-resize",
            CursorShape::NwResize => "nw-resize",
            CursorShape::SeResize => "se-resize",
            CursorShape::SwResize => "sw-resize",
            CursorShape::NsResize => "ns-resize",
            CursorShape::EwResize => "ew-resize",
            CursorShape::NeswResize => "nesw-resize",
            CursorShape::NwseResize => "nwse-resize",
            CursorShape::ZoomIn => "zoom-in",
            CursorShape::ZoomOut => "zoom-out",
            CursorShape::Custom(name) => &name,
        };

        // Try to load from default theme
        self.get_cursor_image("DMZ-White", cursor_name, size).await
    }
}

impl Default for CursorLoaderImpl {
    fn default() -> Self {
        Self::new()
    }
}