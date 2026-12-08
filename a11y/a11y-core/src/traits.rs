//! Core traits for accessibility services

use async_trait::async_trait;
use std::collections::HashMap;

use crate::{A11yError, Result};
use crate::types::*;
use crate::events::{A11yEvent, EventFilter, EventHandler};

/// Core service trait for all accessibility services
#[async_trait]
pub trait A11yService: Send + Sync {
    /// Service name
    fn name(&self) -> &str;

    /// Service version
    fn version(&self) -> &str;

    /// Service description
    fn description(&self) -> &str;

    /// Initialize the service
    async fn initialize(&mut self) -> Result<()>;

    /// Start the service
    async fn start(&mut self) -> Result<()>;

    /// Stop the service
    async fn stop(&mut self) -> Result<()>;

    /// Check if service is running
    fn is_running(&self) -> bool;

    /// Get service health status
    async fn health_check(&self) -> Result<ServiceHealth>;

    /// Get service configuration schema
    fn config_schema(&self) -> serde_json::Value;

    /// Update service configuration
    async fn update_config(&mut self, config: serde_json::Value) -> Result<()>;

    /// Get event filter for this service
    fn event_filter(&self) -> EventFilter;

    /// Handle an event
    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()>;
}

/// Service health status
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceHealth {
    pub healthy: bool,
    pub status: String,
    pub details: HashMap<String, String>,
    pub last_check: u64,
}

impl ServiceHealth {
    pub fn healthy(status: impl Into<String>) -> Self {
        Self {
            healthy: true,
            status: status.into(),
            details: HashMap::new(),
            last_check: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }

    pub fn unhealthy(status: impl Into<String>, details: HashMap<String, String>) -> Self {
        Self {
            healthy: false,
            status: status.into(),
            details,
            last_check: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }
}

/// Service registry for managing accessibility services
pub trait ServiceRegistry: Send + Sync {
    /// Register a service
    fn register(&self, service: Box<dyn A11yService>) -> Result<()>;

    /// Unregister a service
    fn unregister(&self, name: &str) -> Result<()>;

    /// Get a service by name
    fn get(&self, name: &str) -> Option<Box<dyn A11yService>>;

    /// Get all registered services
    fn list(&self) -> Vec<String>;

    /// Check if a service is registered
    fn has(&self, name: &str) -> bool;

    /// Get service count
    fn count(&self) -> usize;
}

/// Screen reader trait
#[async_trait]
pub trait ScreenReader: A11yService {
    /// Speak text
    async fn speak(&self, text: &str, interrupt: bool) -> Result<()>;

    /// Stop speaking
    async fn stop_speech(&self) -> Result<()>;

    /// Set speech rate
    async fn set_rate(&self, rate: f32) -> Result<()>;

    /// Set speech pitch
    async fn set_pitch(&self, pitch: f32) -> Result<()>;

    /// Set speech volume
    async fn set_volume(&self, volume: f32) -> Result<()>;

    /// Set voice
    async fn set_voice(&self, voice: &str) -> Result<()>;

    /// Set language
    async fn set_language(&self, lang: &str) -> Result<()>;

    /// Get available voices
    async fn get_voices(&self) -> Result<Vec<VoiceInfo>>;

    /// Announce focus change
    async fn announce_focus(&self, event: &FocusEvent) -> Result<()>;

    /// Announce caret movement
    async fn announce_caret(&self, event: &CaretEvent) -> Result<()>;

    /// Start say-all
    async fn say_all(&self, root_id: &str) -> Result<()>;

    /// Stop say-all
    async fn stop_say_all(&self) -> Result<()>;

    /// Enable/disable braille output
    async fn set_braille_output(&self, enabled: bool) -> Result<()>;

    /// Set verbosity
    async fn set_verbosity(&self, verbosity: VerbosityLevel) -> Result<()>;

    /// Get current focus
    async fn get_focus(&self) -> Result<Option<AccessibleInfo>>;
}

/// Voice info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub language: String,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub variant: Option<String>,
}

/// Verbosity level
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VerbosityLevel {
    Minimal,
    Low,
    Medium,
    High,
    Verbose,
}

/// Magnifier trait
#[async_trait]
pub trait Magnifier: A11yService {
    /// Set zoom level
    async fn set_zoom(&self, zoom: f32) -> Result<()>;

