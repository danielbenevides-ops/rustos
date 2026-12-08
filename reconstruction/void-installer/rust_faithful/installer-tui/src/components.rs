//! Reusable UI components

use std::any::Any;
use ratatui::{
    layout::{Rect, Alignment},
    style::{Style, Color, Modifier},
    widgets::{Block, Borders, BorderType, Paragraph, List, ListItem, ListState, Gauge, 
               Clear, Padding, Tabs, Row, Table, TableState, Cell, Wrap},
    Frame,
};
use crossterm::event::{KeyEvent, KeyCode, KeyModifiers};
use unicode_width::UnicodeWidthStr;

use crate::theme::Theme;
use crate::keymap::{KeyBindings, Action};

/// Component ID for focus management
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ComponentId(pub usize);

/// Trait for focusable components
pub trait Focusable {
    fn focus(&mut self, focused: bool);
    fn is_focused(&self) -> bool;
    fn id(&self) -> ComponentId;
}

/// Base component trait
pub trait Component: Focusable {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme);
    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Component event result
#[derive(Debug, Clone, PartialEq)]
pub enum ComponentResult {
    None,
    Consumed,
    Action(Action),
    ChangeScreen(ScreenId),
    Popup(Box<dyn Component>),
    ClosePopup,
}

/// Screen ID for navigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ScreenId {
    Welcome,
    Language,
    Keyboard,
    Network,
    Disk,
    Filesystem,
    Encryption,
    Bootloader,
    Users,
    System,
    Packages,
    Summary,
    Confirm,
    Installing,
    Complete,
    Error,
}

impl std::fmt::Display for ScreenId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// Button component
pub struct Button {
    id: ComponentId,
    label: String,
    focused: bool,
    primary: bool,
    callback: Option<Box<dyn Fn() -> ComponentResult>>,
}

