//! Key layout management

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{RuntimeKeyLayout, RuntimeKeyRow, RuntimeKeyDefinition, Rectangle, KeyType, KeyAction};
use crate::config::{KeyLayout as ConfigKeyLayout, KeyRow as ConfigKeyRow, KeyDefinition as ConfigKeyDefinition, KeyType as ConfigKeyType, KeyAction as ConfigKeyAction};
use tracing::{debug, info};

/// Key layout manager
pub struct KeyLayoutManager {
    layouts: Arc<RwLock<HashMap<String, RuntimeKeyLayout>>>,
    current_layout: Arc<RwLock<String>>,
    default_layout: String,
}

impl KeyLayoutManager {
    /// Create a new key layout manager
    pub fn new(default_layout: String) -> Self {
        let mut manager = Self {
            layouts: Arc::new(RwLock::new(HashMap::new())),
            current_layout: Arc::new(RwLock::new(default_layout.clone())),
            default_layout,
        };
        
        // Load built-in layouts
        manager.load_builtin_layouts();
        manager
    }

    /// Load built-in keyboard layouts
    fn load_builtin_layouts(&self) {
        // US QWERTY
        self.layouts.blocking_write().insert("us".to_string(), Self::us_qwerty());
        
        // US International
        self.layouts.blocking_write().insert("us-intl".to_string(), Self::us_intl());
        
        // Dvorak
        self.layouts.blocking_write().insert("dvorak".to_string(), Self::dvorak());
        
        // German QWERTZ
        self.layouts.blocking_write().insert("de".to_string(), Self::german());
        
        // French AZERTY
        self.layouts.blocking_write().insert("fr".to_string(), Self::french());
        
        // Spanish
        self.layouts.blocking_write().insert("es".to_string(), Self::spanish());
        
        // Italian
        self.layouts.blocking_write().insert("it".to_string(), Self::italian());
        
        // Russian
        self.layouts.blocking_write().insert("ru".to_string(), Self::russian());
    }

    /// Get a layout by name
    pub async fn get_layout(&self, name: &str) -> Option<RuntimeKeyLayout> {
        self.layouts.read().await.get(name).cloned()
    }

    /// Get current layout
    pub async fn current_layout(&self) -> RuntimeKeyLayout {
        let name = self.current_layout.read().await.clone();
        self.layouts.read().await.get(&name).cloned()
            .unwrap_or_else(|| Self::us_qwerty())
    }

    /// Set current layout
    pub async fn set_layout(&self, name: &str) -> Result<()> {
        if self.layouts.read().await.contains_key(name) {
            *self.current_layout.write().await = name.to_string();
            Ok(())
        } else {
            Err(a11y_core::A11yError::NotFound(format!("Layout not found: {}", name)))
        }
    }

    /// Get available layout names
    pub async fn available_layouts(&self) -> Vec<String> {
        self.layouts.read().await.keys().cloned().collect()
    }

    /// Add custom layout
    pub async fn add_layout(&self, name: String, layout: RuntimeKeyLayout) {
        self.layouts.write().await.insert(name, layout);
    }

    /// Remove layout
    pub async fn remove_layout(&self, name: &str) -> Result<()> {
        if name == self.default_layout {
            return Err(a11y_core::A11yError::InvalidInput("Cannot remove default layout".to_string()));
        }
        self.layouts.write().await.remove(name);
        Ok(())
    }

    /// Convert config layout to runtime layout
    pub fn config_to_runtime(config: ConfigKeyLayout) -> RuntimeKeyLayout {
        let mut key_map = HashMap::new();
        let rows: Vec<RuntimeKeyRow> = config.rows.into_iter().map(|row| {
            let keys: Vec<RuntimeKeyDefinition> = row.keys.into_iter().map(|key| {
                let runtime = RuntimeKeyDefinition {
                    code: key.code.clone(),
                    label: key.label,
                    alternatives: key.alternatives,
                    bounds: Rectangle::default(), // Will be calculated during layout
                    key_type: match key.key_type {
                        ConfigKeyType::Character => KeyType::Character,
                        ConfigKeyType::Modifier => KeyType::Modifier,
                        ConfigKeyType::Special => KeyType::Special,
                        ConfigKeyType::Function => KeyType::Function,
                        ConfigKeyType::Navigation => KeyType::Navigation,
                        ConfigKeyType::Symbol => KeyType::Symbol,
                        ConfigKeyType::Numeric => KeyType::Numeric,
                        ConfigKeyType::Space => KeyType::Space,
                    },
                    action: match key.action {
                        ConfigKeyAction::InsertChar(s) => KeyAction::InsertChar(s),
                        ConfigKeyAction::InsertString(s) => KeyAction::InsertString(s),
                        ConfigKeyAction::SendKey { code, modifiers } => KeyAction::SendKey { code, modifiers },
                        ConfigKeyAction::SetModifier { modifier, state } => KeyAction::SetModifier { modifier, state },
                        ConfigKeyAction::ToggleModifier(m) => KeyAction::ToggleModifier(m),
                        ConfigKeyAction::SwitchLayout(l) => KeyAction::SwitchLayout(l),
                        ConfigKeyAction::NextLayout => KeyAction::NextLayout,
                        ConfigKeyAction::PreviousLayout => KeyAction::PreviousLayout,
                        ConfigKeyAction::ToggleKeyboard => KeyAction::ToggleKeyboard,
                        ConfigKeyAction::HideKeyboard => KeyAction::HideKeyboard,
                        ConfigKeyAction::Custom(c) => KeyAction::Custom(c),
                    },
                };
                key_map.insert(key.code.clone(), runtime.clone());
                runtime
            }).collect();
            RuntimeKeyRow { keys }
        }).collect();

        RuntimeKeyLayout {
            name: config.name,
            variant: config.variant,
            rows,
            key_map,
        }
    }

    // Built-in layouts
    