    /// Get current zoom
    async fn get_zoom(&self) -> Result<f32>;

    /// Zoom in
    async fn zoom_in(&self) -> Result<()>;

    /// Zoom out
    async fn zoom_out(&self) -> Result<()>;

    /// Reset zoom
    async fn reset_zoom(&self) -> Result<()>;

    /// Set position
    async fn set_position(&self, x: i32, y: i32) -> Result<()>;

    /// Get position
    async fn get_position(&self) -> Result<(i32, i32)>;

    /// Set mode
    async fn set_mode(&self, mode: MagnifierMode) -> Result<()>;

    /// Get mode
    async fn get_mode(&self) -> Result<MagnifierMode>;

    /// Set follow mode
    async fn set_follow_mode(&self, mode: FollowMode) -> Result<()>;

    /// Get follow mode
    async fn get_follow_mode(&self) -> Result<FollowMode>;

    /// Enable/disable crosshair
    async fn set_crosshair(&self, enabled: bool) -> Result<()>;

    /// Enable/disable lens
    async fn set_lens(&self, enabled: bool) -> Result<()>;

    /// Set color enhancement
    async fn set_color_enhancement(&self, enhancement: ColorEnhancement) -> Result<()>;

    /// Pan
    async fn pan(&self, dx: i32, dy: i32) -> Result<()>;
}

/// Magnifier mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MagnifierMode {
    Fullscreen,
    Lens,
    Docked,
    FollowMouse,
}

/// Follow mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FollowMode {
    Mouse,
    Focus,
    Caret,
    None,
}

/// Color enhancement
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ColorEnhancement {
    pub invert: bool,
    pub high_contrast: bool,
    pub grayscale: bool,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
}

/// On-screen keyboard trait
#[async_trait]
pub trait OnscreenKeyboard: A11yService {
    /// Show keyboard
    async fn show(&self) -> Result<()>;

    /// Hide keyboard
    async fn hide(&self) -> Result<()>;

    /// Toggle visibility
    async fn toggle(&self) -> Result<()>;

    /// Check if visible
    async fn is_visible(&self) -> Result<bool>;

    /// Set layout
    async fn set_layout(&self, layout: &str) -> Result<()>;

    /// Get current layout
    async fn get_layout(&self) -> Result<String>;

    /// Set theme
    async fn set_theme(&self, theme: KeyboardTheme) -> Result<()>;

    /// Get theme
    async fn get_theme(&self) -> Result<KeyboardTheme>;

    /// Set position
    async fn set_position(&self, position: KeyboardPosition) -> Result<()>;

    /// Set size
    async fn set_size(&self, size: KeyboardSize) -> Result<()>;

    /// Simulate key press
    async fn key_press(&self, key: &str, modifiers: &[&str]) -> Result<()>;

    /// Enable/disable word prediction
    async fn set_word_prediction(&self, enabled: bool) -> Result<()>;

    /// Enable/disable swipe typing
    async fn set_swipe_typing(&self, enabled: bool) -> Result<()>;

    /// Show emoji panel
    async fn show_emoji_panel(&self) -> Result<()>;

    /// Show clipboard panel
    async fn show_clipboard_panel(&self) -> Result<()>;
}

/// Keyboard theme
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KeyboardTheme {
    pub name: String,
    pub colors: HashMap<String, String>,
}

/// Keyboard position
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KeyboardPosition {
    Bottom,
    Top,
    Floating,
    Docked,
}