impl Button {
    pub fn new(id: ComponentId, label: &str) -> Self {
        Self {
            id,
            label: label.to_string(),
            focused: false,
            primary: false,
            callback: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn on_click<F>(mut self, f: F) -> Self
    where
        F: Fn() -> ComponentResult + 'static,
    {
        self.callback = Some(Box::new(f));
        self
    }
}

impl Focusable for Button {
    fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl Component for Button {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let style = theme.button(self.focused, self.primary);
        let text = if self.focused { format!("[ {} ]", self.label) } else { format!("  {}  ", self.label) };
        
        let paragraph = Paragraph::new(text)
            .style(style)
            .alignment(Alignment::Center);
        
        frame.render_widget(paragraph, area);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if self.focused && (keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm)) {
            if let Some(cb) = &self.callback {
                return cb();
            }
            return ComponentResult::Action(Action::Select);
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Checkbox component
pub struct Checkbox {
    id: ComponentId,
    label: String,
    checked: bool,
    focused: bool,
    callback: Option<Box<dyn Fn(bool) -> ComponentResult>>,
}

impl Checkbox {
    pub fn new(id: ComponentId, label: &str, checked: bool) -> Self {
        Self {
            id,
            label: label.to_string(),
            checked,
            focused: false,
            callback: None,
        }
    }

    pub fn on_change<F>(mut self, f: F) -> Self
    where
        F: Fn(bool) -> ComponentResult + 'static,
    {
        self.callback = Some(Box::new(f));
        self
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }
}

impl Focusable for Checkbox {
    fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl Component for Checkbox {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let style = theme.checkbox(self.checked, self.focused);
        let marker = if self.checked { "☑" } else { "☐" };
        let text = format!("{} {}", marker, self.label);
        
        let paragraph = Paragraph::new(text)
            .style(style);
        
        frame.render_widget(paragraph, area);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if self.focused && (keymap.matches(key, Action::Toggle) || keymap.matches(key, Action::Select)) {
            self.checked = !self.checked;
            if let Some(cb) = &self.callback {
                return cb(self.checked);
            }
            return ComponentResult::Action(Action::Toggle);
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Text input component
pub struct TextInput {
    id: ComponentId,
    label: String,
    value: String,
    placeholder: String,
    focused: bool,
    cursor_pos: usize,
    multiline: bool,
    validator: Option<Box<dyn Fn(&str) -> bool>>,
    callback: Option<Box<dyn Fn(&str) -> ComponentResult>>,
}

impl TextInput {
    pub fn new(id: ComponentId, label: &str) -> Self {
        Self {
            id,
            label: label.to_string(),
            value: String::new(),
            placeholder: String::new(),
            focused: false,
            cursor_pos: 0,
            multiline: false,
            validator: None,
            callback: None,
        }
    }

    pub fn value(mut self, value: &str) -> Self {
        self.value = value.to_string();
        self.cursor_pos = self.value.len();
        self
    }

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.to_string();
        self
    }

    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }

    pub fn validate<F>(mut self, f: F) -> Self
    where
        F: Fn(&str) -> bool + 'static,
    {
        self.validator = Some(Box::new(f));
        self
    }

    pub fn on_change<F>(mut self, f: F) -> Self
    where
        F: Fn(&str) -> ComponentResult + 'static,
    {
        self.callback = Some(Box::new(f));
        self
    }

    pub fn get_value(&self) -> &str {
        &self.value
    }

    fn insert_char(&mut self, c: char) {
        self.value.insert(self.cursor_pos, c);
        self.cursor_pos += 1;
    }

    fn delete_char(&mut self) {
        if self.cursor_pos > 0 {
            self.cursor_pos -= 1;
            self.value.remove(self.cursor_pos);
        }
    }

    fn delete_char_forward(&mut self) {
        if self.cursor_pos < self.value.len() {
            self.value.remove(self.cursor_pos);
        }
    }

    fn move_cursor_left(&mut self) {
        if self.cursor_pos > 0 {
            self.cursor_pos -= 1;
        }
    }

    fn move_cursor_right(&mut self) {
        if self.cursor_pos < self.value.len() {
            self.cursor_pos += 1;
        }
    }

    fn move_cursor_home(&mut self) {
        self.cursor_pos = 0;
    }

    fn move_cursor_end(&mut self) {
        self.cursor_pos = self.value.len();
    }
}

impl Focusable for TextInput {
    fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl Component for TextInput {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let style = theme.input(self.focused);
        
        let display_text = if self.value.is_empty() && !self.focused {
            self.placeholder.as_str()
        } else {
            self.value.as_str()
        };

        let cursor_style = if self.focused {
            Style::default().bg(Color::White).fg(Color::Black)
        } else {
            style
        };

        let paragraph = Paragraph::new(display_text)
            .style(style)
            .block(Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme.border(self.focused))
                .title(self.label.as_str())
            );

        frame.render_widget(paragraph, area);

        // Draw cursor
        if self.focused && area.width > 2 {
            let cursor_x = area.x + 1 + self.cursor_pos.min(area.width as usize - 2) as u16;
            let cursor_y = area.y + 1;
            frame.set_cursor(cursor_x, cursor_y);
        }
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if !self.focused {
            return ComponentResult::None;
        }

        match key.code {
            KeyCode::Char(c) => {
                self.insert_char(c);
                if let Some(cb) = &self.callback {
                    return cb(&self.value);
                }
            }
            KeyCode::Backspace => {
                self.delete_char();
                if let Some(cb) = &self.callback {
                    return cb(&self.value);
                }
            }
            KeyCode::Delete => {
                self.delete_char_forward();
                if let Some(cb) = &self.callback {
                    return cb(&self.value);
                }
            }
            KeyCode::Left => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    self.move_cursor_home();
                } else {
                    self.move_cursor_left();
                }
            }
            KeyCode::Right => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    self.move_cursor_end();
                } else {
                    self.move_cursor_right();
                }
            }
            KeyCode::Home => self.move_cursor_home(),
            KeyCode::End => self.move_cursor_end(),
            KeyCode::Enter => {
                if self.multiline {
                    self.insert_char('\n');
                } else {
                    return ComponentResult::Action(Action::Confirm);
                }
            }
            KeyCode::Esc => return ComponentResult::Action(Action::Cancel),
            _ => return ComponentResult::None,
        }
        
        ComponentResult::Consumed
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Select/List component
pub struct SelectList<T> {
    id: ComponentId,
    label: String,
    items: Vec<ListItemData<T>>,
    state: ListState,
    focused: bool,
    multi_select: bool,
    callback: Option<Box<dyn Fn(&[usize]) -> ComponentResult>>,
}

#[derive(Debug, Clone)]
pub struct ListItemData<T> {
    pub label: String,
    pub description: Option<String>,
    pub data: T,
    pub selected: bool,
    pub enabled: bool,
}

impl<T> SelectList<T> {
    pub fn new(id: ComponentId, label: &str) -> Self {
        Self {
            id,
            label: label.to_string(),
            items: Vec::new(),
            state: ListState::default(),
            focused: false,
            multi_select: false,
            callback: None,
        }
    }

    pub fn items(mut self, items: Vec<ListItemData<T>>) -> Self {
        self.items = items;
        if !self.items.is_empty() {
            self.state.select(Some(0));
        }
        self
    }

    pub fn multi_select(mut self) -> Self {
        self.multi_select = true;
        self
    }

    pub fn on_select<F>(mut self, f: F) -> Self
    where
        F: Fn(&[usize]) -> ComponentResult + 'static,
    {
        self.callback = Some(Box::new(f));
        self
    }

    pub fn selected_indices(&self) -> Vec<usize> {
        if self.multi_select {
            self.items.iter().enumerate()
                .filter(|(_, item)| item.selected)
                .map(|(i, _)| i)
                .collect()
        } else {
            self.state.selected().into_iter().collect()
        }
    }

    pub fn get_selected(&self) -> Option<&ListItemData<T>> {
        self.state.selected().and_then(|i| self.items.get(i))
    }
}

impl<T> Focusable for SelectList<T> {
    fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl<T: 'static> Component for SelectList<T> {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let items: Vec<ListItem> = self.items.iter().enumerate().map(|(i, item)| {
            let style = if self.focused && self.state.selected() == Some(i) {
                theme.selected()
            } else if item.selected {
                theme.success()
            } else if !item.enabled {
                theme.muted()
            } else if i % 2 == 0 {
                theme.table_row(false, true)
            } else {
                theme.table_row(false, false)
            };

            let prefix = if self.multi_select {
                if item.selected { "☑ " } else { "☐ " }
            } else if self.state.selected() == Some(i) {
                "▸ "
            } else {
                "  "
            };

            let mut content = vec![prefix.to_string(), item.label.clone()];
            if let Some(desc) = &item.description {
                content.push(format!(" - {}", desc));
            }

            ListItem::new(content.join("")).style(style)
        }).collect();