    fn us_qwerty() -> RuntimeKeyLayout {
        Self::create_layout("us", None, vec![
            // Row 1: Numbers
            vec![
                ("Backquote", "`", vec!["~"], KeyType::Character, KeyAction::InsertChar("`".to_string())),
                ("Digit1", "1", vec!["!"], KeyType::Character, KeyAction::InsertChar("1".to_string())),
                ("Digit2", "2", vec!["@"], KeyType::Character, KeyAction::InsertChar("2".to_string())),
                ("Digit3", "3", vec!["#"], KeyType::Character, KeyAction::InsertChar("3".to_string())),
                ("Digit4", "4", vec!["$"], KeyType::Character, KeyAction::InsertChar("4".to_string())),
                ("Digit5", "5", vec!["%"], KeyType::Character, KeyAction::InsertChar("5".to_string())),
                ("Digit6", "6", vec!["^"], KeyType::Character, KeyAction::InsertChar("6".to_string())),
                ("Digit7", "7", vec!["&"], KeyType::Character, KeyAction::InsertChar("7".to_string())),
                ("Digit8", "8", vec!["*"], KeyType::Character, KeyAction::InsertChar("8".to_string())),
                ("Digit9", "9", vec!["("], KeyType::Character, KeyAction::InsertChar("9".to_string())),
                ("Digit0", "0", vec![")"], KeyType::Character, KeyAction::InsertChar("0".to_string())),
                ("Minus", "-", vec!["_"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("Equal", "=", vec!["+"], KeyType::Character, KeyAction::InsertChar("=".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            // Row 2: QWERTY
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "q", vec!["Q"], KeyType::Character, KeyAction::InsertChar("q".to_string())),
                ("KeyW", "w", vec!["W"], KeyType::Character, KeyAction::InsertChar("w".to_string())),
                ("KeyE", "e", vec!["E", "é", "è", "ê", "ë"], KeyType::Character, KeyAction::InsertChar("e".to_string())),
                ("KeyR", "r", vec!["R"], KeyType::Character, KeyAction::InsertChar("r".to_string())),
                ("KeyT", "t", vec!["T"], KeyType::Character, KeyAction::InsertChar("t".to_string())),
                ("KeyY", "y", vec!["Y"], KeyType::Character, KeyAction::InsertChar("y".to_string())),
                ("KeyU", "u", vec!["U", "ú", "ù", "û", "ü"], KeyType::Character, KeyAction::InsertChar("u".to_string())),
                ("KeyI", "i", vec!["I", "í", "ì", "î", "ï"], KeyType::Character, KeyAction::InsertChar("i".to_string())),
                ("KeyO", "o", vec!["O", "ó", "ò", "ô", "ö"], KeyType::Character, KeyAction::InsertChar("o".to_string())),
                ("KeyP", "p", vec!["P"], KeyType::Character, KeyAction::InsertChar("p".to_string())),
                ("BracketLeft", "[", vec!["{"], KeyType::Character, KeyAction::InsertChar("[".to_string())),
                ("BracketRight", "]", vec!["}"], KeyType::Character, KeyAction::InsertChar("]".to_string())),
                ("Backslash", "\\", vec!["|"], KeyType::Character, KeyAction::InsertChar("\\".to_string())),
            ],
            // Row 3: ASDF
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "a", vec!["A", "á", "à", "â", "ä", "æ"], KeyType::Character, KeyAction::InsertChar("a".to_string())),
                ("KeyS", "s", vec!["S", "ß", "ś"], KeyType::Character, KeyAction::InsertChar("s".to_string())),
                ("KeyD", "d", vec!["D", "ð"], KeyType::Character, KeyAction::InsertChar("d".to_string())),
                ("KeyF", "f", vec!["F"], KeyType::Character, KeyAction::InsertChar("f".to_string())),
                ("KeyG", "g", vec!["G"], KeyType::Character, KeyAction::InsertChar("g".to_string())),
                ("KeyH", "h", vec!["H"], KeyType::Character, KeyAction::InsertChar("h".to_string())),
                ("KeyJ", "j", vec!["J"], KeyType::Character, KeyAction::InsertChar("j".to_string())),
                ("KeyK", "k", vec!["K"], KeyType::Character, KeyAction::InsertChar("k".to_string())),
                ("KeyL", "l", vec!["L"], KeyType::Character, KeyAction::InsertChar("l".to_string())),
                ("Semicolon", ";", vec![":"], KeyType::Character, KeyAction::InsertChar(";".to_string())),
                ("Quote", "'", vec!["\""], KeyType::Character, KeyAction::InsertChar("'".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            // Row 4: ZXCV
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", "z", vec!["Z"], KeyType::Character, KeyAction::InsertChar("z".to_string())),
                ("KeyX", "x", vec!["X"], KeyType::Character, KeyAction::InsertChar("x".to_string())),
                ("KeyC", "c", vec!["C", "ç"], KeyType::Character, KeyAction::InsertChar("c".to_string())),
                ("KeyV", "v", vec!["V"], KeyType::Character, KeyAction::InsertChar("v".to_string())),
                ("KeyB", "b", vec!["B"], KeyType::Character, KeyAction::InsertChar("b".to_string())),
                ("KeyN", "n", vec!["N", "ñ"], KeyType::Character, KeyAction::InsertChar("n".to_string())),
                ("KeyM", "m", vec!["M"], KeyType::Character, KeyAction::InsertChar("m".to_string())),
                ("Comma", ",", vec!["<"], KeyType::Character, KeyAction::InsertChar(",".to_string())),
                ("Period", ".", vec![">"], KeyType::Character, KeyAction::InsertChar(".".to_string())),
                ("Slash", "/", vec!["?"], KeyType::Character, KeyAction::InsertChar("/".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            // Row 5: Space row
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn us_intl() -> RuntimeKeyLayout {
        // Similar to US but with more dead keys for international characters
        let mut layout = Self::us_qwerty();
        layout.name = "us-intl".to_string();
        layout.variant = Some("intl".to_string());
        layout
    }

    fn dvorak() -> RuntimeKeyLayout {
        Self::create_layout("dvorak", None, vec![
            vec![
                ("Backquote", "`", vec!["~"], KeyType::Character, KeyAction::InsertChar("`".to_string())),
                ("Digit1", "1", vec!["!"], KeyType::Character, KeyAction::InsertChar("1".to_string())),
                ("Digit2", "2", vec!["@"], KeyType::Character, KeyAction::InsertChar("2".to_string())),
                ("Digit3", "3", vec!["#"], KeyType::Character, KeyAction::InsertChar("3".to_string())),
                ("Digit4", "4", vec!["$"], KeyType::Character, KeyAction::InsertChar("4".to_string())),
                ("Digit5", "5", vec!["%"], KeyType::Character, KeyAction::InsertChar("5".to_string())),
                ("Digit6", "6", vec!["^"], KeyType::Character, KeyAction::InsertChar("6".to_string())),
                ("Digit7", "7", vec!["&"], KeyType::Character, KeyAction::InsertChar("7".to_string())),
                ("Digit8", "8", vec!["*"], KeyType::Character, KeyAction::InsertChar("8".to_string())),
                ("Digit9", "9", vec!["("], KeyType::Character, KeyAction::InsertChar("9".to_string())),
                ("Digit0", "0", vec![")"], KeyType::Character, KeyAction::InsertChar("0".to_string())),
                ("BracketLeft", "[", vec!["{"], KeyType::Character, KeyAction::InsertChar("[".to_string())),
                ("BracketRight", "]", vec!["}"], KeyType::Character, KeyAction::InsertChar("]".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "'", vec!["\""], KeyType::Character, KeyAction::InsertChar("'".to_string())),
                ("KeyW", ",", vec!["<"], KeyType::Character, KeyAction::InsertChar(",".to_string())),
                ("KeyE", ".", vec![">"], KeyType::Character, KeyAction::InsertChar(".".to_string())),
                ("KeyR", "p", vec!["P"], KeyType::Character, KeyAction::InsertChar("p".to_string())),
                ("KeyT", "y", vec!["Y"], KeyType::Character, KeyAction::InsertChar("y".to_string())),
                ("KeyY", "f", vec!["F"], KeyType::Character, KeyAction::InsertChar("f".to_string())),
                ("KeyU", "g", vec!["G"], KeyType::Character, KeyAction::InsertChar("g".to_string())),
                ("KeyI", "c", vec!["C"], KeyType::Character, KeyAction::InsertChar("c".to_string())),
                ("KeyO", "r", vec!["R"], KeyType::Character, KeyAction::InsertChar("r".to_string())),
                ("KeyP", "l", vec!["L"], KeyType::Character, KeyAction::InsertChar("l".to_string())),
                ("KeyA", "/", vec!["?"], KeyType::Character, KeyAction::InsertChar("/".to_string())),
                ("KeyS", "=", vec!["+"], KeyType::Character, KeyAction::InsertChar("=".to_string())),
                ("Backslash", "\\", vec!["|"], KeyType::Character, KeyAction::InsertChar("\\".to_string())),
            ],
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "a", vec!["A"], KeyType::Character, KeyAction::InsertChar("a".to_string())),
                ("KeyS", "o", vec!["O"], KeyType::Character, KeyAction::InsertChar("o".to_string())),
                ("KeyD", "e", vec!["E"], KeyType::Character, KeyAction::InsertChar("e".to_string())),
                ("KeyF", "u", vec!["U"], KeyType::Character, KeyAction::InsertChar("u".to_string())),
                ("KeyG", "i", vec!["I"], KeyType::Character, KeyAction::InsertChar("i".to_string())),
                ("KeyH", "d", vec!["D"], KeyType::Character, KeyAction::InsertChar("d".to_string())),
                ("KeyJ", "h", vec!["H"], KeyType::Character, KeyAction::InsertChar("h".to_string())),
                ("KeyK", "t", vec!["T"], KeyType::Character, KeyAction::InsertChar("t".to_string())),
                ("KeyL", "n", vec!["N"], KeyType::Character, KeyAction::InsertChar("n".to_string())),
                ("KeyO", "s", vec!["S"], KeyType::Character, KeyAction::InsertChar("s".to_string())),
                ("Semicolon", "-", vec!["_"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", ";", vec![":"], KeyType::Character, KeyAction::InsertChar(";".to_string())),
                ("KeyX", "q", vec!["Q"], KeyType::Character, KeyAction::InsertChar("q".to_string())),
                ("KeyC", "j", vec!["J"], KeyType::Character, KeyAction::InsertChar("j".to_string())),
                ("KeyV", "k", vec!["K"], KeyType::Character, KeyAction::InsertChar("k".to_string())),
                ("KeyB", "x", vec!["X"], KeyType::Character, KeyAction::InsertChar("x".to_string())),
                ("KeyN", "b", vec!["B"], KeyType::Character, KeyAction::InsertChar("b".to_string())),
                ("KeyM", "m", vec!["M"], KeyType::Character, KeyAction::InsertChar("m".to_string())),
                ("Comma", "w", vec!["W"], KeyType::Character, KeyAction::InsertChar("w".to_string())),
                ("Period", "v", vec!["V"], KeyType::Character, KeyAction::InsertChar("v".to_string())),
                ("Slash", "z", vec!["Z"], KeyType::Character, KeyAction::InsertChar("z".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn german() -> RuntimeKeyLayout {
        Self::create_layout("de", None, vec![
            vec![
                ("Backquote", "^", vec!["°"], KeyType::Character, KeyAction::InsertChar("^".to_string())),
                ("Digit1", "1", vec!["!"], KeyType::Character, KeyAction::InsertChar("1".to_string())),
                ("Digit2", "2", vec!["\""], KeyType::Character, KeyAction::InsertChar("2".to_string())),
                ("Digit3", "3", vec!["§"], KeyType::Character, KeyAction::InsertChar("3".to_string())),
                ("Digit4", "4", vec!["$"], KeyType::Character, KeyAction::InsertChar("4".to_string())),
                ("Digit5", "5", vec!["%"], KeyType::Character, KeyAction::InsertChar("5".to_string())),
                ("Digit6", "6", vec!["&"], KeyType::Character, KeyAction::InsertChar("6".to_string())),
                ("Digit7", "7", vec!["/"], KeyType::Character, KeyAction::InsertChar("7".to_string())),
                ("Digit8", "8", vec!["("], KeyType::Character, KeyAction::InsertChar("8".to_string())),
                ("Digit9", "9", vec![")"], KeyType::Character, KeyAction::InsertChar("9".to_string())),
                ("Digit0", "0", vec!["="], KeyType::Character, KeyAction::InsertChar("0".to_string())),
                ("Minus", "ß", vec!["?"], KeyType::Character, KeyAction::InsertChar("ß".to_string())),
                ("Equal", "`", vec!["´"], KeyType::Character, KeyAction::InsertChar("`".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "q", vec!["Q", "@"], KeyType::Character, KeyAction::InsertChar("q".to_string())),
                ("KeyW", "w", vec!["W"], KeyType::Character, KeyAction::InsertChar("w".to_string())),
                ("KeyE", "e", vec!["E", "é", "€"], KeyType::Character, KeyAction::InsertChar("e".to_string())),
                ("KeyR", "r", vec!["R"], KeyType::Character, KeyAction::InsertChar("r".to_string())),
                ("KeyT", "t", vec!["T"], KeyType::Character, KeyAction::InsertChar("t".to_string())),
                ("KeyY", "z", vec!["Z"], KeyType::Character, KeyAction::InsertChar("z".to_string())),
                ("KeyU", "u", vec!["U", "ü"], KeyType::Character, KeyAction::InsertChar("u".to_string())),
                ("KeyI", "i", vec!["I"], KeyType::Character, KeyAction::InsertChar("i".to_string())),
                ("KeyO", "o", vec!["O", "ö"], KeyType::Character, KeyAction::InsertChar("o".to_string())),
                ("KeyP", "p", vec!["P"], KeyType::Character, KeyAction::InsertChar("p".to_string())),
                ("BracketLeft", "ü", vec!["Ü"], KeyType::Character, KeyAction::InsertChar("ü".to_string())),
                ("BracketRight", "+", vec!["*"], KeyType::Character, KeyAction::InsertChar("+".to_string())),
                ("Backslash", "#", vec!["'"], KeyType::Character, KeyAction::InsertChar("#".to_string())),
            ],
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "a", vec!["A", "ä"], KeyType::Character, KeyAction::InsertChar("a".to_string())),
                ("KeyS", "s", vec!["S"], KeyType::Character, KeyAction::InsertChar("s".to_string())),
                ("KeyD", "d", vec!["D"], KeyType::Character, KeyAction::InsertChar("d".to_string())),
                ("KeyF", "f", vec!["F"], KeyType::Character, KeyAction::InsertChar("f".to_string())),
                ("KeyG", "g", vec!["G"], KeyType::Character, KeyAction::InsertChar("g".to_string())),
                ("KeyH", "h", vec!["H"], KeyType::Character, KeyAction::InsertChar("h".to_string())),
                ("KeyJ", "j", vec!["J"], KeyType::Character, KeyAction::InsertChar("j".to_string())),
                ("KeyK", "k", vec!["K"], KeyType::Character, KeyAction::InsertChar("k".to_string())),
                ("KeyL", "l", vec!["L"], KeyType::Character, KeyAction::InsertChar("l".to_string())),
                ("Semicolon", "ö", vec!["Ö"], KeyType::Character, KeyAction::InsertChar("ö".to_string())),
                ("Quote", "ä", vec!["Ä"], KeyType::Character, KeyAction::InsertChar("ä".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", "y", vec!["Y"], KeyType::Character, KeyAction::InsertChar("y".to_string())),
                ("KeyX", "x", vec!["X"], KeyType::Character, KeyAction::InsertChar("x".to_string())),
                ("KeyC", "c", vec!["C"], KeyType::Character, KeyAction::InsertChar("c".to_string())),
                ("KeyV", "v", vec!["V"], KeyType::Character, KeyAction::InsertChar("v".to_string())),
                ("KeyB", "b", vec!["B"], KeyType::Character, KeyAction::InsertChar("b".to_string())),
                ("KeyN", "n", vec!["N"], KeyType::Character, KeyAction::InsertChar("n".to_string())),
                ("KeyM", "m", vec!["M"], KeyType::Character, KeyAction::InsertChar("m".to_string())),
                ("Comma", ",", vec![";"], KeyType::Character, KeyAction::InsertChar(",".to_string())),
                ("Period", ".", vec![":"], KeyType::Character, KeyAction::InsertChar(".".to_string())),
                ("Slash", "-", vec!["_"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn french() -> RuntimeKeyLayout {
        Self::create_layout("fr", None, vec![
            vec![
                ("Backquote", "²", vec!["~"], KeyType::Character, KeyAction::InsertChar("²".to_string())),
                ("Digit1", "&", vec!["1"], KeyType::Character, KeyAction::InsertChar("&".to_string())),
                ("Digit2", "é", vec!["2", "~"], KeyType::Character, KeyAction::InsertChar("é".to_string())),
                ("Digit3", "\"", vec!["3", "#"], KeyType::Character, KeyAction::InsertChar("\"".to_string())),
                ("Digit4", "'", vec!["4", "{"], KeyType::Character, KeyAction::InsertChar("'".to_string())),
                ("Digit5", "(", vec!["5", "["], KeyType::Character, KeyAction::InsertChar("(".to_string())),
                ("Digit6", "-", vec!["6", "|"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("Digit7", "è", vec!["7", "`"], KeyType::Character, KeyAction::InsertChar("è".to_string())),
                ("Digit8", "_", vec!["8", "\\"], KeyType::Character, KeyAction::InsertChar("_".to_string())),
                ("Digit9", "ç", vec!["9", "^"], KeyType::Character, KeyAction::InsertChar("ç".to_string())),
                ("Digit0", "à", vec!["0", "@"], KeyType::Character, KeyAction::InsertChar("à".to_string())),
                ("Minus", ")", vec!["°", "]"}, KeyType::Character, KeyAction::InsertChar(")".to_string())),
                ("Equal", "=", vec!["+", "}"], KeyType::Character, KeyAction::InsertChar("=".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "a", vec!["A", "à", "â", "ä"], KeyType::Character, KeyAction::InsertChar("a".to_string())),
                ("KeyW", "z", vec!["Z"], KeyType::Character, KeyAction::InsertChar("z".to_string())),
                ("KeyE", "e", vec!["E", "é", "è", "ê", "ë", "€"], KeyType::Character, KeyAction::InsertChar("e".to_string())),
                ("KeyR", "r", vec!["R"], KeyType::Character, KeyAction::InsertChar("r".to_string())),
                ("KeyT", "t", vec!["T"], KeyType::Character, KeyAction::InsertChar("t".to_string())),
                ("KeyY", "y", vec!["Y"], KeyType::Character, KeyAction::InsertChar("y".to_string())),
                ("KeyU", "u", vec!["U", "ù", "û", "ü"], KeyType::Character, KeyAction::InsertChar("u".to_string())),
                ("KeyI", "i", vec!["I", "î", "ï"], KeyType::Character, KeyAction::InsertChar("i".to_string())),
                ("KeyO", "o", vec!["O", "ô", "ö"], KeyType::Character, KeyAction::InsertChar("o".to_string())),
                ("KeyP", "p", vec!["P"], KeyType::Character, KeyAction::InsertChar("p".to_string())),
                ("BracketLeft", "^", vec!["¨"], KeyType::Character, KeyAction::InsertChar("^".to_string())),
                ("BracketRight", "$", vec!["£", "¤"], KeyType::Character, KeyAction::InsertChar("$".to_string())),
                ("Backslash", "ù", vec!["%", "ù"], KeyType::Character, KeyAction::InsertChar("ù".to_string())),
            ],
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "q", vec!["Q", "ä"], KeyType::Character, KeyAction::InsertChar("q".to_string())),
                ("KeyS", "s", vec!["S", "ß"], KeyType::Character, KeyAction::InsertChar("s".to_string())),
                ("KeyD", "d", vec!["D"], KeyType::Character, KeyAction::InsertChar("d".to_string())),
                ("KeyF", "f", vec!["F"], KeyType::Character, KeyAction::InsertChar("f".to_string())),
                ("KeyG", "g", vec!["G"], KeyType::Character, KeyAction::InsertChar("g".to_string())),
                ("KeyH", "h", vec!["H"], KeyType::Character, KeyAction::InsertChar("h".to_string())),
                ("KeyJ", "j", vec!["J"], KeyType::Character, KeyAction::InsertChar("j".to_string())),
                ("KeyK", "k", vec!["K"], KeyType::Character, KeyAction::InsertChar("k".to_string())),
                ("KeyL", "l", vec!["L"], KeyType::Character, KeyAction::InsertChar("l".to_string())),
                ("Semicolon", "m", vec!["M", "µ"], KeyType::Character, KeyAction::InsertChar("m".to_string())),
                ("Quote", "ù", vec!["%", "ù"], KeyType::Character, KeyAction::InsertChar("ù".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", "w", vec!["W"], KeyType::Character, KeyAction::InsertChar("w".to_string())),
                ("KeyX", "x", vec!["X"], KeyType::Character, KeyAction::InsertChar("x".to_string())),
                ("KeyC", "c", vec!["C", "ç"], KeyType::Character, KeyAction::InsertChar("c".to_string())),
                ("KeyV", "v", vec!["V"], KeyType::Character, KeyAction::InsertChar("v".to_string())),
                ("KeyB", "b", vec!["B"], KeyType::Character, KeyAction::InsertChar("b".to_string())),
                ("KeyN", "n", vec!["N"], KeyType::Character, KeyAction::InsertChar("n".to_string())),
                ("KeyM", ",", vec!["?", ";"], KeyType::Character, KeyAction::InsertChar(",".to_string())),
                ("Comma", ";", vec![".", ":"], KeyType::Character, KeyAction::InsertChar(";".to_string())),
                ("Period", ":", vec!["/", "!"], KeyType::Character, KeyAction::InsertChar(":".to_string())),
                ("Slash", "!", vec!["§", "/"], KeyType::Character, KeyAction::InsertChar("!".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn spanish() -> RuntimeKeyLayout {
        Self::create_layout("es", None, vec![
            vec![
                ("Backquote", "ª", vec!["º", "\\"], KeyType::Character, KeyAction::InsertChar("ª".to_string())),
                ("Digit1", "1", vec!["!", "|"], KeyType::Character, KeyAction::InsertChar("1".to_string())),
                ("Digit2", "2", vec!["@", "•"], KeyType::Character, KeyAction::InsertChar("2".to_string())),
                ("Digit3", "3", vec!["#", "~"], KeyType::Character, KeyAction::InsertChar("3".to_string())),
                ("Digit4", "4", vec!["$", "¬"], KeyType::Character, KeyAction::InsertChar("4".to_string())),
                ("Digit5", "5", vec!["%", "€"], KeyType::Character, KeyAction::InsertChar("5".to_string())),
                ("Digit6", "6", vec!["&", "¬"], KeyType::Character, KeyAction::InsertChar("6".to_string())),
                ("Digit7", "7", vec!["/", "{"], KeyType::Character, KeyAction::InsertChar("7".to_string())),
                ("Digit8", "8", vec!["(", "["], KeyType::Character, KeyAction::InsertChar("8".to_string())),
                ("Digit9", "9", vec![")", "]"], KeyType::Character, KeyAction::InsertChar("9".to_string())),
                ("Digit0", "0", vec!["=", "}"], KeyType::Character, KeyAction::InsertChar("0".to_string())),
                ("Minus", "'", vec!["?", "¿"], KeyType::Character, KeyAction::InsertChar("'".to_string())),
                ("Equal", "¡", vec!["`", "^"], KeyType::Character, KeyAction::InsertChar("¡".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "q", vec!["Q", "@"], KeyType::Character, KeyAction::InsertChar("q".to_string())),
                ("KeyW", "w", vec!["W"], KeyType::Character, KeyAction::InsertChar("w".to_string())),
                ("KeyE", "e", vec!["E", "é", "€"], KeyType::Character, KeyAction::InsertChar("e".to_string())),
                ("KeyR", "r", vec!["R"], KeyType::Character, KeyAction::InsertChar("r".to_string())),
                ("KeyT", "t", vec!["T"], KeyType::Character, KeyAction::InsertChar("t".to_string())),
                ("KeyY", "y", vec!["Y"], KeyType::Character, KeyAction::InsertChar("y".to_string())),
                ("KeyU", "u", vec!["U", "ú", "ü"], KeyType::Character, KeyAction::InsertChar("u".to_string())),
                ("KeyI", "i", vec!["I", "í"], KeyType::Character, KeyAction::InsertChar("i".to_string())),
                ("KeyO", "o", vec!["O", "ó"], KeyType::Character, KeyAction::InsertChar("o".to_string())),
                ("KeyP", "p", vec!["P"], KeyType::Character, KeyAction::InsertChar("p".to_string())),
                ("BracketLeft", "`", vec!["^", "["], KeyType::Character, KeyAction::InsertChar("`".to_string())),
                ("BracketRight", "+", vec!["*", "]"], KeyType::Character, KeyAction::InsertChar("+".to_string())),
                ("Backslash", "ñ", vec!["Ñ", "#"], KeyType::Character, KeyAction::InsertChar("ñ".to_string())),
            ],
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "a", vec!["A", "á"], KeyType::Character, KeyAction::InsertChar("a".to_string())),
                ("KeyS", "s", vec!["S"], KeyType::Character, KeyAction::InsertChar("s".to_string())),
                ("KeyD", "d", vec!["D"], KeyType::Character, KeyAction::InsertChar("d".to_string())),
                ("KeyF", "f", vec!["F"], KeyType::Character, KeyAction::InsertChar("f".to_string())),
                ("KeyG", "g", vec!["G"], KeyType::Character, KeyAction::InsertChar("g".to_string())),
                ("KeyH", "h", vec!["H"], KeyType::Character, KeyAction::InsertChar("h".to_string())),
                ("KeyJ", "j", vec!["J"], KeyType::Character, KeyAction::InsertChar("j".to_string())),
                ("KeyK", "k", vec!["K"], KeyType::Character, KeyAction::InsertChar("k".to_string())),
                ("KeyL", "l", vec!["L"], KeyType::Character, KeyAction::InsertChar("l".to_string())),
                ("Semicolon", "ñ", vec!["Ñ"], KeyType::Character, KeyAction::InsertChar("ñ".to_string())),
                ("Quote", "ç", vec!["Ç"], KeyType::Character, KeyAction::InsertChar("ç".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", "z", vec!["Z"], KeyType::Character, KeyAction::InsertChar("z".to_string())),
                ("KeyX", "x", vec!["X"], KeyType::Character, KeyAction::InsertChar("x".to_string())),
                ("KeyC", "c", vec!["C"], KeyType::Character, KeyAction::InsertChar("c".to_string())),
                ("KeyV", "v", vec!["V"], KeyType::Character, KeyAction::InsertChar("v".to_string())),
                ("KeyB", "b", vec!["B"], KeyType::Character, KeyAction::InsertChar("b".to_string())),
                ("KeyN", "n", vec!["N"], KeyType::Character, KeyAction::InsertChar("n".to_string())),
                ("KeyM", "m", vec!["M"], KeyType::Character, KeyAction::InsertChar("m".to_string())),
                ("Comma", ",", vec![";", ","], KeyType::Character, KeyAction::InsertChar(",".to_string())),
                ("Period", ".", vec![":", "."], KeyType::Character, KeyAction::InsertChar(".".to_string())),
                ("Slash", "-", vec!["_", "/"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn italian() -> RuntimeKeyLayout {
        Self::create_layout("it", None, vec![
            vec![
                ("Backquote", "\\", vec!["|"], KeyType::Character, KeyAction::InsertChar("\\".to_string())),
                ("Digit1", "1", vec!["!"], KeyType::Character, KeyAction::InsertChar("1".to_string())),
                ("Digit2", "2", vec!["@"], KeyType::Character, KeyAction::InsertChar("2".to_string())),
                ("Digit3", "3", vec!["#"], KeyType::Character, KeyAction::InsertChar("3".to_string())),
                ("Digit4", "4", vec!["$"], KeyType::Character, KeyAction::InsertChar("4".to_string())),
                ("Digit5", "5", vec!["%"], KeyType::Character, KeyAction::InsertChar("5".to_string())),
                ("Digit6", "6", vec!["&"], KeyType::Character, KeyAction::InsertChar("6".to_string())),
                ("Digit7", "7", vec!["/"], KeyType::Character, KeyAction::InsertChar("7".to_string())),
                ("Digit8", "8", vec!["("], KeyType::Character, KeyAction::InsertChar("8".to_string())),
                ("Digit9", "9", vec![")"], KeyType::Character, KeyAction::InsertChar("9".to_string())),
                ("Digit0", "0", vec!["="], KeyType::Character, KeyAction::InsertChar("0".to_string())),
                ("Minus", "'", vec!["?"], KeyType::Character, KeyAction::InsertChar("'".to_string())),
                ("Equal", "ì", vec!["^", "["], KeyType::Character, KeyAction::InsertChar("ì".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "q", vec!["Q", "@"], KeyType::Character, KeyAction::InsertChar("q".to_string())),
                ("KeyW", "w", vec!["W"], KeyType::Character, KeyAction::InsertChar("w".to_string())),
                ("KeyE", "e", vec!["E", "é", "€"], KeyType::Character, KeyAction::InsertChar("e".to_string())),
                ("KeyR", "r", vec!["R"], KeyType::Character, KeyAction::InsertChar("r".to_string())),
                ("KeyT", "t", vec!["T"], KeyType::Character, KeyAction::InsertChar("t".to_string())),
                ("KeyY", "y", vec!["Y"], KeyType::Character, KeyAction::InsertChar("y".to_string())),
                ("KeyU", "u", vec!["U", "ù"], KeyType::Character, KeyAction::InsertChar("u".to_string())),
                ("KeyI", "i", vec!["I", "í"], KeyType::Character, KeyAction::InsertChar("i".to_string())),
                ("KeyO", "o", vec!["O", "ò"], KeyType::Character, KeyAction::InsertChar("o".to_string())),
                ("KeyP", "p", vec!["P"], KeyType::Character, KeyAction::InsertChar("p".to_string())),
                ("BracketLeft", "è", vec!["é", "]"], KeyType::Character, KeyAction::InsertChar("è".to_string())),
                ("BracketRight", "+", vec!["*", "}"], KeyType::Character, KeyAction::InsertChar("+".to_string())),
                ("Backslash", "ò", vec!["à", "#"], KeyType::Character, KeyAction::InsertChar("ò".to_string())),
            ],
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "a", vec!["A", "à", "á"], KeyType::Character, KeyAction::InsertChar("a".to_string())),
                ("KeyS", "s", vec!["S"], KeyType::Character, KeyAction::InsertChar("s".to_string())),
                ("KeyD", "d", vec!["D"], KeyType::Character, KeyAction::InsertChar("d".to_string())),
                ("KeyF", "f", vec!["F"], KeyType::Character, KeyAction::InsertChar("f".to_string())),
                ("KeyG", "g", vec!["G"], KeyType::Character, KeyAction::InsertChar("g".to_string())),
                ("KeyH", "h", vec!["H"], KeyType::Character, KeyAction::InsertChar("h".to_string())),
                ("KeyJ", "j", vec!["J"], KeyType::Character, KeyAction::InsertChar("j".to_string())),
                ("KeyK", "k", vec!["K"], KeyType::Character, KeyAction::InsertChar("k".to_string())),
                ("KeyL", "l", vec!["L"], KeyType::Character, KeyAction::InsertChar("l".to_string())),
                ("Semicolon", "ò", vec!["ç", "]"], KeyType::Character, KeyAction::InsertChar("ò".to_string())),
                ("Quote", "à", vec!["ù", "^"], KeyType::Character, KeyAction::InsertChar("à".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", "z", vec!["Z"], KeyType::Character, KeyAction::InsertChar("z".to_string())),
                ("KeyX", "x", vec!["X"], KeyType::Character, KeyAction::InsertChar("x".to_string())),
                ("KeyC", "c", vec!["C"], KeyType::Character, KeyAction::InsertChar("c".to_string())),
                ("KeyV", "v", vec!["V"], KeyType::Character, KeyAction::InsertChar("v".to_string())),
                ("KeyB", "b", vec!["B"], KeyType::Character, KeyAction::InsertChar("b".to_string())),
                ("KeyN", "n", vec!["N"], KeyType::Character, KeyAction::InsertChar("n".to_string())),
                ("KeyM", "m", vec!["M"], KeyType::Character, KeyAction::InsertChar("m".to_string())),
                ("Comma", ",", vec![";"], KeyType::Character, KeyAction::InsertChar(",".to_string())),
                ("Period", ".", vec![":", "."], KeyType::Character, KeyAction::InsertChar(".".to_string())),
                ("Slash", "-", vec!["_"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn russian() -> RuntimeKeyLayout {
        Self::create_layout("ru", None, vec![
            vec![
                ("Backquote", "ё", vec!["Ё"], KeyType::Character, KeyAction::InsertChar("ё".to_string())),
                ("Digit1", "1", vec!["!"], KeyType::Character, KeyAction::InsertChar("1".to_string())),
                ("Digit2", "2", vec!["\""], KeyType::Character, KeyAction::InsertChar("2".to_string())),
                ("Digit3", "3", vec!["№"], KeyType::Character, KeyAction::InsertChar("3".to_string())),
                ("Digit4", "4", vec![";"], KeyType::Character, KeyAction::InsertChar("4".to_string())),
                ("Digit5", "5", vec!["%"], KeyType::Character, KeyAction::InsertChar("5".to_string())),
                ("Digit6", "6", vec![":"], KeyType::Character, KeyAction::InsertChar("6".to_string())),
                ("Digit7", "7", vec!["?"], KeyType::Character, KeyAction::InsertChar("7".to_string())),
                ("Digit8", "8", vec!["("], KeyType::Character, KeyAction::InsertChar("8".to_string())),
                ("Digit9", "9", vec![")"], KeyType::Character, KeyAction::InsertChar("9".to_string())),
                ("Digit0", "0", vec!["-"], KeyType::Character, KeyAction::InsertChar("0".to_string())),
                ("Minus", "-", vec!["_"], KeyType::Character, KeyAction::InsertChar("-".to_string())),
                ("Equal", "=", vec!["+"], KeyType::Character, KeyAction::InsertChar("=".to_string())),
                ("Backspace", "⌫", vec![], KeyType::Special, KeyAction::SendKey { code: "Backspace".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("Tab", "Tab", vec![], KeyType::Special, KeyAction::SendKey { code: "Tab".to_string(), modifiers: vec![] }),
                ("KeyQ", "й", vec!["Й"], KeyType::Character, KeyAction::InsertChar("й".to_string())),
                ("KeyW", "ц", vec!["Ц"], KeyType::Character, KeyAction::InsertChar("ц".to_string())),
                ("KeyE", "у", vec!["У"], KeyType::Character, KeyAction::InsertChar("у".to_string())),
                ("KeyR", "к", vec!["К"], KeyType::Character, KeyAction::InsertChar("к".to_string())),
                ("KeyT", "е", vec!["Е", "€"], KeyType::Character, KeyAction::InsertChar("е".to_string())),
                ("KeyY", "н", vec!["Н"], KeyType::Character, KeyAction::InsertChar("н".to_string())),
                ("KeyU", "г", vec!["Г"], KeyType::Character, KeyAction::InsertChar("г".to_string())),
                ("KeyI", "ш", vec!["Ш"], KeyType::Character, KeyAction::InsertChar("ш".to_string())),
                ("KeyO", "щ", vec!["Щ"], KeyType::Character, KeyAction::InsertChar("щ".to_string())),
                ("KeyP", "з", vec!["З"], KeyType::Character, KeyAction::InsertChar("з".to_string())),
                ("BracketLeft", "х", vec!["Х"], KeyType::Character, KeyAction::InsertChar("х".to_string())),
                ("BracketRight", "ъ", vec!["Ъ"], KeyType::Character, KeyAction::InsertChar("ъ".to_string())),
                ("Backslash", "/", vec!["|"], KeyType::Character, KeyAction::InsertChar("/".to_string())),
            ],
            vec![
                ("CapsLock", "⇪", vec![], KeyType::Modifier, KeyAction::ToggleModifier("CapsLock".to_string())),
                ("KeyA", "ф", vec!["Ф"], KeyType::Character, KeyAction::InsertChar("ф".to_string())),
                ("KeyS", "ы", vec!["Ы"], KeyType::Character, KeyAction::InsertChar("ы".to_string())),
                ("KeyD", "в", vec!["В"], KeyType::Character, KeyAction::InsertChar("в".to_string())),
                ("KeyF", "а", vec!["А"], KeyType::Character, KeyAction::InsertChar("а".to_string())),
                ("KeyG", "п", vec!["П"], KeyType::Character, KeyAction::InsertChar("п".to_string())),
                ("KeyH", "р", vec!["Р"], KeyType::Character, KeyAction::InsertChar("р".to_string())),
                ("KeyJ", "о", vec!["О"], KeyType::Character, KeyAction::InsertChar("о".to_string())),
                ("KeyK", "л", vec!["Л"], KeyType::Character, KeyAction::InsertChar("л".to_string())),
                ("KeyL", "д", vec!["Д"], KeyType::Character, KeyAction::InsertChar("д".to_string())),
                ("Semicolon", "ж", vec!["Ж"], KeyType::Character, KeyAction::InsertChar("ж".to_string())),
                ("Quote", "э", vec!["Э"], KeyType::Character, KeyAction::InsertChar("э".to_string())),
                ("Enter", "↵", vec![], KeyType::Special, KeyAction::SendKey { code: "Enter".to_string(), modifiers: vec![] }),
            ],
            vec![
                ("ShiftLeft", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
                ("KeyZ", "я", vec!["Я"], KeyType::Character, KeyAction::InsertChar("я".to_string())),
                ("KeyX", "ч", vec!["Ч"], KeyType::Character, KeyAction::InsertChar("ч".to_string())),
                ("KeyC", "с", vec!["С"], KeyType::Character, KeyAction::InsertChar("с".to_string())),
                ("KeyV", "м", vec!["М"], KeyType::Character, KeyAction::InsertChar("м".to_string())),
                ("KeyB", "и", vec!["И"], KeyType::Character, KeyAction::InsertChar("и".to_string())),
                ("KeyN", "т", vec!["Т"], KeyType::Character, KeyAction::InsertChar("т".to_string())),
                ("KeyM", "ь", vec!["Ь"], KeyType::Character, KeyAction::InsertChar("ь".to_string())),
                ("Comma", "б", vec!["Б"], KeyType::Character, KeyAction::InsertChar("б".to_string())),
                ("Period", "ю", vec!["Ю"], KeyType::Character, KeyAction::InsertChar("ю".to_string())),
                ("Slash", ".", vec![",", "/"], KeyType::Character, KeyAction::InsertChar(".".to_string())),
                ("ShiftRight", "⇧", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Shift".to_string(), state: true }),
            ],
            vec![
                ("ControlLeft", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
                ("MetaLeft", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("AltLeft", "Alt", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Alt".to_string(), state: true }),
                ("Space", "Space", vec![], KeyType::Space, KeyAction::InsertChar(" ".to_string())),
                ("AltRight", "AltGr", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "AltGr".to_string(), state: true }),
                ("MetaRight", "⌘", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Super".to_string(), state: true }),
                ("ContextMenu", "☰", vec![], KeyType::Special, KeyAction::SendKey { code: "ContextMenu".to_string(), modifiers: vec![] }),
                ("ControlRight", "Ctrl", vec![], KeyType::Modifier, KeyAction::SetModifier { modifier: "Ctrl".to_string(), state: true }),
            ],
        ])
    }

    fn create_layout(
        name: &str,
        variant: Option<String>,
        rows: Vec<Vec<(&str, &str, Vec<&str>, KeyType, KeyAction)>>,
    ) -> RuntimeKeyLayout {
        let mut key_map = HashMap::new();
        let runtime_rows: Vec<RuntimeKeyRow> = rows.into_iter().map(|row| {
            let keys: Vec<RuntimeKeyDefinition> = row.into_iter().map(|(code, label, alternatives, key_type, action)| {
                let runtime = RuntimeKeyDefinition {
                    code: code.to_string(),
                    label: label.to_string(),
                    alternatives: alternatives.into_iter().map(|s| s.to_string()).collect(),
                    bounds: Rectangle::default(),
                    key_type,
                    action,
                };
                key_map.insert(code.to_string(), runtime.clone());
                runtime
            }).collect();
            RuntimeKeyRow { keys }
        }).collect();

        RuntimeKeyLayout {
            name: name.to_string(),
            variant,
            rows: runtime_rows,
            key_map,
        }
    }
}