/// Keyboard size
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KeyboardSize {
    pub width_percent: u8,
    pub height_percent: u8,
    pub key_height: u32,
    pub key_gap: u32,
}

/// High contrast trait
#[async_trait]
pub trait HighContrast: A11yService {
    /// Enable/disable high contrast
    async fn set_enabled(&self, enabled: bool) -> Result<()>;

    /// Check if enabled
    async fn is_enabled(&self) -> Result<bool>;

    /// Set theme
    async fn set_theme(&self, theme: HighContrastTheme) -> Result<()>;

    /// Get current theme
    async fn get_theme(&self) -> Result<HighContrastTheme>;

    /// Set custom colors
    async fn set_custom_colors(&self, colors: CustomColorConfig) -> Result<()>;

    /// Get custom colors
    async fn get_custom_colors(&self) -> Result<CustomColorConfig>;

    /// Apply to specific targets
    async fn set_apply_to(&self, targets: ApplyToConfig) -> Result<()>;

    /// Cycle to next theme
    async fn cycle_theme(&self) -> Result<()>;

    /// Increase contrast
    async fn increase_contrast(&self) -> Result<()>;

    /// Decrease contrast
    async fn decrease_contrast(&self) -> Result<()>;
}

/// High contrast theme
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HighContrastTheme {
    System,
    HighContrast,
    HighContrastInverse,
    HighContrastLargePrint,
    HighContrastWhiteOnBlack,
    HighContrastBlackOnWhite,
    HighContrastYellowOnBlack,
    HighContrastBlackOnYellow,
    HighContrastGreenOnBlack,
    HighContrastBlackOnGreen,
    Custom,
}

/// Custom color config
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CustomColorConfig {
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub selection_bg: Option<String>,
    pub selection_fg: Option<String>,
    pub link: Option<String>,
    pub visited_link: Option<String>,
    pub button_bg: Option<String>,
    pub button_fg: Option<String>,
    pub button_border: Option<String>,
    pub input_bg: Option<String>,
    pub input_fg: Option<String>,
    pub input_border: Option<String>,
    pub tooltip_bg: Option<String>,
    pub tooltip_fg: Option<String>,
    pub error_bg: Option<String>,
    pub error_fg: Option<String>,
    pub warning_bg: Option<String>,
    pub warning_fg: Option<String>,
    pub success_bg: Option<String>,
    pub success_fg: Option<String>,
}

/// Apply to config
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ApplyToConfig {
    pub gtk: bool,
    pub qt: bool,
    pub wayland: bool,
    pub x11: bool,
    pub terminal: bool,
    pub browser: bool,
    pub office: bool,
    pub all_apps: bool,
}

/// Cursor theme trait
#[async_trait]
pub trait CursorTheme: A11yService {
    /// Set theme
    async fn set_theme(&self, theme: &str) -> Result<()>;

    /// Get current theme
    async fn get_theme(&self) -> Result<String>;

    /// List available themes
    async fn list_themes(&self) -> Result<Vec<String>>;

    /// Set size
    async fn set_size(&self, size: u32) -> Result<()>;

    /// Get size
    async fn get_size(&self) -> Result<u32>;

    /// Enable/disable large cursor
    async fn set_large_cursor(&self, enabled: bool) -> Result<()>;

    /// Set cursor colors
    async fn set_colors(&self, foreground: String, background: String) -> Result<()>;

    /// Set animation
    async fn set_animation(&self, enabled: bool, blink_rate: u32) -> Result<()>;
}

/// Sticky keys trait
#[async_trait]
pub trait StickyKeys: A11yService {
    /// Enable/disable sticky keys
    async fn set_sticky_keys(&self, enabled: bool) -> Result<()>;

    /// Enable/disable slow keys
    async fn set_slow_keys(&self, enabled: bool) -> Result<()>;

    /// Enable/disable bounce keys
    async fn set_bounce_keys(&self, enabled: bool) -> Result<()>;