        let list = List::new(items)
            .block(Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme.border(self.focused))
                .title(self.label.as_str())
            )
            .highlight_style(theme.selected())
            .highlight_symbol("▸ ");

        frame.render_stateful_widget(list, area, &mut self.state);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if !self.focused || self.items.is_empty() {
            return ComponentResult::None;
        }

        let mut changed = false;
        
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if let Some(selected) = self.state.selected() {
                    if selected > 0 {
                        self.state.select(Some(selected - 1));
                        changed = true;
                    }
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if let Some(selected) = self.state.selected() {
                    if selected + 1 < self.items.len() {
                        self.state.select(Some(selected + 1));
                        changed = true;
                    }
                }
            }
            KeyCode::PageUp => {
                if let Some(selected) = self.state.selected() {
                    let new = selected.saturating_sub(10);
                    self.state.select(Some(new));
                    changed = true;
                }
            }
            KeyCode::PageDown => {
                if let Some(selected) = self.state.selected() {
                    let new = (selected + 10).min(self.items.len() - 1);
                    self.state.select(Some(new));
                    changed = true;
                }
            }
            KeyCode::Home => {
                self.state.select(Some(0));
                changed = true;
            }
            KeyCode::End => {
                self.state.select(Some(self.items.len() - 1));
                changed = true;
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                if self.multi_select {
                    if let Some(selected) = self.state.selected() {
                        self.items[selected].selected = !self.items[selected].selected;
                        changed = true;
                    }
                } else {
                    if let Some(cb) = &self.callback {
                        return cb(&[self.state.selected().unwrap_or(0)]);
                    }
                    return ComponentResult::Action(Action::Select);
                }
            }
            _ => return ComponentResult::None,
        }

        if changed && self.multi_select {
            if let Some(cb) = &self.callback {
                return cb(&self.selected_indices());
            }
        }

        ComponentResult::Consumed
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Progress bar component
pub struct ProgressBar {
    id: ComponentId,
    label: String,
    progress: f32, // 0.0 to 1.0
    show_percentage: bool,
    style: ProgressStyle,
}

#[derive(Debug, Clone, Copy)]
pub enum ProgressStyle {
    Bar,
    Spinner,
    Dots,
}

impl ProgressBar {
    pub fn new(id: ComponentId, label: &str) -> Self {
        Self {
            id,
            label: label.to_string(),
            progress: 0.0,
            show_percentage: true,
            style: ProgressStyle::Bar,
        }
    }

    pub fn set_progress(&mut self, progress: f32) {
        self.progress = progress.clamp(0.0, 1.0);
    }

    pub fn increment(&mut self, delta: f32) {
        self.set_progress(self.progress + delta);
    }
}

