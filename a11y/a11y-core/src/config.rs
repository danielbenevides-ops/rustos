//! Configuration structures for accessibility subsystem

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Main accessibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct A11yConfig {
    /// Enable/disable the entire accessibility subsystem
    pub enabled: bool,

    /// AT-SPI configuration
    pub atspi: AtspiConfig,

    /// Speech synthesis configuration
    pub speech: SpeechConfig,

    /// GTK integration configuration
    pub gtk: GtkConfig,

    /// Wayland/niri integration configuration
    pub wayland: WaylandConfig,

    /// Screen reader configuration
    pub screen_reader: ScreenReaderConfig,

    /// Magnifier configuration
    pub magnifier: MagnifierConfig,

    /// On-screen keyboard configuration
    pub onscreen_keyboard: OnscreenKeyboardConfig,

    /// High contrast themes configuration
    pub high_contrast: HighContrastConfig,

    /// Cursor themes configuration
    pub cursor_themes: CursorThemeConfig,

    /// Sticky/slow/bounce keys configuration
    pub sticky_keys: StickyKeysConfig,

    /// Voice control configuration
    pub voice_control: VoiceControlConfig,

    /// Braille display configuration
    pub braille: BrailleConfig,

    /// Sign language avatar configuration
    pub sign_language: SignLanguageConfig,

    /// Testing tools configuration
    pub testing: TestingConfig,

    /// WCAG compliance configuration
    pub wcag: WcagConfig,

    /// Niri-specific configuration
    pub niri: NiriConfig,

    /// Logging configuration
    pub logging: LoggingConfig,

    /// Profile-specific overrides
    #[serde(default)]
    pub profiles: HashMap<String, ProfileOverride>,
}

impl Default for A11yConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            atspi: AtspiConfig::default(),
            speech: SpeechConfig::default(),
            gtk: GtkConfig::default(),
            wayland: WaylandConfig::default(),
            screen_reader: ScreenReaderConfig::default(),
            magnifier: MagnifierConfig::default(),
            onscreen_keyboard: OnscreenKeyboardConfig::default(),
            high_contrast: HighContrastConfig::default(),
            cursor_themes: CursorThemeConfig::default(),
            sticky_keys: StickyKeysConfig::default(),
            voice_control: VoiceControlConfig::default(),
            braille: BrailleConfig::default(),
            sign_language: SignLanguageConfig::default(),
            testing: TestingConfig::default(),
            wcag: WcagConfig::default(),
            niri: NiriConfig::default(),
            logging: LoggingConfig::default(),
            profiles: HashMap::new(),
        }
    }
}

/// AT-SPI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtspiConfig {
    pub enabled: bool,
    pub bus_address: Option<String>,
    pub registry_path: Option<PathBuf>,
    pub event_listener: bool,
    pub cache_timeout_ms: u64,
    pub auto_start: bool,
}

impl Default for AtspiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bus_address: None,
            registry_path: None,
            event_listener: true,
            cache_timeout_ms: 5000,
            auto_start: true,
        }
    }
}

/// Speech synthesis configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechConfig {
    pub enabled: bool,
    pub engine: SpeechEngine,
    pub language: String,
    pub voice: Option<String>,
    pub rate: f32,
    pub pitch: f32,
    pub volume: f32,
    pub punctuation_mode: PunctuationMode,
    pub capitalization_mode: CapitalizationMode,
    pub progress_indicator: bool,
    pub audio_device: Option<String>,
    pub espeak_ng_path: Option<PathBuf>,
    pub speech_dispatcher_config: Option<PathBuf>,
}