    /// Enable/disable mouse keys
    async fn set_mouse_keys(&self, enabled: bool) -> Result<()>;

    /// Enable/disable toggle keys
    async fn set_toggle_keys(&self, enabled: bool) -> Result<()>;

    /// Set sticky keys options
    async fn set_sticky_keys_options(&self, options: StickyKeysOptions) -> Result<()>;

    /// Set slow keys delay
    async fn set_slow_keys_delay(&self, delay_ms: u32) -> Result<()>;

    /// Set bounce keys delay
    async fn set_bounce_keys_delay(&self, delay_ms: u32) -> Result<()>;

    /// Set mouse keys options
    async fn set_mouse_keys_options(&self, options: MouseKeysOptions) -> Result<()>;
}

/// Sticky keys options
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StickyKeysOptions {
    pub lock_modifier_on_double_press: bool,
    pub unlock_modifier_on_key_press: bool,
    pub show_indicator: bool,
    pub play_sound: bool,
    pub modifier_keys: Vec<String>,
}

/// Mouse keys options
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MouseKeysOptions {
    pub max_speed: u32,
    pub acceleration: u32,
    pub threshold: u32,
    pub use_numpad: bool,
    pub modifier_key: Option<String>,
}

/// Voice control trait
#[async_trait]
pub trait VoiceControl: A11yService {
    /// Start listening
    async fn start_listening(&self) -> Result<()>;

    /// Stop listening
    async fn stop_listening(&self) -> Result<()>;

    /// Toggle listening
    async fn toggle_listening(&self) -> Result<()>;

    /// Check if listening
    async fn is_listening(&self) -> Result<bool>;

    /// Add command
    async fn add_command(&self, command: VoiceCommand) -> Result<()>;

    /// Remove command
    async fn remove_command(&self, name: &str) -> Result<()>;

    /// Get commands
    async fn get_commands(&self) -> Result<Vec<VoiceCommand>>;

    /// Start dictation
    async fn start_dictation(&self) -> Result<()>;

    /// Stop dictation
    async fn stop_dictation(&self) -> Result<()>;

    /// Set wake word
    async fn set_wake_word(&self, wake_word: Option<&str>) -> Result<()>;

    /// Set language
    async fn set_language(&self, lang: &str) -> Result<()>;
}

/// Voice command
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoiceCommand {
    pub name: String,
    pub phrase: String,
    pub action: VoiceAction,
    pub params: HashMap<String, String>,
    pub context: Option<String>,
    pub enabled: bool,
}

/// Voice action
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum VoiceAction {
    ExecuteCommand(String),
    KeyPress(String),
    KeySequence(Vec<String>),
    MouseMove(i32, i32),
    MouseClick(String),
    MouseDrag(i32, i32),
    Scroll(i32, i32),
    SwitchWindow(String),
    LaunchApp(String),
    DictateText,
    ControlVolume(f32),
    ControlBrightness(f32),
    ToggleA11y(String),
    Custom(String),
}

/// Braille trait
#[async_trait]
pub trait Braille: A11yService {
    /// Connect to display
    async fn connect(&self, device: Option<&str>) -> Result<()>;

    /// Disconnect
    async fn disconnect(&self) -> Result<()>;

    /// Check if connected
    async fn is_connected(&self) -> Result<bool>;

    /// Write text
    async fn write_text(&self, text: &str) -> Result<()>;

    /// Clear display
    async fn clear(&self) -> Result<()>;

    /// Set translation table
    async fn set_table(&self, table: &str) -> Result<()>;

    /// Set grade
    async fn set_grade(&self, grade: BrailleGrade) -> Result<()>;

    /// Show/hide cursor
    async fn set_cursor(&self, show: bool) -> Result<()>;

    /// Pan left
    async fn pan_left(&self) -> Result<()>;

    /// Pan right
    async fn pan_right(&self) -> Result<()>;

    /// Go to top
    async fn top_of_window(&self) -> Result<()>;

