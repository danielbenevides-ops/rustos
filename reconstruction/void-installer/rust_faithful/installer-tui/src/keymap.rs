//! Keybindings for the TUI

use crossterm::event::{KeyCode, KeyModifiers, KeyEvent};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Action that can be triggered by keybindings
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    // Navigation
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    
    // Selection
    Select,
    Toggle,
    Confirm,
    Cancel,
    Back,
    
    // Editing
    Edit,
    Insert,
    Delete,
    Backspace,
    
    // Movement
    NextField,
    PrevField,
    NextTab,
    PrevTab,
    
    // Application
    Quit,
    Help,
    Refresh,
    Save,
    Load,
    
    // Installation
    Install,
    Pause,
    Resume,
    Rollback,
    
    // Debug
    Debug,
    Log,
}

/// Keybinding configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyBindings {
    bindings: HashMap<Action, Vec<KeyEvent>>,
}

impl KeyBindings {
    pub fn new() -> Self {
        let mut bindings = HashMap::new();
        
        // Vim-style navigation
        bindings.insert(Action::Up, vec![
            KeyEvent::new(KeyCode::Up, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('K'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Down, vec![
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('J'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Left, vec![
            KeyEvent::new(KeyCode::Left, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('H'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Right, vec![
            KeyEvent::new(KeyCode::Right, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('L'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::PageUp, vec![
            KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::PageDown, vec![
            KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::Home, vec![
            KeyEvent::new(KeyCode::Home, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::End, vec![
            KeyEvent::new(KeyCode::End, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('G'), KeyModifiers::SHIFT),
        ]);
        
        // Selection
        bindings.insert(Action::Select, vec![
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Toggle, vec![
            KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Confirm, vec![
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Cancel, vec![
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Back, vec![
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE),
        ]);
        
        // Editing
        bindings.insert(Action::Edit, vec![
            KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Insert, vec![
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Delete, vec![
            KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Backspace, vec![
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
        ]);
        
        // Field navigation
        bindings.insert(Action::NextField, vec![
            KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::PrevField, vec![
            KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::NextTab, vec![
            KeyEvent::new(KeyCode::Tab, KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::PrevTab, vec![
            KeyEvent::new(KeyCode::BackTab, KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL),
        ]);
        
        // Application
        bindings.insert(Action::Quit, vec![
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Help, vec![
            KeyEvent::new(KeyCode::F1, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::Refresh, vec![
            KeyEvent::new(KeyCode::F5, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::Save, vec![
            KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::Load, vec![
            KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL),
        ]);
        
        // Installation
        bindings.insert(Action::Install, vec![
            KeyEvent::new(KeyCode::Char('I'), KeyModifiers::CONTROL),
        ]);
        
        bindings.insert(Action::Pause, vec![
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Resume, vec![
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Rollback, vec![
            KeyEvent::new(KeyCode::Char('R'), KeyModifiers::CONTROL),
        ]);
        
        // Debug
        bindings.insert(Action::Debug, vec![
            KeyEvent::new(KeyCode::F12, KeyModifiers::NONE),
        ]);
        
        bindings.insert(Action::Log, vec![
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
        ]);
        
        Self { bindings }
    }

    /// Get key events for an action
    pub fn get(&self, action: Action) -> &[KeyEvent] {
        self.bindings.get(&action).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Check if a key event matches an action
    pub fn matches(&self, event: KeyEvent, action: Action) -> bool {
        self.get(action).iter().any(|&bound| keys_match(bound, event))
    }

    /// Get action for a key event
    pub fn action_for(&self, event: KeyEvent) -> Option<Action> {
        for (&action, keys) in &self.bindings {
            if keys.iter().any(|&bound| keys_match(bound, event)) {
                return Some(action);
            }
        }
        None
    }

    /// Add a custom binding
    pub fn add_binding(&mut self, action: Action, key: KeyEvent) {
        self.bindings.entry(action).or_default().push(key);
    }

    /// Remove a binding
    pub fn remove_binding(&mut self, action: Action, key: KeyEvent) {
        if let Some(keys) = self.bindings.get_mut(&action) {
            keys.retain(|&k| !keys_match(k, key));
        }
    }

    /// Get all bindings for display
    pub fn all_bindings(&self) -> Vec<(Action, Vec<KeyEvent>)> {
        let mut result: Vec<_> = self.bindings.iter()
            .map(|(&a, k)| (a, k.clone()))
            .collect();
        result.sort_by_key(|(a, _)| format!("{:?}", a));
        result
    }
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self::new()
    }
}

/// Check if two key events match
fn keys_match(a: KeyEvent, b: KeyEvent) -> bool {
    a.code == b.code && a.modifiers == b.modifiers
}

/// Key event helper
impl KeyEvent {
    pub fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        Self { code, modifiers, kind: crossterm::event::KeyEventKind::Press, state: crossterm::event::KeyEventState::NONE }
    }
}

/// Format key event for display
pub fn format_key_event(event: KeyEvent) -> String {
    let mut parts = Vec::new();
    
    if event.modifiers.contains(KeyModifiers::CONTROL) {
        parts.push("Ctrl");
    }
    if event.modifiers.contains(KeyModifiers::SHIFT) {
        parts.push("Shift");
    }
    if event.modifiers.contains(KeyModifiers::ALT) {
        parts.push("Alt");
    }
    if event.modifiers.contains(KeyModifiers::META) {
        parts.push("Meta");
    }
    
    let key_str = match event.code {
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Enter => "Enter".to_string(),
        KeyCode::Esc => "Esc".to_string(),
        KeyCode::Backspace => "Backspace".to_string(),
        KeyCode::Tab => "Tab".to_string(),
        KeyCode::BackTab => "Shift+Tab".to_string(),
        KeyCode::Up => "↑".to_string(),
        KeyCode::Down => "↓".to_string(),
        KeyCode::Left => "←".to_string(),
        KeyCode::Right => "→".to_string(),
        KeyCode::PageUp => "PgUp".to_string(),
        KeyCode::PageDown => "PgDn".to_string(),
        KeyCode::Home => "Home".to_string(),
        KeyCode::End => "End".to_string(),
        KeyCode::Delete => "Del".to_string(),
        KeyCode::Insert => "Ins".to_string(),
        KeyCode::F(n) => format!("F{}", n),
        _ => format!("{:?}", event.code),
    };
    
    parts.push(key_str);
    parts.join("+")
}

/// Default keybinding descriptions for help
pub fn default_help_text() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Navigation", "↑/↓ or j/k - Move up/down"),
        ("", "←/→ or h/l - Move left/right"),
        ("", "PgUp/PgDn or Ctrl+u/Ctrl+d - Page up/down"),
        ("", "Home/End or g/G - First/last"),
        ("Selection", "Enter/Space - Select/Confirm"),
        ("", "Space/x - Toggle checkbox"),
        ("", "Esc/q - Cancel/Back"),
        ("Editing", "e/i - Edit field"),
        ("", "Del/d - Delete"),
        ("", "Tab/Ctrl+j - Next field"),
        ("", "Shift+Tab/Ctrl+k - Previous field"),
        ("Tabs", "Ctrl+Tab/Ctrl+n - Next tab"),
        ("", "Ctrl+Shift+Tab/Ctrl+p - Previous tab"),
        ("Application", "Ctrl+q/Q - Quit"),
        ("", "F1/? - Help"),
        ("", "F5/Ctrl+r - Refresh"),
        ("", "Ctrl+s - Save config"),
        ("", "Ctrl+o - Load config"),
        ("Installation", "Ctrl+I - Start install"),
        ("", "p - Pause"),
        ("", "r - Resume"),
        ("", "Ctrl+R - Rollback"),
        ("Debug", "F12 - Debug info"),
        ("", "Ctrl+l - Show logs"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_matching() {
        let bindings = KeyBindings::new();
        
        let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert!(bindings.matches(up, Action::Up));
        
        let j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
        assert!(bindings.matches(j, Action::Down));
        
        let ctrl_q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        assert!(bindings.matches(ctrl_q, Action::Quit));
    }

    #[test]
    fn test_format_key() {
        let event = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);
        assert_eq!(format_key_event(event), "Ctrl+j");
        
        let event = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(format_key_event(event), "↑");
    }
}