impl Default for SpeechConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: SpeechEngine::SpeechDispatcher,
            language: "en".into(),
            voice: None,
            rate: 1.0,
            pitch: 1.0,
            volume: 1.0,
            punctuation_mode: PunctuationMode::Some,
            capitalization_mode: CapitalizationMode::None,
            progress_indicator: true,
            audio_device: None,
            espeak_ng_path: None,
            speech_dispatcher_config: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SpeechEngine {
    SpeechDispatcher,
    EspeakNg,
    Piper,
    Festival,
    Flite,
    Custom(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PunctuationMode {
    None,
    Some,
    Most,
    All,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CapitalizationMode {
    None,
    Spell,
    Speak,
    Both,
}

/// GTK integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtkConfig {
    pub enabled: bool,
    pub theme_name: Option<String>,
    pub icon_theme: Option<String>,
    pub font_name: Option<String>,
    pub font_size: Option<i32>,
    pub cursor_theme: Option<String>,
    pub cursor_size: Option<i32>,
    pub enable_animations: bool,
    pub enable_antialiasing: bool,
    pub enable_hinting: bool,
    pub rgba_order: RgbaOrder,
    pub high_contrast_variant: Option<String>,
    pub gtk_modules: Vec<String>,
    pub env_overrides: HashMap<String, String>,
}

impl Default for GtkConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            theme_name: Some("adw-gtk3-dark".into()),
            icon_theme: Some("Adwaita".into()),
            font_name: Some("Inter".into()),
            font_size: Some(11),
            cursor_theme: Some("Adwaita".into()),
            cursor_size: Some(24),
            enable_animations: true,
            enable_antialiasing: true,
            enable_hinting: true,
            rgba_order: RgbaOrder::Rgb,
            high_contrast_variant: None,
            gtk_modules: vec!["libatk-bridge.so".into()],
            env_overrides: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RgbaOrder {
    Rgb,
    Bgr,
    Vrgb,
    Vbgr,
}

/// Wayland/niri integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaylandConfig {
    pub enabled: bool,
    pub compositor: WaylandCompositor,
    pub seat_name: Option<String>,
    pub enable_layer_shell: bool,
    pub enable_xdg_shell: bool,
    pub enable_text_input: bool,
    pub enable_virtual_keyboard: bool,
    pub enable_pointer_constraints: bool,
    pub enable_relative_pointer: bool,
    pub enable_fractional_scale: bool,
    pub enable_dmabuf: bool,
    pub enable_presentation_time: bool,
    pub enable_viewporter: bool,
    pub enable_foreign_toplevel: bool,
    pub output_configs: Vec<OutputConfig>,
    pub input_configs: Vec<InputConfig>,
}

impl Default for WaylandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            compositor: WaylandCompositor::Niri,
            seat_name: None,
            enable_layer_shell: true,
            enable_xdg_shell: true,
            enable_text_input: true,
            enable_virtual_keyboard: true,
            enable_pointer_constraints: true,
            enable_relative_pointer: true,
            enable_fractional_scale: true,
            enable_dmabuf: true,
            enable_presentation_time: true,
            enable_viewporter: true,
            enable_foreign_toplevel: true,
            output_configs: Vec::new(),
            input_configs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WaylandCompositor {
    Niri,
    Hyprland,
    Sway,
    Kwin,
    Mutter,
    Weston,
    Smithay,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    pub name: String,
    pub scale: Option<f32>,
    pub transform: Option<Transform>,
    pub mode: Option<Mode>,
    pub position: Option<Position>,
    pub adaptive_sync: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputConfig {
    pub identifier: String,
    pub accel_profile: Option<AccelProfile>,
    pub accel_speed: Option<f32>,
    pub tap: bool,
    pub tap_button_map: Option<TapButtonMap>,
    pub dwt: bool,
    pub dwtp: bool,
    pub natural_scroll: bool,
    pub left_handed: bool,
    pub middle_emulation: bool,
    pub scroll_method: Option<ScrollMethod>,
    pub scroll_button: Option<u32>,
    pub click_method: Option<ClickMethod>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Transform {
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    Flipped,
    Flipped90,
    Flipped180,
    Flipped270,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub refresh: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AccelProfile {
    Flat,
    Adaptive,
    None,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TapButtonMap {
    Lrm,
    Lmr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ScrollMethod {
    TwoFinger,
    Edge,
    Button,
    None,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClickMethod {
    ButtonAreas,
    ClickFinger,
    None,
}

/// Screen reader configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenReaderConfig {
    pub enabled: bool,
    pub engine: ScreenReaderEngine,
    pub auto_start: bool,
    pub announce_focus: bool,
    pub announce_caret: bool,
    pub announce_progress: bool,
    pub announce_tooltips: bool,
    pub announce_notifications: bool,
    pub verbosity: VerbosityLevel,
    pub speak_typed_chars: bool,
    pub speak_typed_words: bool,
    pub speak_entered_text: bool,
    pub braille_output: bool,
    pub braille_verbose: bool,
    pub cursor_tracking: CursorTrackingMode,
    pub focus_tracking: FocusTrackingMode,
    pub flat_review: bool,
    pub say_all: SayAllConfig,
    pub quick_nav: QuickNavConfig,
    pub scripts: HashMap<String, String>,
}

impl Default for ScreenReaderConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: ScreenReaderEngine::Orca,
            auto_start: true,
            announce_focus: true,
            announce_caret: true,
            announce_progress: true,
            announce_tooltips: true,
            announce_notifications: true,
            verbosity: VerbosityLevel::Medium,
            speak_typed_chars: false,
            speak_typed_words: true,
            speak_entered_text: false,
            braille_output: false,
            braille_verbose: false,
            cursor_tracking: CursorTrackingMode::Follow,
            focus_tracking: FocusTrackingMode::Follow,
            flat_review: true,
            say_all: SayAllConfig::default(),
            quick_nav: QuickNavConfig::default(),
            scripts: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ScreenReaderEngine {
    Orca,
    SpeechDispatcher,
    Custom(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum VerbosityLevel {
    Minimal,
    Low,
    Medium,
    High,
    Verbose,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CursorTrackingMode {
    Off,
    Follow,
    Center,
    Nearest,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum FocusTrackingMode {
    Off,
    Follow,
    Center,
    AnnounceOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SayAllConfig {
    pub enabled: bool,
    pub skip_links: bool,
    pub skip_headings: bool,
    pub skip_landmarks: bool,
    pub pause_on_punctuation: bool,
    pub rate: f32,
}

impl Default for SayAllConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            skip_links: false,
            skip_headings: false,
            skip_landmarks: false,
            pause_on_punctuation: true,
            rate: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickNavConfig {
    pub enabled: bool,
    pub single_key: bool,
    pub sticky_keys: bool,
    pub nav_keys: Vec<String>,
}

impl Default for QuickNavConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            single_key: true,
            sticky_keys: false,
            nav_keys: vec![
                "h".into(), "j".into(), "k".into(), "l".into(),
                "H".into(), "J".into(), "K".into(), "L".into(),
            ],
        }
    }
}

/// Magnifier configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagnifierConfig {
    pub enabled: bool,
    pub engine: MagnifierEngine,
    pub auto_start: bool,
    pub default_zoom: f32,
    pub min_zoom: f32,
    pub max_zoom: f32,
    pub zoom_step: f32,
    pub follow_mouse: bool,
    pub follow_focus: bool,
    pub follow_caret: bool,
    pub smoothing: bool,
    pub color_enhancement: ColorEnhancement,
    pub crosshair: CrosshairConfig,
    pub lens: LensConfig,
    pub fullscreen: FullscreenConfig,
    pub docked: DockedConfig,
    pub shortcuts: MagnifierShortcuts,
}

impl Default for MagnifierConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: MagnifierEngine::Magnus,
            auto_start: false,
            default_zoom: 2.0,
            min_zoom: 1.0,
            max_zoom: 16.0,
            zoom_step: 0.25,
            follow_mouse: true,
            follow_focus: true,
            follow_caret: true,
            smoothing: true,
            color_enhancement: ColorEnhancement::default(),
            crosshair: CrosshairConfig::default(),
            lens: LensConfig::default(),
            fullscreen: FullscreenConfig::default(),
            docked: DockedConfig::default(),
            shortcuts: MagnifierShortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum MagnifierEngine {
    Magnus,
    WlMagnifier,
    Kwin,
    Mutter,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorEnhancement {
    pub enabled: bool,
    pub invert: bool,
    pub high_contrast: bool,
    pub grayscale: bool,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub hue_rotation: f32,
}

impl Default for ColorEnhancement {
    fn default() -> Self {
        Self {
            enabled: false,
            invert: false,
            high_contrast: false,
            grayscale: false,
            contrast: 1.0,
            brightness: 1.0,
            saturation: 1.0,
            hue_rotation: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrosshairConfig {
    pub enabled: bool,
    pub size: u32,
    pub thickness: u32,
    pub color: Color,
    pub opacity: f32,
}

impl Default for CrosshairConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            size: 20,
            thickness: 2,
            color: Color::rgb(255, 0, 0),
            opacity: 0.8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LensConfig {
    pub enabled: bool,
    pub width: u32,
    pub height: u32,
    pub border: bool,
    pub border_color: Color,
    pub border_width: u32,
}

impl Default for LensConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            width: 300,
            height: 200,
            border: true,
            border_color: Color::rgb(255, 255, 255),
            border_width: 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullscreenConfig {
    pub enabled: bool,
    pub smooth_transition: bool,
    pub transition_duration_ms: u64,
}

impl Default for FullscreenConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            smooth_transition: true,
            transition_duration_ms: 200,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockedConfig {
    pub enabled: bool,
    pub position: DockPosition,
    pub width: u32,
    pub height: u32,
    pub auto_hide: bool,
}

impl Default for DockedConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: DockPosition::Top,
            width: 1920,
            height: 200,
            auto_hide: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DockPosition {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagnifierShortcuts {
    pub toggle: String,
    pub zoom_in: String,
    pub zoom_out: String,
    pub reset_zoom: String,
    pub toggle_follow_mouse: String,
    pub toggle_follow_focus: String,
    pub toggle_crosshair: String,
    pub toggle_lens: String,
    pub toggle_fullscreen: String,
    pub toggle_docked: String,
    pub pan_up: String,
    pub pan_down: String,
    pub pan_left: String,
    pub pan_right: String,
}

impl Default for MagnifierShortcuts {
    fn default() -> Self {
        Self {
            toggle: "Super+Alt+M".into(),
            zoom_in: "Super+Alt+=".into(),
            zoom_out: "Super+Alt+-".into(),
            reset_zoom: "Super+Alt+0".into(),
            toggle_follow_mouse: "Super+Alt+F".into(),
            toggle_follow_focus: "Super+Alt+Shift+F".into(),
            toggle_crosshair: "Super+Alt+C".into(),
            toggle_lens: "Super+Alt+L".into(),
            toggle_fullscreen: "Super+Alt+Enter".into(),
            toggle_docked: "Super+Alt+D".into(),
            pan_up: "Super+Alt+Up".into(),
            pan_down: "Super+Alt+Down".into(),
            pan_left: "Super+Alt+Left".into(),
            pan_right: "Super+Alt+Right".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// On-screen keyboard configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnscreenKeyboardConfig {
    pub enabled: bool,
    pub engine: OnscreenKeyboardEngine,
    pub auto_show: bool,
    pub auto_hide: bool,
    pub layout: KeyboardLayout,
    pub theme: KeyboardTheme,
    pub size: KeyboardSize,
    pub position: KeyboardPosition,
    pub opacity: f32,
    pub key_preview: bool,
    pub haptic_feedback: bool,
    pub sound_feedback: bool,
    pub word_prediction: bool,
    pub auto_capitalize: bool,
    pub auto_space: bool,
    pub auto_period: bool,
    pub swipe_typing: bool,
    pub voice_input: bool,
    pub emoji_panel: bool,
    pub clipboard_panel: bool,
    pub shortcuts_panel: bool,
    pub custom_layouts: HashMap<String, KeyboardLayout>,
}

impl Default for OnscreenKeyboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: OnscreenKeyboardEngine::Squeekboard,
            auto_show: true,
            auto_hide: true,
            layout: KeyboardLayout::default_qwerty(),
            theme: KeyboardTheme::default(),
            size: KeyboardSize::default(),
            position: KeyboardPosition::Bottom,
            opacity: 0.95,
            key_preview: true,
            haptic_feedback: true,
            sound_feedback: false,
            word_prediction: true,
            auto_capitalize: true,
            auto_space: true,
            auto_period: true,
            swipe_typing: true,
            voice_input: true,
            emoji_panel: true,
            clipboard_panel: true,
            shortcuts_panel: true,
            custom_layouts: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum OnscreenKeyboardEngine {
    Squeekboard,
    Maliit,
    Onboard,
    Florence,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardLayout {
    pub name: String,
    pub variant: String,
    pub options: Vec<String>,
    pub rows: Vec<KeyboardRow>,
}

impl KeyboardLayout {
    pub fn default_qwerty() -> Self {
        Self {
            name: "us".into(),
            variant: "".into(),
            options: vec!["compose:ralt".into()],
            rows: vec![
                KeyboardRow {
                    keys: vec![
                        Key::Character("`"), Key::Character("1"), Key::Character("2"),
                        Key::Character("3"), Key::Character("4"), Key::Character("5"),
                        Key::Character("6"), Key::Character("7"), Key::Character("8"),
                        Key::Character("9"), Key::Character("0"), Key::Character("-"),
                        Key::Character("="), Key::Backspace,
                    ],
                },
                KeyboardRow {
                    keys: vec![
                        Key::Tab, Key::Character("q"), Key::Character("w"),
                        Key::Character("e"), Key::Character("r"), Key::Character("t"),
                        Key::Character("y"), Key::Character("u"), Key::Character("i"),
                        Key::Character("o"), Key::Character("p"), Key::Character("["),
                        Key::Character("]"), Key::Character("\\"),
                    ],
                },
                KeyboardRow {
                    keys: vec![
                        Key::CapsLock, Key::Character("a"), Key::Character("s"),
                        Key::Character("d"), Key::Character("f"), Key::Character("g"),
                        Key::Character("h"), Key::Character("j"), Key::Character("k"),
                        Key::Character("l"), Key::Character(";"), Key::Character("'"),
                        Key::Enter,
                    ],
                },
                KeyboardRow {
                    keys: vec![
                        Key::ShiftLeft, Key::Character("z"), Key::Character("x"),
                        Key::Character("c"), Key::Character("v"), Key::Character("b"),
                        Key::Character("n"), Key::Character("m"), Key::Character(","),
                        Key::Character("."), Key::Character("/"), Key::ShiftRight,
                    ],
                },
                KeyboardRow {
                    keys: vec![
                        Key::ControlLeft, Key::MetaLeft, Key::AltLeft,
                        Key::Space, Key::AltRight, Key::MetaRight,
                        Key::Menu, Key::ControlRight,
                    ],
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardRow {
    pub keys: Vec<Key>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Key {
    Character(String),
    Tab,
    CapsLock,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,
    MetaLeft,
    MetaRight,
    Menu,
    Space,
    Enter,
    Backspace,
    Escape,
    Function(u8),
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardTheme {
    pub background: Color,
    pub key_background: Color,
    pub key_hover: Color,
    pub key_press: Color,
    pub key_text: Color,
    pub key_text_disabled: Color,
    pub accent: Color,
    pub border: Color,
    pub shadow: Color,
    pub preview_background: Color,
    pub preview_text: Color,
}

impl Default for KeyboardTheme {
    fn default() -> Self {
        Self {
            background: Color::rgb(30, 30, 30),
            key_background: Color::rgb(50, 50, 50),
            key_hover: Color::rgb(70, 70, 70),
            key_press: Color::rgb(90, 90, 90),
            key_text: Color::rgb(220, 220, 220),
            key_text_disabled: Color::rgb(120, 120, 120),
            accent: Color::rgb(0, 120, 215),
            border: Color::rgb(60, 60, 60),
            shadow: Color::rgb(0, 0, 0),
            preview_background: Color::rgb(0, 120, 215),
            preview_text: Color::rgb(255, 255, 255),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardSize {
    pub width_percent: u8,
    pub height_percent: u8,
    pub key_height: u32,
    pub key_gap: u32,
    pub row_gap: u32,
    pub padding: u32,
}

impl Default for KeyboardSize {
    fn default() -> Self {
        Self {
            width_percent: 100,
            height_percent: 40,
            key_height: 56,
            key_gap: 4,
            row_gap: 4,
            padding: 8,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum KeyboardPosition {
    Bottom,
    Top,
    Floating,
    Docked,
}

/// High contrast themes configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighContrastConfig {
    pub enabled: bool,
    pub theme: HighContrastTheme,
    pub auto_detect: bool,
    pub gtk_theme: Option<String>,
    pub qt_theme: Option<String>,
    pub wayland_theme: Option<String>,
    pub custom_colors: CustomColorConfig,
    pub apply_to: ApplyToConfig,
    pub shortcuts: HighContrastShortcuts,
}

impl Default for HighContrastConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: HighContrastTheme::System,
            auto_detect: true,
            gtk_theme: Some("HighContrast".into()),
            qt_theme: Some("HighContrast".into()),
            wayland_theme: Some("high-contrast".into()),
            custom_colors: CustomColorConfig::default(),
            apply_to: ApplyToConfig::default(),
            shortcuts: HighContrastShortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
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
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomColorConfig {
    pub background: Option<Color>,
    pub foreground: Option<Color>,
    pub selection_bg: Option<Color>,
    pub selection_fg: Option<Color>,
    pub link: Option<Color>,
    pub visited_link: Option<Color>,
    pub button_bg: Option<Color>,
    pub button_fg: Option<Color>,
    pub button_border: Option<Color>,
    pub input_bg: Option<Color>,
    pub input_fg: Option<Color>,
    pub input_border: Option<Color>,
    pub tooltip_bg: Option<Color>,
    pub tooltip_fg: Option<Color>,
    pub error_bg: Option<Color>,
    pub error_fg: Option<Color>,
    pub warning_bg: Option<Color>,
    pub warning_fg: Option<Color>,
    pub success_bg: Option<Color>,
    pub success_fg: Option<Color>,
}

impl Default for CustomColorConfig {
    fn default() -> Self {
        Self {
            background: Some(Color::rgb(0, 0, 0)),
            foreground: Some(Color::rgb(255, 255, 255)),
            selection_bg: Some(Color::rgb(255, 255, 0)),
            selection_fg: Some(Color::rgb(0, 0, 0)),
            link: Some(Color::rgb(0, 255, 255)),
            visited_link: Some(Color::rgb(255, 0, 255)),
            button_bg: Some(Color::rgb(0, 0, 0)),
            button_fg: Some(Color::rgb(255, 255, 255)),
            button_border: Some(Color::rgb(255, 255, 255)),
            input_bg: Some(Color::rgb(0, 0, 0)),
            input_fg: Some(Color::rgb(255, 255, 255)),
            input_border: Some(Color::rgb(255, 255, 255)),
            tooltip_bg: Some(Color::rgb(0, 0, 0)),
            tooltip_fg: Some(Color::rgb(255, 255, 255)),
            error_bg: Some(Color::rgb(255, 0, 0)),
            error_fg: Some(Color::rgb(255, 255, 255)),
            warning_bg: Some(Color::rgb(255, 255, 0)),
            warning_fg: Some(Color::rgb(0, 0, 0)),
            success_bg: Some(Color::rgb(0, 255, 0)),
            success_fg: Some(Color::rgb(0, 0, 0)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

impl Default for ApplyToConfig {
    fn default() -> Self {
        Self {
            gtk: true,
            qt: true,
            wayland: true,
            x11: true,
            terminal: true,
            browser: true,
            office: true,
            all_apps: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighContrastShortcuts {
    pub toggle: String,
    pub cycle_theme: String,
    pub increase_contrast: String,
    pub decrease_contrast: String,
}

impl Default for HighContrastShortcuts {
    fn default() -> Self {
        Self {
            toggle: "Super+Alt+H".into(),
            cycle_theme: "Super+Alt+Shift+H".into(),
            increase_contrast: "Super+Alt+Up".into(),
            decrease_contrast: "Super+Alt+Down".into(),
        }
    }
}

/// Cursor themes configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorThemeConfig {
    pub enabled: bool,
    pub theme: String,
    pub size: u32,
    pub large_cursor: bool,
    pub large_cursor_size: u32,
    pub cursor_colors: CursorColors,
    pub animation: CursorAnimationConfig,
    pub custom_cursors: HashMap<String, PathBuf>,
    pub shortcuts: CursorShortcuts,
}

impl Default for CursorThemeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: "Adwaita".into(),
            size: 24,
            large_cursor: false,
            large_cursor_size: 48,
            cursor_colors: CursorColors::default(),
            animation: CursorAnimationConfig::default(),
            custom_cursors: HashMap::new(),
            shortcuts: CursorShortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorColors {
    pub enabled: bool,
    pub foreground: Color,
    pub background: Color,
}

impl Default for CursorColors {
    fn default() -> Self {
        Self {
            enabled: false,
            foreground: Color::rgb(255, 255, 255),
            background: Color::rgb(0, 0, 0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorAnimationConfig {
    pub enabled: bool,
    pub blink_rate: u32,
    pub blink_timeout: u32,
}

impl Default for CursorAnimationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            blink_rate: 530,
            blink_timeout: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorShortcuts {
    pub toggle_large: String,
    pub increase_size: String,
    pub decrease_size: String,
    pub cycle_theme: String,
    pub toggle_colors: String,
}

impl Default for CursorShortcuts {
    fn default() -> Self {
        Self {
            toggle_large: "Super+Alt+L".into(),
            increase_size: "Super+Alt+]".into(),
            decrease_size: "Super+Alt+[".into(),
            cycle_theme: "Super+Alt+\\".into(),
            toggle_colors: "Super+Alt+Shift+C".into(),
        }
    }
}

/// Sticky/slow/bounce keys configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysConfig {
    pub enabled: bool,
    pub sticky_keys: StickyKeysDetail,
    pub slow_keys: SlowKeysDetail,
    pub bounce_keys: BounceKeysDetail,
    pub mouse_keys: MouseKeysDetail,
    pub toggle_keys: ToggleKeysDetail,
    pub shortcuts: StickyKeysShortcuts,
    pub notification: StickyKeysNotification,
}

impl Default for StickyKeysConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sticky_keys: StickyKeysDetail::default(),
            slow_keys: SlowKeysDetail::default(),
            bounce_keys: BounceKeysDetail::default(),
            mouse_keys: MouseKeysDetail::default(),
            toggle_keys: ToggleKeysDetail::default(),
            shortcuts: StickyKeysShortcuts::default(),
            notification: StickyKeysNotification::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysDetail {
    pub enabled: bool,
    pub lock_modifier_on_double_press: bool,
    pub unlock_modifier_on_key_press: bool,
    pub show_indicator: bool,
    pub play_sound: bool,
    pub modifier_keys: Vec<String>,
}

impl Default for StickyKeysDetail {
    fn default() -> Self {
        Self {
            enabled: false,
            lock_modifier_on_double_press: true,
            unlock_modifier_on_key_press: true,
            show_indicator: true,
            play_sound: true,
            modifier_keys: vec!["Shift".into(), "Control".into(), "Alt".into(), "Meta".into()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlowKeysDetail {
    pub enabled: bool,
    pub delay_ms: u32,
    pub show_indicator: bool,
    pub play_sound: bool,
    pub beep_on_accept: bool,
    pub beep_on_reject: bool,
}

impl Default for SlowKeysDetail {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_ms: 1000,
            show_indicator: true,
            play_sound: true,
            beep_on_accept: true,
            beep_on_reject: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BounceKeysDetail {
    pub enabled: bool,
    pub delay_ms: u32,
    pub show_indicator: bool,
    pub play_sound: bool,
    pub ignore_repeat: bool,
}

impl Default for BounceKeysDetail {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_ms: 500,
            show_indicator: true,
            play_sound: true,
            ignore_repeat: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseKeysDetail {
    pub enabled: bool,
    pub max_speed: u32,
    pub acceleration: u32,
    pub threshold: u32,
    pub use_numpad: bool,
    pub modifier_key: Option<String>,
    pub show_indicator: bool,
}

impl Default for MouseKeysDetail {
    fn default() -> Self {
        Self {
            enabled: false,
            max_speed: 10,
            acceleration: 2,
            threshold: 5,
            use_numpad: true,
            modifier_key: Some("Alt".into()),
            show_indicator: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleKeysDetail {
    pub enabled: bool,
    pub play_sound: bool,
    pub show_indicator: bool,
    pub caps_lock_sound: bool,
    pub num_lock_sound: bool,
    pub scroll_lock_sound: bool,
}

impl Default for ToggleKeysDetail {
    fn default() -> Self {
        Self {
            enabled: false,
            play_sound: true,
            show_indicator: true,
            caps_lock_sound: true,
            num_lock_sound: true,
            scroll_lock_sound: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysShortcuts {
    pub toggle_sticky: String,
    pub toggle_slow: String,
    pub toggle_bounce: String,
    pub toggle_mouse_keys: String,
    pub toggle_toggle_keys: String,
    pub press_shift_5_times: bool,
    pub press_alt_5_times: bool,
}

impl Default for StickyKeysShortcuts {
    fn default() -> Self {
        Self {
            toggle_sticky: "Shift+Shift".into(),
            toggle_slow: "Super+Alt+S".into(),
            toggle_bounce: "Super+Alt+B".into(),
            toggle_mouse_keys: "Super+Alt+K".into(),
            toggle_toggle_keys: "Super+Alt+T".into(),
            press_shift_5_times: true,
            press_alt_5_times: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysNotification {
    pub enabled: bool,
    pub duration_ms: u32,
    pub position: NotificationPosition,
}

impl Default for StickyKeysNotification {
    fn default() -> Self {
        Self {
            enabled: true,
            duration_ms: 3000,
            position: NotificationPosition::TopCenter,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum NotificationPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Center,
}

/// Voice control configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceControlConfig {
    pub enabled: bool,
    pub engine: VoiceControlEngine,
    pub language: String,
    pub model_path: Option<PathBuf>,
    pub wake_word: Option<String>,
    pub wake_word_sensitivity: f32,
    pub continuous_listening: bool,
    pub push_to_talk_key: Option<String>,
    pub commands: HashMap<String, VoiceCommand>,
    pub dictation: DictationConfig,
    pub audio: VoiceAudioConfig,
    pub shortcuts: VoiceControlShortcuts,
}

impl Default for VoiceControlConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: VoiceControlEngine::Talon,
            language: "en-US".into(),
            model_path: None,
            wake_word: Some("Hey RustOS".into()),
            wake_word_sensitivity: 0.5,
            continuous_listening: false,
            push_to_talk_key: Some("Super+V".into()),
            commands: HashMap::new(),
            dictation: DictationConfig::default(),
            audio: VoiceAudioConfig::default(),
            shortcuts: VoiceControlShortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum VoiceControlEngine {
    Talon,
    Simon,
    Vosk,
    Whisper,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceCommand {
    pub phrase: String,
    pub action: VoiceAction,
    pub params: HashMap<String, String>,
    pub context: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VoiceAction {
    ExecuteCommand(String),
    KeyPress(String),
    KeySequence(Vec<String>),
    MouseMove(i32, i32),
    MouseClick(MouseButton),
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Forward,
    Back,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictationConfig {
    pub enabled: bool,
    pub auto_punctuation: bool,
    pub auto_capitalization: bool,
    pub profanity_filter: bool,
    pub language_model: Option<String>,
    pub custom_vocabulary: Vec<String>,
    pub timeout_ms: u32,
    pub max_alternatives: u32,
}

impl Default for DictationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_punctuation: true,
            auto_capitalization: true,
            profanity_filter: true,
            language_model: None,
            custom_vocabulary: Vec::new(),
            timeout_ms: 5000,
            max_alternatives: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceAudioConfig {
    pub input_device: Option<String>,
    pub sample_rate: u32,
    pub channels: u16,
    pub buffer_size: u32,
    pub noise_suppression: bool,
    pub echo_cancellation: bool,
    pub auto_gain_control: bool,
    pub vad_threshold: f32,
}

impl Default for VoiceAudioConfig {
    fn default() -> Self {
        Self {
            input_device: None,
            sample_rate: 16000,
            channels: 1,
            buffer_size: 4096,
            noise_suppression: true,
            echo_cancellation: true,
            auto_gain_control: true,
            vad_threshold: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceControlShortcuts {
    pub toggle: String,
    pub push_to_talk: String,
    pub toggle_wake_word: String,
    pub toggle_continuous: String,
    pub toggle_dictation: String,
    pub open_commands: String,
}

impl Default for VoiceControlShortcuts {
    fn default() -> Self {
        Self {
            toggle: "Super+Alt+V".into(),
            push_to_talk: "Super+V".into(),
            toggle_wake_word: "Super+Alt+Shift+V".into(),
            toggle_continuous: "Super+Alt+Ctrl+V".into(),
            toggle_dictation: "Super+Alt+D".into(),
            open_commands: "Super+Alt+Shift+C".into(),
        }
    }
}

/// Braille display configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleConfig {
    pub enabled: bool,
    pub device: BrailleDeviceConfig,
    pub translation: BrailleTranslationConfig,
    pub display: BrailleDisplayConfig,
    pub shortcuts: BrailleShortcuts,
}

impl Default for BrailleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            device: BrailleDeviceConfig::default(),
            translation: BrailleTranslationConfig::default(),
            display: BrailleDisplayConfig::default(),
            shortcuts: BrailleShortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleDeviceConfig {
    pub port: Option<String>,
    pub baud_rate: u32,
    pub driver: BrailleDriver,
    pub auto_detect: bool,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
}

impl Default for BrailleDeviceConfig {
    fn default() -> Self {
        Self {
            port: None,
            baud_rate: 9600,
            driver: BrailleDriver::Auto,
            auto_detect: true,
            vendor_id: None,
            product_id: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrailleDriver {
    Auto,
    Brltty,
    Brlapi,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleTranslationConfig {
    pub table: String,
    pub grade: BrailleGrade,
    pub contractions: bool,
    pub computer_braille: bool,
    pub show_cursor: bool,
    pub cursor_blink_rate: u32,
    pub wrap_lines: bool,
    pub line_length: u32,
}

impl Default for BrailleTranslationConfig {
    fn default() -> Self {
        Self {
            table: "en-us".into(),
            grade: BrailleGrade::Grade2,
            contractions: true,
            computer_braille: false,
            show_cursor: true,
            cursor_blink_rate: 500,
            wrap_lines: true,
            line_length: 40,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrailleGrade {
    Grade1,
    Grade2,
    ComputerBraille,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleDisplayConfig {
    pub cells: u32,
    pub dots_per_cell: u32,
    pub dot_firmness: u32,
    pub backlight: bool,
    pub backlight_brightness: u32,
    pub vibration: bool,
    pub vibration_strength: u32,
}

impl Default for BrailleDisplayConfig {
    fn default() -> Self {
        Self {
            cells: 40,
            dots_per_cell: 6,
            dot_firmness: 50,
            backlight: true,
            backlight_brightness: 50,
            vibration: false,
            vibration_strength: 50,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleShortcuts {
    pub toggle: String,
    pub pan_left: String,
    pub pan_right: String,
    pub top_of_window: String,
    pub bottom_of_window: String,
    pub toggle_cursor: String,
    pub toggle_wrap: String,
    pub next_line: String,
    pub prev_line: String,
}

impl Default for BrailleShortcuts {
    fn default() -> Self {
        Self {
            toggle: "Super+Alt+R".into(),
            pan_left: "Super+Alt+Left".into(),
            pan_right: "Super+Alt+Right".into(),
            top_of_window: "Super+Alt+Home".into(),
            bottom_of_window: "Super+Alt+End".into(),
            toggle_cursor: "Super+Alt+Shift+R".into(),
            toggle_wrap: "Super+Alt+Shift+W".into(),
            next_line: "Super+Alt+Down".into(),
            prev_line: "Super+Alt+Up".into(),
        }
    }
}

/// Sign language avatar configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignLanguageConfig {
    pub enabled: bool,
    pub engine: SignLanguageEngine,
    pub avatar: AvatarConfig,
    pub translation: SignTranslationConfig,
    pub display: SignDisplayConfig,
    pub shortcuts: SignLanguageShortcuts,
}

impl Default for SignLanguageConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: SignLanguageEngine::Jester,
            avatar: AvatarConfig::default(),
            translation: SignTranslationConfig::default(),
            display: SignDisplayConfig::default(),
            shortcuts: SignLanguageShortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SignLanguageEngine {
    Jester,
    SiMAX,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarConfig {
    pub model_path: Option<PathBuf>,
    pub skin_tone: SkinTone,
    pub clothing: ClothingStyle,
    pub size: AvatarSize,
    pub position: AvatarPosition,
    pub opacity: f32,
    pub always_on_top: bool,
    pub follow_focus: bool,
}

impl Default for AvatarConfig {
    fn default() -> Self {
        Self {
            model_path: None,
            skin_tone: SkinTone::Medium,
            clothing: ClothingStyle::Casual,
            size: AvatarSize::Medium,
            position: AvatarPosition::BottomRight,
            opacity: 0.9,
            always_on_top: true,
            follow_focus: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SkinTone {
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClothingStyle {
    Casual,
    Formal,
    Professional,
    Sporty,
    Minimal,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AvatarSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AvatarPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Floating,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignTranslationConfig {
    pub language: String,
    pub dialect: Option<String>,
    pub fingerspelling: bool,
    pub numbers: bool,
    pub punctuation: bool,
    pub speed: f32,
    pub repeat: bool,
}

impl Default for SignTranslationConfig {
    fn default() -> Self {
        Self {
            language: "ASL".into(),
            dialect: None,
            fingerspelling: true,
            numbers: true,
            punctuation: true,
            speed: 1.0,
            repeat: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignDisplayConfig {
    pub enabled: bool,
    pub window_mode: SignWindowMode,
    pub width: u32,
    pub height: u32,
    pub background: Color,
    pub show_text: bool,
    pub text_position: TextPosition,
}

impl Default for SignDisplayConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            window_mode: SignWindowMode::Overlay,
            width: 400,
            height: 300,
            background: Color::rgb(0, 0, 0),
            show_text: true,
            text_position: TextPosition::Bottom,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SignWindowMode {
    Overlay,
    Docked,
    Floating,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TextPosition {
    Top,
    Bottom,
    Left,
    Right,
    Overlay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignLanguageShortcuts {
    pub toggle: String,
    pub toggle_avatar: String,
    pub next_avatar: String,
    pub prev_avatar: String,
    pub toggle_text: String,
    pub replay: String,
    pub speed_up: String,
    pub speed_down: String,
}

impl Default for SignLanguageShortcuts {
    fn default() -> Self {
        Self {
            toggle: "Super+Alt+J".into(),
            toggle_avatar: "Super+Alt+Shift+J".into(),
            next_avatar: "Super+Alt+]".into(),
            prev_avatar: "Super+Alt+[".into(),
            toggle_text: "Super+Alt+T".into(),
            replay: "Super+Alt+R".into(),
            speed_up: "Super+Alt+=".into(),
            speed_down: "Super+Alt+-".into(),
        }
    }
}

/// Testing tools configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingConfig {
    pub enabled: bool,
    pub tools: Vec<TestingTool>,
    pub auto_run: bool,
    pub schedule: Option<String>,
    pub report_format: ReportFormat,
    pub report_path: Option<PathBuf>,
    pub wcag_level: WcagLevel,
    pub test_suites: HashMap<String, TestSuiteConfig>,
}

impl Default for TestingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            tools: vec![
                TestingTool::Accerciser,
                TestingTool::AtSpiInspector,
                TestingTool::Orca,
                TestingTool::GnomeAccessibilityInspector,
            ],
            auto_run: false,
            schedule: None,
            report_format: ReportFormat::Html,
            report_path: None,
            wcag_level: WcagLevel::AA,
            test_suites: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TestingTool {
    Accerciser,
    AtSpiInspector,
    Orca,
    GnomeAccessibilityInspector,
    Dogtail,
    Ldtp,
    Custom(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ReportFormat {
    Html,
    Json,
    Xml,
    Junit,
    Markdown,
    Pdf,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WcagLevel {
    A,
    AA,
    AAA,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSuiteConfig {
    pub name: String,
    pub description: String,
    pub tests: Vec<String>,
    pub tags: Vec<String>,
    pub required: bool,
}

/// WCAG compliance configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WcagConfig {
    pub enabled: bool,
    pub target_level: WcagLevel,
    pub guidelines: Vec<WcagGuideline>,
    pub auto_check: bool,
    pub check_interval_hours: u32,
    pub report_on_change: bool,
    pub exemptions: Vec<WcagExemption>,
}

impl Default for WcagConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            target_level: WcagLevel::AA,
            guidelines: Vec::new(),
            auto_check: true,
            check_interval_hours: 24,
            report_on_change: true,
            exemptions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WcagStatus {
    Pass,
    Fail,
    NotApplicable,
    NotTested,
    InProgress,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WcagExemption {
    pub guideline_id: String,
    pub reason: String,
    pub expires: Option<String>,
    pub approved_by: String,
}

/// Niri-specific configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriConfig {
    pub enabled: bool,
    pub socket_path: Option<PathBuf>,
    pub auto_detect: bool,
    pub keybindings: NiriKeybindings,
    pub actions: NiriActions,
    pub workspaces: NiriWorkspaceConfig,
    pub windows: NiriWindowConfig,
    pub outputs: NiriOutputConfig,
    pub input: NiriInputConfig,
}

impl Default for NiriConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            socket_path: None,
            auto_detect: true,
            keybindings: NiriKeybindings::default(),
            actions: NiriActions::default(),
            workspaces: NiriWorkspaceConfig::default(),
            windows: NiriWindowConfig::default(),
            outputs: NiriOutputConfig::default(),
            input: NiriInputConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriKeybindings {
    pub toggle_screen_reader: String,
    pub toggle_magnifier: String,
    pub toggle_onscreen_keyboard: String,
    pub toggle_high_contrast: String,
    pub toggle_large_cursor: String,
    pub toggle_sticky_keys: String,
    pub toggle_voice_control: String,
    pub toggle_braille: String,
    pub toggle_sign_language: String,
    pub open_a11y_settings: String,
    pub a11y_quick_menu: String,
}

impl Default for NiriKeybindings {
    fn default() -> Self {
        Self {
            toggle_screen_reader: "Super+Alt+S".into(),
            toggle_magnifier: "Super+Alt+M".into(),
            toggle_onscreen_keyboard: "Super+Alt+K".into(),
            toggle_high_contrast: "Super+Alt+H".into(),
            toggle_large_cursor: "Super+Alt+L".into(),
            toggle_sticky_keys: "Super+Alt+Shift+S".into(),
            toggle_voice_control: "Super+Alt+V".into(),
            toggle_braille: "Super+Alt+R".into(),
            toggle_sign_language: "Super+Alt+J".into(),
            open_a11y_settings: "Super+Alt+,".into(),
            a11y_quick_menu: "Super+Alt+/".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriActions {
    pub announce_workspace_change: bool,
    pub announce_window_focus: bool,
    pub announce_window_open_close: bool,
    pub magnify_on_hover: bool,
    pub auto_show_keyboard: bool,
    pub high_contrast_per_workspace: bool,
}

impl Default for NiriActions {
    fn default() -> Self {
        Self {
            announce_workspace_change: true,
            announce_window_focus: true,
            announce_window_open_close: true,
            magnify_on_hover: false,
            auto_show_keyboard: true,
            high_contrast_per_workspace: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriWorkspaceConfig {
    pub announce_names: bool,
    pub announce_numbers: bool,
    pub wrap_navigation: bool,
    pub persist_a11y_settings: bool,
}

impl Default for NiriWorkspaceConfig {
    fn default() -> Self {
        Self {
            announce_names: true,
            announce_numbers: true,
            wrap_navigation: true,
            persist_a11y_settings: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriWindowConfig {
    pub announce_title: bool,
    pub announce_role: bool,
    pub announce_state: bool,
    pub magnify_focused: bool,
    pub high_contrast_focused: bool,
}

impl Default for NiriWindowConfig {
    fn default() -> Self {
        Self {
            announce_title: true,
            announce_role: true,
            announce_state: true,
            magnify_focused: false,
            high_contrast_focused: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriOutputConfig {
    pub announce_changes: bool,
    pub scale_magnifier: bool,
    pub high_contrast_per_output: bool,
}

impl Default for NiriOutputConfig {
    fn default() -> Self {
        Self {
            announce_changes: true,
            scale_magnifier: true,
            high_contrast_per_output: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriInputConfig {
    pub sticky_keys_global: bool,
    pub slow_keys_global: bool,
    pub bounce_keys_global: bool,
    pub mouse_keys_global: bool,
}

impl Default for NiriInputConfig {
    fn default() -> Self {
        Self {
            sticky_keys_global: true,
            slow_keys_global: true,
            bounce_keys_global: true,
            mouse_keys_global: true,
        }
    }
}

/// Logging configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub file: Option<PathBuf>,
    pub max_file_size_mb: u64,
    pub max_files: u32,
    pub json_format: bool,
    pub include_timestamp: bool,
    pub include_thread: bool,
    pub include_location: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".into(),
            file: None,
            max_file_size_mb: 10,
            max_files: 5,
            json_format: false,
            include_timestamp: true,
            include_thread: true,
            include_location: false,
        }
    }
}

/// Profile override for different user configurations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileOverride {
    pub name: String,
    pub description: String,
    pub base_profile: Option<String>,
    pub config_overrides: serde_json::Value,
}

/// Load configuration from file
pub fn load_config(path: &PathBuf) -> Result<A11yConfig, config::ConfigError> {
    let mut builder = config::Config::builder()
        .add_source(config::File::from(path.clone()))
        .add_source(config::Environment::with_prefix("A11Y").separator("__"));

    // Add default config file locations
    if let Some(config_dir) = dirs::config_dir() {
        builder = builder.add_source(config::File::from(config_dir.join("rustos/a11y.toml")).required(false));
    }

    builder.build()?.try_deserialize()
}

/// Save configuration to file
pub fn save_config(config: &A11yConfig, path: &PathBuf) -> Result<(), std::io::Error> {
    let toml = toml::to_string_pretty(config)?;
    std::fs::write(path, toml)
}