    /// Go to bottom
    async fn bottom_of_window(&self) -> Result<()>;

    /// Set backlight
    async fn set_backlight(&self, brightness: u32) -> Result<()>;

    /// Set vibration
    async fn set_vibration(&self, enabled: bool, strength: u32) -> Result<()>;
}

/// Braille grade
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BrailleGrade {
    Grade1,
    Grade2,
    ComputerBraille,
}

/// Sign language trait
#[async_trait]
pub trait SignLanguage: A11yService {
    /// Start avatar
    async fn start(&self) -> Result<()>;

    /// Stop avatar
    async fn stop(&self) -> Result<()>;

    /// Translate text to sign language
    async fn translate(&self, text: &str) -> Result<()>;

    /// Set avatar
    async fn set_avatar(&self, avatar: AvatarConfig) -> Result<()>;

    /// Get current avatar
    async fn get_avatar(&self) -> Result<AvatarConfig>;

    /// Set language
    async fn set_language(&self, lang: &str) -> Result<()>;

    /// Set speed
    async fn set_speed(&self, speed: f32) -> Result<()>;

    /// Replay last translation
    async fn replay(&self) -> Result<()>;

    /// Show/hide text
    async fn set_show_text(&self, show: bool) -> Result<()>;
}

/// Avatar config
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AvatarConfig {
    pub model_path: Option<String>,
    pub skin_tone: SkinTone,
    pub clothing: ClothingStyle,
    pub size: AvatarSize,
    pub position: AvatarPosition,
    pub opacity: f32,
    pub always_on_top: bool,
    pub follow_focus: bool,
}

/// Skin tone
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SkinTone {
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

/// Clothing style
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ClothingStyle {
    Casual,
    Formal,
    Professional,
    Sporty,
    Minimal,
}

/// Avatar size
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AvatarSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
}

/// Avatar position
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AvatarPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Floating,
}

/// Testing trait
#[async_trait]
pub trait TestingTool: A11yService {
    /// Run test suite
    async fn run_suite(&self, suite: &str) -> Result<TestResult>;

    /// Run single test
    async fn run_test(&self, suite: &str, test: &str) -> Result<TestCaseResult>;

    /// List available suites
    async fn list_suites(&self) -> Result<Vec<String>>;

    /// List tests in suite
    async fn list_tests(&self, suite: &str) -> Result<Vec<String>>;

    /// Generate report
    async fn generate_report(&self, format: ReportFormat) -> Result<String>;

    /// Check accessibility
    async fn check_accessibility(&self, target: &str) -> Result<Vec<Violation>>;
}

/// Test result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TestResult {
    pub suite_name: String,
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub duration_ms: u64,
    pub timestamp: u64,
}

/// Test case result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TestCaseResult {
    pub test_name: String,
    pub suite_name: String,
    pub passed: bool,
    pub duration_ms: u64,
    pub error: Option<String>,
    pub timestamp: u64,
}

/// Report format
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReportFormat {
    Html,
    Json,
    Xml,
    Junit,
    Markdown,
    Pdf,
}

/// Accessibility violation
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Violation {
    pub id: String,
    pub guideline: String,
    pub level: WcagLevel,
    pub element: String,
    pub description: String,
    pub severity: ViolationSeverity,
    pub timestamp: u64,
}

/// Violation severity
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ViolationSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// WCAG level
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WcagLevel {
    A,
    AA,
    AAA,
}

/// WCAG trait
#[async_trait]
pub trait WcagChecker: A11yService {
    /// Check guideline
    async fn check_guideline(&self, guideline: &str) -> Result<WcagStatus>;

    /// Check all guidelines
    async fn check_all(&self) -> Result<WcagReport>;

    /// Get guideline info
    async fn get_guideline(&self, id: &str) -> Result<WcagGuideline>;

    /// List guidelines
    async fn list_guidelines(&self) -> Result<Vec<WcagGuideline>>;