impl Focusable for ProgressBar {
    fn focus(&mut self, _focused: bool) {}
    fn is_focused(&self) -> bool { false }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for ProgressBar {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let gauge = Gauge::default()
            .block(Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme.border(false))
                .title(self.label.as_str()))
            .gauge_style(theme.progress_bar())
            .ratio(self.progress as f64)
            .label(if self.show_percentage {
                format!("{:.0}%", self.progress * 100.0)
            } else {
                String::new()
            });

        frame.render_widget(gauge, area);
    }

    fn handle_key(&mut self, _key: KeyEvent, _keymap: &KeyBindings) -> ComponentResult {
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Tab container
pub struct TabContainer {
    id: ComponentId,
    tabs: Vec<TabData>,
    selected: usize,
    focused: bool,
}

#[derive(Debug, Clone)]
pub struct TabData {
    pub title: String,
    pub component: Box<dyn Component>,
}

impl TabContainer {
    pub fn new(id: ComponentId) -> Self {
        Self {
            id,
            tabs: Vec::new(),
            selected: 0,
            focused: false,
        }
    }

    pub fn add_tab<C: Component + 'static>(&mut self, title: &str, component: C) {
        self.tabs.push(TabData {
            title: title.to_string(),
            component: Box::new(component),
        });
    }
}

