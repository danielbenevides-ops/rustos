//! Utility functions for accessibility subsystem

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{debug, warn};

use crate::{A11yError, Result};

/// Get current timestamp in milliseconds
pub fn timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Get current timestamp in seconds
pub fn timestamp_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Format duration as human-readable string
pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else if secs < 86400 {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}d {}h", secs / 86400, (secs % 86400) / 3600)
    }
}

/// Parse human-readable duration
pub fn parse_duration(s: &str) -> Result<Duration> {
    let s = s.trim().to_lowercase();

    if s.ends_with("ms") {
        let ms: u64 = s[..s.len()-2].trim().parse()?;
        return Ok(Duration::from_millis(ms));
    }
    if s.ends_with('s') && !s.ends_with("ms") {
        let secs: u64 = s[..s.len()-1].trim().parse()?;
        return Ok(Duration::from_secs(secs));
    }
    if s.ends_with('m') {
        let mins: u64 = s[..s.len()-1].trim().parse()?;
        return Ok(Duration::from_secs(mins * 60));
    }
    if s.ends_with('h') {
        let hours: u64 = s[..s.len()-1].trim().parse()?;
        return Ok(Duration::from_secs(hours * 3600));
    }
    if s.ends_with('d') {
        let days: u64 = s[..s.len()-1].trim().parse()?;
        return Ok(Duration::from_secs(days * 86400));
    }

    // Default to seconds
    let secs: u64 = s.parse()?;
    Ok(Duration::from_secs(secs))
}

/// Expand tilde in path
pub fn expand_tilde(path: &str) -> PathBuf {
    if path.starts_with("~/") || path == "~" {
        if let Some(home) = dirs::home_dir() {
            return home.join(&path[2..]);
        }
    }
    PathBuf::from(path)
}

/// Find executable in PATH
pub fn find_executable(name: &str) -> Option<PathBuf> {
    if let Ok(path) = Command::new("which").arg(name).output() {
        if path.status.success() {
            return Some(PathBuf::from(String::from_utf8_lossy(&path.stdout).trim()));
        }
    }

    // Check common locations
    let common_paths = [
        "/usr/bin",
        "/usr/local/bin",
        "/bin",
        "/opt/bin",
        "~/.local/bin",
        "~/.cargo/bin",
    ];

    for dir in common_paths {
        let path = expand_tilde(dir).join(name);
        if path.exists() {
            return Some(path);
        }
    }

    None
}

/// Run command and capture output
pub fn run_command(cmd: &str, args: &[&str]) -> Result<CommandOutput> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| A11yError::Internal(format!("Failed to run command: {}", e)))?;

    Ok(CommandOutput {
        status: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

/// Command output
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.status == 0
    }

    pub fn stdout_trimmed(&self) -> &str {
        self.stdout.trim()
    }

    pub fn stderr_trimmed(&self) -> &str {
        self.stderr.trim()
    }
}

/// Parse keybinding string (e.g., "Super+Alt+S")
pub fn parse_keybinding(binding: &str) -> Result<Keybinding> {
    let parts: Vec<&str> = binding.split('+').collect();
    let mut modifiers = Vec::new();
    let mut key = None;

    for part in parts {
        let part = part.trim().to_lowercase();
        match part.as_str() {
            "super" | "mod4" | "cmd" | "meta" => modifiers.push(Modifier::Super),
            "alt" | "mod1" => modifiers.push(Modifier::Alt),
            "control" | "ctrl" | "mod2" => modifiers.push(Modifier::Control),
            "shift" | "mod3" => modifiers.push(Modifier::Shift),
            "hyper" | "mod5" => modifiers.push(Modifier::Hyper),
            _ => {
                if key.is_none() {
                    key = Some(part.to_string());
                } else {
                    return Err(A11yError::Config(format!("Multiple keys in binding: {}", binding)));
                }
            }
        }
    }

    let key = key.ok_or_else(|| A11yError::Config(format!("No key in binding: {}", binding)))?;

    Ok(Keybinding { modifiers, key })
}

/// Keybinding representation
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Keybinding {
    pub modifiers: Vec<Modifier>,
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Modifier {
    Super,
    Alt,
    Control,
    Shift,
    Hyper,
}

impl Keybinding {
    pub fn to_string(&self) -> String {
        let mut parts: Vec<String> = self.modifiers.iter().map(|m| match m {
            Modifier::Super => "Super",
            Modifier::Alt => "Alt",
            Modifier::Control => "Control",
            Modifier::Shift => "Shift",
            Modifier::Hyper => "Hyper",
        }.to_string()).collect();
        parts.push(self.key.clone());
        parts.join("+")
    }

    pub fn matches(&self, other: &Keybinding) -> bool {
        self.modifiers == other.modifiers && self.key == other.key
    }
}

/// Generate unique ID
pub fn generate_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Generate short ID
pub fn generate_short_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:x}", nanos)
}