    /// Set target level
    async fn set_target_level(&self, level: WcagLevel) -> Result<()>;

    /// Get target level
    async fn get_target_level(&self) -> Result<WcagLevel>;

    /// Add exemption
    async fn add_exemption(&self, exemption: WcagExemption) -> Result<()>;

    /// Remove exemption
    async fn remove_exemption(&self, guideline_id: &str) -> Result<()>;
}

/// WCAG status
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WcagStatus {
    Pass,
    Fail,
    NotApplicable,
    NotTested,
    InProgress,
}

/// WCAG guideline
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WcagGuideline {
    pub id: String,
    pub level: WcagLevel,
    pub title: String,
    pub description: String,
    pub test_method: String,
    pub status: WcagStatus,
    pub last_checked: Option<String>,
    pub notes: String,
}

/// WCAG report
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WcagReport {
    pub level: WcagLevel,
    pub total_guidelines: u32,
    pub passed: u32,
    pub failed: u32,
    pub not_applicable: u32,
    pub not_tested: u32,
    pub violations: Vec<Violation>,
    pub timestamp: u64,
}

/// WCAG exemption
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WcagExemption {
    pub guideline_id: String,
    pub reason: String,
    pub expires: Option<String>,
    pub approved_by: String,
}

/// Niri integration trait
#[async_trait]
pub trait NiriIntegration: A11yService {
    /// Connect to Niri
    async fn connect(&self) -> Result<()>;

    /// Disconnect
    async fn disconnect(&self) -> Result<()>;

    /// Check connection
    async fn is_connected(&self) -> Result<bool>;

    /// Send keybinding
    async fn send_keybinding(&self, binding: &str) -> Result<()>;

    /// Execute action
    async fn execute_action(&self, action: NiriAction) -> Result<()>;

    /// Get workspaces
    async fn get_workspaces(&self) -> Result<Vec<WorkspaceInfo>>;

    /// Get windows
    async fn get_windows(&self) -> Result<Vec<WindowInfo>>;

    /// Get outputs
    async fn get_outputs(&self) -> Result<Vec<OutputInfo>>;

    /// Announce workspace change
    async fn announce_workspace_change(&self, workspace: &WorkspaceInfo) -> Result<()>;

    /// Announce window focus
    async fn announce_window_focus(&self, window: &WindowInfo) -> Result<()>;

    /// Set per-workspace a11y settings
    async fn set_workspace_a11y(&self, workspace_id: u32, settings: WorkspaceA11ySettings) -> Result<()>;

    /// Get workspace a11y settings
    async fn get_workspace_a11y(&self, workspace_id: u32) -> Result<WorkspaceA11ySettings>;
}

/// Niri action
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum NiriAction {
    ToggleScreenReader,
    ToggleMagnifier,
    ToggleOnscreenKeyboard,
    ToggleHighContrast,
    ToggleLargeCursor,
    ToggleStickyKeys,
    ToggleVoiceControl,
    ToggleBraille,
    ToggleSignLanguage,
    OpenA11ySettings,
    A11yQuickMenu,
    AnnounceWorkspaceChange,
    AnnounceWindowFocus,
    MagnifyFocusedWindow,
    HighContrastFocusedWindow,
}

/// Workspace info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceInfo {
    pub id: u32,
    pub name: String,
    pub focused: bool,
    pub windows: Vec<u64>,
}

/// Window info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WindowInfo {
    pub id: u64,
    pub app_id: String,
    pub title: String,
    pub role: String,
    pub states: Vec<String>,
    pub workspace: u32,
    pub focused: bool,
}

/// Output info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OutputInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub transform: String,
    pub focused: bool,
}

/// Workspace a11y settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceA11ySettings {
    pub high_contrast: bool,
    pub magnifier_zoom: f32,
    pub screen_reader_verbosity: VerbosityLevel,
    pub large_cursor: bool,
}