impl Focusable for TabContainer {
    fn focus(&mut self, focused: bool) {
        self.focused = focused;
        if let Some(tab) = self.tabs.get_mut(self.selected) {
            tab.component.focus(focused);
        }
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl Component for TabContainer {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        if self.tabs.is_empty() {
            return;
        }

        // Draw tab bar
        let tab_titles: Vec<String> = self.tabs.iter().map(|t| t.title.clone()).collect();
        let tabs = Tabs::new(tab_titles)
            .block(Block::default()
                .borders(Borders::BOTTOM)
                .border_style(theme.border(self.focused)))
            .select(self.selected)
            .style(theme.base())
            .highlight_style(theme.focused())
            .divider(" | ");

        let tab_area = Rect { x: area.x, y: area.y, width: area.width, height: 1 };
        frame.render_widget(tabs, tab_area);

        // Draw selected tab content
        let content_area = Rect {
            x: area.x,
            y: area.y + 1,
            width: area.width,
            height: area.height.saturating_sub(1),
        };

        if let Some(tab) = self.tabs.get_mut(self.selected) {
            tab.component.draw(frame, content_area, theme);
        }
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::NextTab) {
            self.selected = (self.selected + 1) % self.tabs.len();
            self.focus(true); // Re-focus new tab
            return ComponentResult::Consumed;
        }
        
        if keymap.matches(key, Action::PrevTab) {
            self.selected = if self.selected == 0 { self.tabs.len() - 1 } else { self.selected - 1 };
            self.focus(true);
            return ComponentResult::Consumed;
        }

        if let Some(tab) = self.tabs.get_mut(self.selected) {
            tab.component.handle_key(key, keymap)
        } else {
            ComponentResult::None
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Form component for grouped inputs
pub struct Form {
    id: ComponentId,
    fields: Vec<FormField>,
    focused_index: usize,
    focused: bool,
}

#[derive(Debug)]
pub struct FormField {
    pub label: String,
    pub component: Box<dyn Component>,
    pub required: bool,
}

impl Form {
    pub fn new(id: ComponentId) -> Self {
        Self {
            id,
            fields: Vec::new(),
            focused_index: 0,
            focused: false,
        }
    }

    pub fn add_field<C: Component + 'static>(&mut self, label: &str, component: C, required: bool) {
        self.fields.push(FormField {
            label: label.to_string(),
            component: Box::new(component),
            required,
        });
    }

    pub fn get_values(&self) -> Vec<String> {
        self.fields.iter().map(|f| {
            if let Some(input) = f.component.as_any().downcast_ref::<TextInput>() {
                input.get_value().to_string()
            } else {
                String::new()
            }
        }).collect()
    }
}

impl Focusable for Form {
    fn focus(&mut self, focused: bool) {
        self.focused = focused;
        if let Some(field) = self.fields.get_mut(self.focused_index) {
            field.component.focus(focused);
        }
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl Component for Form {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        if self.fields.is_empty() {
            return;
        }

        let field_height = area.height / self.fields.len() as u16;
        
        for (i, field) in self.fields.iter_mut().enumerate() {
            let field_area = Rect {
                x: area.x,
                y: area.y + i as u16 * field_height,
                width: area.width,
                height: field_height,
            };
            field.component.draw(frame, field_area, theme);
        }
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::NextField) {
            if self.focused_index + 1 < self.fields.len() {
                self.fields[self.focused_index].component.focus(false);
                self.focused_index += 1;
                self.fields[self.focused_index].component.focus(true);
            }
            return ComponentResult::Consumed;
        }

        if keymap.matches(key, Action::PrevField) {
            if self.focused_index > 0 {
                self.fields[self.focused_index].component.focus(false);
                self.focused_index -= 1;
                self.fields[self.focused_index].component.focus(true);
            }
            return ComponentResult::Consumed;
        }

        if let Some(field) = self.fields.get_mut(self.focused_index) {
            field.component.handle_key(key, keymap)
        } else {
            ComponentResult::None
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Dialog component
pub struct Dialog {
    id: ComponentId,
    title: String,
    message: String,
    buttons: Vec<Button>,
    focused_button: usize,
    callback: Option<Box<dyn Fn(usize) -> ComponentResult>>,
}

impl Dialog {
    pub fn new(id: ComponentId, title: &str, message: &str) -> Self {
        Self {
            id,
            title: title.to_string(),
            message: message.to_string(),
            buttons: Vec::new(),
            focused_button: 0,
            callback: None,
        }
    }

    pub fn add_button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }

    pub fn on_confirm<F>(mut self, f: F) -> Self
    where
        F: Fn(usize) -> ComponentResult + 'static,
    {
        self.callback = Some(Box::new(f));
        self
    }
}

impl Focusable for Dialog {
    fn focus(&mut self, focused: bool) {
        if let Some(btn) = self.buttons.get_mut(self.focused_button) {
            btn.focus(focused);
        }
    }

    fn is_focused(&self) -> bool {
        self.buttons.get(self.focused_button).map(|b| b.is_focused()).unwrap_or(false)
    }

    fn id(&self) -> ComponentId {
        self.id
    }
}

impl Component for Dialog {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
        use ratatui::layout::{Layout, Constraint, Direction};

        // Clear background
        frame.render_widget(Clear, area);

        let block = Block::default()
            .title(self.title.as_str())
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(theme.border(true))
            .style(theme.dialog());

        let inner = block.inner(area);
        frame.render_widget(block, area);

        // Message
        let message_area = Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: inner.height.saturating_sub(3),
        };
        
        let paragraph = Paragraph::new(self.message.as_str())
            .style(theme.base())
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Center);
        frame.render_widget(paragraph, message_area);

        // Buttons
        if !self.buttons.is_empty() {
            let button_width = inner.width / self.buttons.len() as u16;
            let button_area = Rect {
                x: inner.x,
                y: inner.y + inner.height.saturating_sub(2),
                width: inner.width,
                height: 2,
            };

            let button_layout = Layout::default()
                .direction(Direction::Horizontal)
                .constraints(vec![Constraint::Ratio(1, self.buttons.len() as u32); self.buttons.len()])
                .split(button_area);

            for (i, button) in self.buttons.iter_mut().enumerate() {
                button.focus(i == self.focused_button);
                button.draw(frame, button_layout[i], theme);
            }
        }
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if self.buttons.is_empty() {
            return ComponentResult::None;
        }

        if keymap.matches(key, Action::Left) {
            self.focused_button = if self.focused_button == 0 { 
                self.buttons.len() - 1 
            } else { 
                self.focused_button - 1 
            };
            return ComponentResult::Consumed;
        }

        if keymap.matches(key, Action::Right) {
            self.focused_button = (self.focused_button + 1) % self.buttons.len();
            return ComponentResult::Consumed;
        }

        if keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm) {
            if let Some(cb) = &self.callback {
                return cb(self.focused_button);
            }
            return ComponentResult::Action(Action::Select);
        }

        if keymap.matches(key, Action::Cancel) || keymap.matches(key, Action::Back) {
            return ComponentResult::ClosePopup;
        }

        ComponentResult::None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button() {
        let button = Button::new(ComponentId(1), "Test")
            .primary()
            .on_click(|| ComponentResult::Action(Action::Select));
        
        assert_eq!(button.label, "Test");
        assert!(button.primary);
    }

    #[test]
    fn test_checkbox() {
        let mut checkbox = Checkbox::new(ComponentId(1), "Test", false);
        checkbox.focus(true);
        
        let key = KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE);
        let keymap = KeyBindings::new();
        let result = checkbox.handle_key(key, &keymap);
        
        assert_eq!(result, ComponentResult::Action(Action::Toggle));
        assert!(checkbox.is_checked());
    }
}