/// Debounce function calls
pub struct Debouncer {
    delay: Duration,
    last_call: std::sync::Mutex<Option<SystemTime>>,
}

impl Debouncer {
    pub fn new(delay: Duration) -> Self {
        Self {
            delay,
            last_call: std::sync::Mutex::new(None),
        }
    }

    pub fn should_call(&self) -> bool {
        let mut last = self.last_call.lock().unwrap();
        let now = SystemTime::now();

        if let Some(last_time) = *last {
            if now.duration_since(last_time).unwrap_or_default() >= self.delay {
                *last = Some(now);
                true
            } else {
                false
            }
        } else {
            *last = Some(now);
            true
        }
    }

    pub fn reset(&self) {
        *self.last_call.lock().unwrap() = None;
    }
}

/// Throttle function calls
pub struct Throttler {
    interval: Duration,
    last_call: std::sync::Mutex<Option<SystemTime>>,
}

impl Throttler {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_call: std::sync::Mutex::new(None),
        }
    }

    pub fn should_call(&self) -> bool {
        let mut last = self.last_call.lock().unwrap();
        let now = SystemTime::now();

        if let Some(last_time) = *last {
            if now.duration_since(last_time).unwrap_or_default() >= self.interval {
                *last = Some(now);
                true
            } else {
                false
            }
        } else {
            *last = Some(now);
            true
        }
    }
}

/// LRU Cache
pub struct LruCache<K, V> {
    capacity: usize,
    map: std::sync::Mutex<HashMap<K, (V, usize)>>,
    access_counter: std::sync::atomic::AtomicUsize,
}

impl<K: Eq + std::hash::Hash + Clone, V: Clone> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            map: std::sync::Mutex::new(HashMap::new()),
            access_counter: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    pub fn get(&self, key: &K) -> Option<V> {
        let mut map = self.map.lock().unwrap();
        if let Some((value, _)) = map.get_mut(key) {
            let counter = self.access_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            *map.get_mut(key).unwrap().1 = counter;
            Some(value.clone())
        } else {
            None
        }
    }

    pub fn insert(&self, key: K, value: V) {
        let mut map = self.map.lock().unwrap();

        if map.len() >= self.capacity && !map.contains_key(&key) {
            // Evict LRU
            let lru_key = map.iter()
                .min_by_key(|(_, (_, counter))| *counter)
                .map(|(k, _)| k.clone());

            if let Some(k) = lru_key {
                map.remove(&k);
            }
        }

        let counter = self.access_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        map.insert(key, (value, counter));
    }

    pub fn remove(&self, key: &K) -> Option<V> {
        self.map.lock().unwrap().remove(key).map(|(v, _)| v)
    }

    pub fn clear(&self) {
        self.map.lock().unwrap().clear();
    }

    pub fn len(&self) -> usize {
        self.map.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.lock().unwrap().is_empty()
    }
}

/// Color utilities
pub mod color {
    use crate::types::Color;

    pub fn hex_to_color(hex: &str) -> Option<Color> {
        let hex = hex.trim_start_matches('#');
        if hex.len() != 6 && hex.len() != 8 {
            return None;
        }

        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;

        Some(Color::rgb(r, g, b))
    }

    pub fn color_to_hex(color: &Color) -> String {
        format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
    }

    pub fn lerp_color(a: &Color, b: &Color, t: f32) -> Color {
        Color::rgb(
            (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
            (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
            (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
        )
    }

    pub fn contrast_ratio(fg: &Color, bg: &Color) -> f32 {
        fn luminance(c: &Color) -> f32 {
            let r = srgb_to_linear(c.r as f32 / 255.0);
            let g = srgb_to_linear(c.g as f32 / 255.0);
            let b = srgb_to_linear(c.b as f32 / 255.0);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }

        fn srgb_to_linear(c: f32) -> f32 {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }

        let l1 = luminance(fg);
        let l2 = luminance(bg);

        if l1 > l2 {
            (l1 + 0.05) / (l2 + 0.05)
        } else {
            (l2 + 0.05) / (l1 + 0.05)
        }
    }

    pub fn meets_wcag_contrast(fg: &Color, bg: &Color, level: crate::config::WcagLevel, large_text: bool) -> bool {
        let ratio = contrast_ratio(fg, bg);
        let required = match (level, large_text) {
            (crate::config::WcagLevel::A, false) => 3.0,
            (crate::config::WcagLevel::A, true) => 3.0,
            (crate::config::WcagLevel::AA, false) => 4.5,
            (crate::config::WcagLevel::AA, true) => 3.0,
            (crate::config::WcagLevel::AAA, false) => 7.0,
            (crate::config::WcagLevel::AAA, true) => 4.5,
        };
        ratio >= required
    }
}

/// String utilities
pub mod string {
    pub fn truncate(s: &str, max_len: usize) -> String {
        if s.len() <= max_len {
            s.to_string()
        } else if max_len <= 3 {
            "...".to_string()
        } else {
            format!("{}...", &s[..max_len - 3])
        }
    }

    pub fn ellipsize(s: &str, max_len: usize) -> String {
        if s.len() <= max_len {
            s.to_string()
        } else {
            let half = (max_len - 3) / 2;
            format!("{}...{}", &s[..half], &s[s.len() - half..])
        }
    }

    pub fn sanitize_filename(s: &str) -> String {
        s.chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                c if c.is_control() => '_',
                c => c,
            })
            .collect()
    }

    pub fn camel_to_snake(s: &str) -> String {
        let mut result = String::new();
        for (i, c) in s.chars().enumerate() {
            if c.is_uppercase() {
                if i > 0 {
                    result.push('_');
                }
                result.push(c.to_lowercase().next().unwrap());
            } else {
                result.push(c);
            }
        }
        result
    }

    pub fn snake_to_camel(s: &str) -> String {
        let mut result = String::new();
        let mut capitalize = false;
        for c in s.chars() {
            if c == '_' {
                capitalize = true;
            } else if capitalize {
                result.push(c.to_uppercase().next().unwrap());
                capitalize = false;
            } else {
                result.push(c);
            }
        }
        result
    }
}

/// File utilities
pub mod file {
    use super::*;
    use tokio::fs;

    pub async fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
        let content = fs::read_to_string(path).await?;
        Ok(serde_json::from_str(&content)?)
    }

    pub async fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
        let content = serde_json::to_string_pretty(value)?;
        fs::write(path, content).await?;
        Ok(())
    }

    pub async fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
        let content = fs::read_to_string(path).await?;
        Ok(toml::from_str(&content)?)
    }

    pub async fn write_toml<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
        let content = toml::to_string_pretty(value)?;
        fs::write(path, content).await?;
        Ok(())
    }

    pub async fn ensure_dir(path: &Path) -> Result<()> {
        if !path.exists() {
            fs::create_dir_all(path).await?;
        }
        Ok(())
    }

    pub async fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
        ensure_dir(dst).await?;
        let mut entries = fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());
            if src_path.is_dir() {
                copy_dir(&src_path, &dst_path).await?;
            } else {
                fs::copy(&src_path, &dst_path).await?;
            }
        }
        Ok(())
    }
}

/// Async utilities
pub mod async_util {
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use tokio::time::{sleep, Duration};

    pub fn timeout<F, T>(duration: Duration, future: F) -> Timeout<F>
    where
        F: Future<Output = T>,
    {
        Timeout { duration, future: Some(future) }
    }

    pub struct Timeout<F> {
        duration: Duration,
        future: Option<F>,
    }

    impl<F: Future> Future for Timeout<F> {
        type Output = Result<F::Output, tokio::time::error::Elapsed>;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            if let Some(future) = self.future.as_mut() {
                match Future::poll(Pin::new(future), cx) {
                    Poll::Ready(result) => {
                        self.future = None;
                        Poll::Ready(Ok(result))
                    }
                    Poll::Pending => {
                        // Start timeout timer
                        let sleep = sleep(self.duration);
                        tokio::pin!(sleep);
                        match sleep.poll(cx) {
                            Poll::Ready(_) => Poll::Ready(Err(tokio::time::error::Elapsed::new())),
                            Poll::Pending => Poll::Pending,
                        }
                    }
                }
            } else {
                Poll::Ready(Err(tokio::time::error::Elapsed::new()))
            }
        }
    }

    pub async fn retry<F, Fut, T, E>(mut f: F, max_attempts: u32, delay: Duration) -> Result<T, E>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, E>>,
        E: std::fmt::Debug,
    {
        let mut last_err = None;
        for attempt in 1..=max_attempts {
            match f().await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    last_err = Some(e);
                    if attempt < max_attempts {
                        sleep(delay).await;
                    }
                }
            }
        }
        Err(last_err.unwrap())
    }
}