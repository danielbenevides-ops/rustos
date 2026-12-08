//! Installation screens

use std::collections::HashMap;
use ratatui::{
    layout::{Rect, Layout, Constraint, Direction, Alignment},
    style::{Style, Color},
    widgets::{Block, Borders, Paragraph, Wrap, List, ListItem, ListState, Gauge, 
               Tabs, Row, Table, TableState, Cell, Clear, Padding},
    Frame,
};
use crossterm::event::{KeyEvent, KeyCode, KeyModifiers};
use unicode_width::UnicodeWidthStr;

use crate::theme::Theme;
use crate::keymap::{KeyBindings, Action};
use crate::components::{Component, Focusable, ComponentId, ComponentResult, 
                        Button, Checkbox, TextInput, SelectList, ListItemData, 
                        ProgressBar, TabContainer, TabData, Form, FormField, Dialog};
use crate::widgets::*;

use installer_core::{
    config::*,
    i18n::*,
    step::*,
};

/// Screen trait
pub trait Screen: Component {
    fn screen_id(&self) -> ScreenId;
    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, theme: &Theme) -> Result<()>;
    fn update_config(&mut self, config: &mut InstallConfig);
    fn validate(&self, config: &InstallConfig) -> Result<()>;
    fn next_screen(&self) -> Option<ScreenId>;
    fn prev_screen(&self) -> Option<ScreenId>;
}

/// Screen manager
pub struct ScreenManager {
    screens: HashMap<ScreenId, Box<dyn Screen>>,
    current_screen: ScreenId,
    screen_order: Vec<ScreenId>,
    component_id_counter: usize,
}

impl ScreenManager {
    pub fn new() -> Self {
        Self {
            screens: HashMap::new(),
            current_screen: ScreenId::Welcome,
            screen_order: vec![
                ScreenId::Welcome,
                ScreenId::Language,
                ScreenId::Keyboard,
                ScreenId::Network,
                ScreenId::Disk,
                ScreenId::Filesystem,
                ScreenId::Encryption,
                ScreenId::Bootloader,
                ScreenId::Users,
                ScreenId::System,
                ScreenId::Packages,
                ScreenId::Summary,
                ScreenId::Confirm,
                ScreenId::Installing,
                ScreenId::Complete,
            ],
            component_id_counter: 0,
        }
    }

    pub fn register(&mut self, screen: Box<dyn Screen>) {
        let id = screen.screen_id();
        self.screens.insert(id, screen);
    }

    pub fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, theme: &Theme) -> Result<()> {
        for screen in self.screens.values_mut() {
            screen.init(config, i18n, theme)?;
        }
        Ok(())
    }

    pub fn current_screen(&self) -> ScreenId {
        self.current_screen
    }

    pub fn set_screen(&mut self, screen: ScreenId) {
        if self.screens.contains_key(&screen) {
            // Unfocus current
            if let Some(current) = self.screens.get_mut(&self.current_screen) {
                current.focus(false);
            }
            self.current_screen = screen;
            // Focus new
            if let Some(new) = self.screens.get_mut(&screen) {
                new.focus(true);
            }
        }
    }

    pub fn next_screen(&mut self) {
        if let Some(pos) = self.screen_order.iter().position(|&s| s == self.current_screen) {
            if pos + 1 < self.screen_order.len() {
                self.set_screen(self.screen_order[pos + 1]);
            }
        }
    }

    pub fn prev_screen(&mut self) {
        if let Some(pos) = self.screen_order.iter().position(|&s| s == self.current_screen) {
            if pos > 0 {
                self.set_screen(self.screen_order[pos - 1]);
            }
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme, i18n: &LocalizationManager) {
        if let Some(screen) = self.screens.get_mut(&self.current_screen) {
            screen.draw(frame, area, theme);
        }
    }

    pub async fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings, config: &mut InstallConfig) -> ComponentResult {
        if let Some(screen) = self.screens.get_mut(&self.current_screen) {
            let result = screen.handle_key(key, keymap);
            
            match result {
                ComponentResult::ChangeScreen(screen_id) => {
                    self.set_screen(screen_id);
                    ComponentResult::Consumed
                }
                ComponentResult::Action(Action::Confirm) => {
                    if screen.validate(config).is_ok() {
                        screen.update_config(config);
                        self.next_screen();
                    }
                    ComponentResult::Consumed
                }
                ComponentResult::Action(Action::Back) => {
                    self.prev_screen();
                    ComponentResult::Consumed
                }
                _ => result,
            }
        } else {
            ComponentResult::None
        }
    }

    pub fn update_progress(&mut self, progress: &ProgressInfo) {
        if let Some(screen) = self.screens.get_mut(&ScreenId::Installing) {
            screen.update_progress(progress);
        }
    }

    fn next_id(&mut self) -> ComponentId {
        let id = ComponentId(self.component_id_counter);
        self.component_id_counter += 1;
        id
    }
}

/// Welcome screen
pub struct WelcomeScreen {
    id: ComponentId,
    focused: bool,
    buttons: Vec<Button>,
    focused_button: usize,
}

impl WelcomeScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(0),
            focused: false,
            buttons: Vec::new(),
            focused_button: 0,
        }
    }
}

impl Screen for WelcomeScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Welcome }

    fn init(&mut self, _config: &InstallConfig, i18n: &LocalizationManager, theme: &Theme) -> Result<()> {
        self.buttons = vec![
            Button::new(self.id, &i18n.t("installer-next")).primary()
                .on_click(|| ComponentResult::ChangeScreen(ScreenId::Language)),
            Button::new(self.id, &i18n.t("installer-quit"))
                .on_click(|| ComponentResult::Action(Action::Quit)),
        ];
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Language) }
    fn prev_screen(&self) -> Option<ScreenId> { None }
}

impl Focusable for WelcomeScreen {
    fn focus(&mut self, focused: bool) { self.focused = focused; }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for WelcomeScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
        use ratatui::layout::{Layout, Constraint, Direction};

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(30),
                Constraint::Length(10),
                Constraint::Percentage(30),
                Constraint::Length(3),
                Constraint::Percentage(10),
            ])
            .split(area);

        // Title
        let title = Paragraph::new("Void Linux Installer")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[1]);

        // Subtitle
        let subtitle = Paragraph::new("A modern, fast, and flexible Linux distribution")
            .style(theme.subtitle())
            .alignment(Alignment::Center);
        frame.render_widget(subtitle, chunks[2]);

        // Buttons
        let button_area = chunks[3];
        let button_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
            .split(button_area);

        for (i, button) in self.buttons.iter_mut().enumerate() {
            button.focus(i == self.focused_button);
            button.draw(frame, button_layout[i], theme);
        }

        // Help
        let help = Paragraph::new("Use Tab/Arrows to navigate, Enter to select")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[4]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::Left) || keymap.matches(key, Action::PrevField) {
            self.focused_button = (self.focused_button + self.buttons.len() - 1) % self.buttons.len();
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Right) || keymap.matches(key, Action::NextField) {
            self.focused_button = (self.focused_button + 1) % self.buttons.len();
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm) {
            return self.buttons[self.focused_button].handle_key(key, keymap);
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Language selection screen
pub struct LanguageScreen {
    id: ComponentId,
    focused: bool,
    list: SelectList<Language>,
}

impl LanguageScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(1),
            focused: false,
            list: SelectList::new(ComponentId(1), "Language"),
        }
    }
}

impl Screen for LanguageScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Language }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        let items: Vec<ListItemData<Language>> = Language::all().iter().map(|lang| {
            ListItemData {
                label: lang.name().to_string(),
                description: Some(lang.code().to_string()),
                data: *lang,
                selected: config.metadata.id.to_string().contains(lang.code()), // placeholder
                enabled: true,
            }
        }).collect();
        
        self.list = self.list.clone().items(items);
        Ok(())
    }

    fn update_config(&mut self, config: &mut InstallConfig) {
        if let Some(selected) = self.list.get_selected() {
            // Would update locale config
        }
    }

    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Keyboard) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Welcome) }
}

impl Focusable for LanguageScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.list.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for LanguageScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        // Title
        let title = Paragraph::new("Select Language")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        // List
        self.list.draw(frame, chunks[1], theme);

        // Help
        let help = Paragraph::new("Use ↑/↓ to navigate, Enter to select")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.list.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Keyboard layout screen
pub struct KeyboardScreen {
    id: ComponentId,
    focused: bool,
    layout_list: SelectList<String>,
    variant_input: Option<TextInput>,
}

impl KeyboardScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(2),
            focused: false,
            layout_list: SelectList::new(ComponentId(2), "Keyboard Layout"),
            variant_input: None,
        }
    }
}

impl Screen for KeyboardScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Keyboard }

    fn init(&mut self, config: &InstallConfig, _i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        let layouts = vec!["us", "uk", "de", "fr", "es", "it", "pt", "ru", "jp", "kr", "cn", "br", "ca", "ch", "cz", "dk", "fi", "gr", "hu", "il", "lv", "no", "pl", "ro", "se", "sk", "tr", "ua"];
        
        let items: Vec<ListItemData<String>> = layouts.iter().map(|layout| {
            ListItemData {
                label: layout.to_string(),
                description: None,
                data: layout.to_string(),
                selected: config.keyboard.layout == *layout,
                enabled: true,
            }
        }).collect();
        
        self.layout_list = self.layout_list.clone().items(items);
        Ok(())
    }

    fn update_config(&mut self, config: &mut InstallConfig) {
        if let Some(selected) = self.layout_list.get_selected() {
            config.keyboard.layout = selected.data.clone();
        }
    }

    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Network) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Language) }
}

impl Focusable for KeyboardScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.layout_list.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for KeyboardScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Select Keyboard Layout")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.layout_list.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Use ↑/↓ to navigate, Enter to select")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.layout_list.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Network configuration screen
pub struct NetworkScreen {
    id: ComponentId,
    focused: bool,
    method_tabs: TabContainer,
}

impl NetworkScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(3),
            focused: false,
            method_tabs: TabContainer::new(ComponentId(3)),
        }
    }
}

impl Screen for NetworkScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Network }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        // DHCP tab
        let dhcp_form = Form::new(self.method_tabs.next_id());
        // Add interface selection, etc.
        
        // Static tab
        let static_form = Form::new(self.method_tabs.next_id());
        
        // Wireless tab
        let wireless_form = Form::new(self.method_tabs.next_id());

        // self.method_tabs.add_tab("DHCP", dhcp_form);
        // self.method_tabs.add_tab("Static", static_form);
        // self.method_tabs.add_tab("Wireless", wireless_form);
        
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Disk) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Keyboard) }
}

impl Focusable for NetworkScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.method_tabs.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for NetworkScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Network Configuration")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.method_tabs.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Tab/Ctrl+Tab to switch tabs, Enter to configure")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.method_tabs.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Disk partitioning screen
pub struct DiskScreen {
    id: ComponentId,
    focused: bool,
    disk_list: SelectList<DiskInfo>,
    partition_table: TableState,
    partitions: Vec<PartitionConfig>,
}

#[derive(Debug, Clone)]
pub struct DiskInfo {
    pub device: String,
    pub size: String,
    pub model: String,
}

impl DiskScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(4),
            focused: false,
            disk_list: SelectList::new(ComponentId(4), "Target Disk"),
            partition_table: TableState::default(),
            partitions: Vec::new(),
        }
    }
}

impl Screen for DiskScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Disk }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        // Would populate from disk manager
        let disks = vec![
            DiskInfo { device: "/dev/sda".to_string(), size: "500 GB".to_string(), model: "Samsung SSD".to_string() },
            DiskInfo { device: "/dev/nvme0n1".to_string(), size: "1 TB".to_string(), model: "WD Black".to_string() },
        ];
        
        let items: Vec<ListItemData<DiskInfo>> = disks.into_iter().map(|disk| {
            ListItemData {
                label: format!("{} ({})", disk.device, disk.size),
                description: Some(disk.model),
                data: disk,
                selected: config.disk.device == disk.device,
                enabled: true,
            }
        }).collect();
        
        self.disk_list = self.disk_list.clone().items(items);
        Ok(())
    }

    fn update_config(&mut self, config: &mut InstallConfig) {
        if let Some(selected) = self.disk_list.get_selected() {
            config.disk.device = selected.data.device.clone();
        }
    }

    fn validate(&self, config: &InstallConfig) -> Result<()> {
        if config.disk.device.is_empty() {
            Err(anyhow::anyhow!("No disk selected"))
        } else {
            Ok(())
        }
    }

    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Filesystem) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Network) }
}

impl Focusable for DiskScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.disk_list.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for DiskScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(10),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Disk Partitioning")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.disk_list.draw(frame, chunks[1], theme);

        // Partition table would go here
        let partition_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title("Partitions")
            .border_style(theme.border(false));
        frame.render_widget(partition_block, chunks[2]);

        let help = Paragraph::new("Select target disk, then configure partitions")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[3]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.disk_list.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Filesystem selection screen
pub struct FilesystemScreen {
    id: ComponentId,
    focused: bool,
    fs_tabs: TabContainer,
}

impl FilesystemScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(5),
            focused: false,
            fs_tabs: TabContainer::new(ComponentId(5)),
        }
    }
}

impl Screen for FilesystemScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Filesystem }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        // Root FS tab
        let root_fs = SelectList::new(self.fs_tabs.next_id(), "Root Filesystem");
        let fs_options = vec!["ext4", "btrfs", "xfs", "f2fs", "zfs"];
        let items: Vec<ListItemData<String>> = fs_options.iter().map(|fs| {
            ListItemData {
                label: fs.to_string(),
                description: None,
                data: fs.to_string(),
                selected: config.filesystem.root_fs == fs.parse().unwrap_or(FilesystemType::Ext4),
                enabled: true,
            }
        }).collect();
        
        // self.fs_tabs.add_tab("Root FS", root_fs.items(items));
        
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Encryption) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Disk) }
}

impl Focusable for FilesystemScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.fs_tabs.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for FilesystemScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Filesystem Selection")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.fs_tabs.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Select filesystem type for each partition")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.fs_tabs.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Encryption screen
pub struct EncryptionScreen {
    id: ComponentId,
    focused: bool,
    form: Form,
}

impl EncryptionScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(6),
            focused: false,
            form: Form::new(ComponentId(6)),
        }
    }
}

impl Screen for EncryptionScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Encryption }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        let enabled = Checkbox::new(self.form.next_id(), "Enable LUKS2 Encryption", config.encryption.is_some());
        let passphrase = TextInput::new(self.form.next_id(), "Passphrase").placeholder("Enter encryption passphrase");
        let confirm = TextInput::new(self.form.next_id(), "Confirm Passphrase").placeholder("Confirm passphrase");
        
        self.form.add_field("Enable Encryption", enabled, false);
        self.form.add_field("Passphrase", passphrase, true);
        self.form.add_field("Confirm", confirm, true);
        
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Bootloader) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Filesystem) }
}

impl Focusable for EncryptionScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.form.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for EncryptionScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Encryption Setup (LUKS2)")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.form.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Tab to navigate fields, Enter to toggle checkbox")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.form.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Bootloader screen
pub struct BootloaderScreen {
    id: ComponentId,
    focused: bool,
    form: Form,
}

impl BootloaderScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(7),
            focused: false,
            form: Form::new(ComponentId(7)),
        }
    }
}

impl Screen for BootloaderScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Bootloader }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        let bootloader_types = vec!["GRUB2", "systemd-boot", "rEFInd", "Limine"];
        let bl_list = SelectList::new(self.form.next_id(), "Bootloader");
        // Add items...
        
        let target_list = SelectList::new(self.form.next_id(), "Target");
        // BIOS/UEFI/Auto
        
        let device_input = TextInput::new(self.form.next_id(), "Device").value(&config.bootloader.device);
        
        // self.form.add_field("Type", bl_list, true);
        // self.form.add_field("Target", target_list, true);
        // self.form.add_field("Device", device_input, true);
        
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Users) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Encryption) }
}

impl Focusable for BootloaderScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.form.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for BootloaderScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Bootloader Installation")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.form.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Configure bootloader for BIOS/UEFI")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.form.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// User accounts screen
pub struct UsersScreen {
    id: ComponentId,
    focused: bool,
    form: Form,
}

impl UsersScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(8),
            focused: false,
            form: Form::new(ComponentId(8)),
        }
    }
}

impl Screen for UsersScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Users }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        // Root password
        let root_pass = TextInput::new(self.form.next_id(), "Root Password").placeholder("Leave empty to lock root");
        let root_confirm = TextInput::new(self.form.next_id(), "Confirm Root Password");
        
        // User creation
        let username = TextInput::new(self.form.next_id(), "Username").placeholder("Enter username");
        let fullname = TextInput::new(self.form.next_id(), "Full Name").placeholder("Optional");
        let user_pass = TextInput::new(self.form.next_id(), "Password").placeholder("User password");
        let user_confirm = TextInput::new(self.form.next_id(), "Confirm Password");
        
        let sudo_check = Checkbox::new(self.form.next_id(), "Grant sudo access", true);
        
        // self.form.add_field("Root Password", root_pass, false);
        // self.form.add_field("Confirm", root_confirm, false);
        // self.form.add_field("Username", username, true);
        // self.form.add_field("Full Name", fullname, false);
        // self.form.add_field("Password", user_pass, true);
        // self.form.add_field("Confirm", user_confirm, true);
        // self.form.add_field("Sudo", sudo_check, false);
        
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::System) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Bootloader) }
}

impl Focusable for UsersScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.form.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for UsersScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("User Accounts")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.form.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Create root and user accounts")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.form.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// System configuration screen
pub struct SystemScreen {
    id: ComponentId,
    focused: bool,
    form: Form,
}

impl SystemScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(9),
            focused: false,
            form: Form::new(ComponentId(9)),
        }
    }
}

impl Screen for SystemScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::System }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        let hostname = TextInput::new(self.form.next_id(), "Hostname").value(&config.system.hostname);
        let timezone = TextInput::new(self.form.next_id(), "Timezone").value(&config.system.timezone);
        let locale = TextInput::new(self.form.next_id(), "Locale").value(&config.system.locale);
        let keymap = TextInput::new(self.form.next_id(), "Keymap").value(&config.system.keymap);
        
        // self.form.add_field("Hostname", hostname, true);
        // self.form.add_field("Timezone", timezone, true);
        // self.form.add_field("Locale", locale, true);
        // self.form.add_field("Keymap", keymap, true);
        
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Packages) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Users) }
}

impl Focusable for SystemScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.form.focus(focused);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for SystemScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("System Configuration")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.form.draw(frame, chunks[1], theme);

        let help = Paragraph::new("Configure hostname, timezone, locale, and services")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[2]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        self.form.handle_key(key, keymap)
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Package selection screen
pub struct PackagesScreen {
    id: ComponentId,
    focused: bool,
    profile_list: SelectList<PackageProfile>,
    package_input: TextInput,
}

impl PackagesScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(10),
            focused: false,
            profile_list: SelectList::new(ComponentId(10), "Package Profile"),
            package_input: TextInput::new(ComponentId(10), "Additional Packages"),
        }
    }
}

impl Screen for PackagesScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Packages }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        let profiles = vec![
            PackageProfile::Minimal,
            PackageProfile::Base,
            PackageProfile::Desktop,
            PackageProfile::Server,
            PackageProfile::Development,
            PackageProfile::Custom,
        ];
        
        let items: Vec<ListItemData<PackageProfile>> = profiles.iter().map(|profile| {
            let label = match profile {
                PackageProfile::Minimal => "Minimal",
                PackageProfile::Base => "Base System",
                PackageProfile::Desktop => "Desktop",
                PackageProfile::Server => "Server",
                PackageProfile::Development => "Development",
                PackageProfile::Custom => "Custom",
            };
            ListItemData {
                label: label.to_string(),
                description: None,
                data: *profile,
                selected: config.packages.profile == *profile,
                enabled: true,
            }
        }).collect();
        
        self.profile_list = self.profile_list.clone().items(items);
        self.package_input = self.package_input.placeholder("Space-separated package names");
        
        Ok(())
    }

    fn update_config(&mut self, config: &mut InstallConfig) {
        if let Some(selected) = self.profile_list.get_selected() {
            config.packages.profile = selected.data;
        }
        if !self.package_input.get_value().is_empty() {
            config.packages.packages = self.package_input.get_value()
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
        }
    }

    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Summary) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::System) }
}

impl Focusable for PackagesScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
        self.profile_list.focus(focused);
        self.package_input.focus(false);
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for PackagesScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(12),
                Constraint::Length(5),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Package Selection")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.profile_list.draw(frame, chunks[1], theme);

        // Additional packages input
        let pkg_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title("Additional Packages")
            .border_style(theme.border(false));
        let pkg_inner = pkg_block.inner(chunks[2]);
        frame.render_widget(pkg_block, chunks[2]);
        self.package_input.draw(frame, pkg_inner, theme);

        let help = Paragraph::new("Select profile, add custom packages if needed")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[4]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if self.profile_list.is_focused() {
            let result = self.profile_list.handle_key(key, keymap);
            if keymap.matches(key, Action::NextField) {
                self.profile_list.focus(false);
                self.package_input.focus(true);
            }
            return result;
        } else {
            return self.package_input.handle_key(key, keymap);
        }
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Summary/Confirmation screen
pub struct SummaryScreen {
    id: ComponentId,
    focused: bool,
    confirm_button: Button,
    back_button: Button,
    focused_button: usize,
}

impl SummaryScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(11),
            focused: false,
            confirm_button: Button::new(ComponentId(11), "Confirm").primary(),
            back_button: Button::new(ComponentId(11), "Back"),
            focused_button: 0,
        }
    }
}

impl Screen for SummaryScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Summary }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        self.confirm_button = self.confirm_button.clone()
            .on_click(|| ComponentResult::ChangeScreen(ScreenId::Confirm));
        self.back_button = self.back_button.clone()
            .on_click(|| ComponentResult::ChangeScreen(ScreenId::Packages));
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Confirm) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Packages) }
}

impl Focusable for SummaryScreen {
    fn focus(&mut self, focused: bool) { 
        self.focused = focused; 
    }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for SummaryScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Installation Summary")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        // Summary content would be rendered here
        let summary_text = "Configuration summary would appear here...";
        let summary = Paragraph::new(summary_text)
            .style(theme.base())
            .wrap(Wrap { trim: true })
            .block(Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title("Summary")
                .border_style(theme.border(false)));
        frame.render_widget(summary, chunks[1]);

        // Buttons
        let button_area = chunks[3];
        let button_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
            .split(button_area);

        self.confirm_button.focus(self.focused_button == 0);
        self.back_button.focus(self.focused_button == 1);
        self.confirm_button.draw(frame, button_layout[0], theme);
        self.back_button.draw(frame, button_layout[1], theme);

        let help = Paragraph::new("Review configuration, then confirm to begin installation")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[3]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::Left) || keymap.matches(key, Action::PrevField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Right) || keymap.matches(key, Action::NextField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm) {
            if self.focused_button == 0 {
                return self.confirm_button.handle_key(key, keymap);
            } else {
                return self.back_button.handle_key(key, keymap);
            }
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Final confirmation screen
pub struct ConfirmScreen {
    id: ComponentId,
    focused: bool,
    install_button: Button,
    cancel_button: Button,
    focused_button: usize,
}

impl ConfirmScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(12),
            focused: false,
            install_button: Button::new(ComponentId(12), "Install Now").primary(),
            cancel_button: Button::new(ComponentId(12), "Cancel"),
            focused_button: 1, // Default to cancel for safety
        }
    }
}

impl Screen for ConfirmScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Confirm }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        self.install_button = self.install_button.clone()
            .on_click(|| ComponentResult::ChangeScreen(ScreenId::Installing));
        self.cancel_button = self.cancel_button.clone()
            .on_click(|| ComponentResult::ChangeScreen(ScreenId::Summary));
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Installing) }
    fn prev_screen(&self) -> Option<ScreenId> { Some(ScreenId::Summary) }
}

impl Focusable for ConfirmScreen {
    fn focus(&mut self, focused: bool) { self.focused = focused; }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for ConfirmScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(8),
                Constraint::Min(0),
                Constraint::Length(3),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Confirm Installation")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        let warning = Paragraph::new(
            "WARNING: This will modify the selected disk!\n\
             All data on the target disk will be LOST.\n\n\
             Please ensure you have backed up any important data.\n\
             This action cannot be undone."
        )
        .style(theme.warning())
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title("⚠ Warning")
            .border_style(theme.warning()));
        frame.render_widget(warning, chunks[1]);

        // Buttons
        let button_area = chunks[3];
        let button_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
            .split(button_area);

        self.install_button.focus(self.focused_button == 0);
        self.cancel_button.focus(self.focused_button == 1);
        self.install_button.draw(frame, button_layout[0], theme);
        self.cancel_button.draw(frame, button_layout[1], theme);

        let help = Paragraph::new("This is your last chance to cancel. Press Install to begin.")
            .style(theme.help())
            .alignment(Alignment::Center);
        frame.render_widget(help, chunks[4]);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::Left) || keymap.matches(key, Action::PrevField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Right) || keymap.matches(key, Action::NextField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm) {
            if self.focused_button == 0 {
                return self.install_button.handle_key(key, keymap);
            } else {
                return self.cancel_button.handle_key(key, keymap);
            }
        }
        if keymap.matches(key, Action::Cancel) || keymap.matches(key, Action::Back) {
            return self.cancel_button.handle_key(key, keymap);
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Installation progress screen
pub struct InstallingScreen {
    id: ComponentId,
    focused: bool,
    progress: ProgressBar,
    log_area: Rect,
    logs: Vec<String>,
    cancel_button: Button,
}

impl InstallingScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(13),
            focused: false,
            progress: ProgressBar::new(ComponentId(13), "Overall Progress"),
            log_area: Rect::default(),
            logs: Vec::new(),
            cancel_button: Button::new(ComponentId(13), "Cancel"),
        }
    }

    pub fn update_progress(&mut self, progress: &ProgressInfo) {
        self.progress.set_progress(progress.overall_progress);
        self.logs.push(format!("[{}] {}", progress.current_step, progress.message));
        if self.logs.len() > 100 {
            self.logs.remove(0);
        }
    }
}

impl Screen for InstallingScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Installing }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        self.cancel_button = self.cancel_button.clone()
            .on_click(|| ComponentResult::Action(Action::Cancel));
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { Some(ScreenId::Complete) }
    fn prev_screen(&self) -> Option<ScreenId> { None }
}

impl Focusable for InstallingScreen {
    fn focus(&mut self, focused: bool) { self.focused = focused; }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for InstallingScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(5),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Installing Void Linux")
            .style(theme.title())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        self.progress.draw(frame, chunks[1], theme);

        // Logs
        let log_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title("Installation Log")
            .border_style(theme.border(false));
        let log_inner = log_block.inner(chunks[2]);
        frame.render_widget(log_block, chunks[2]);

        let log_text = self.logs.join("\n");
        let log_paragraph = Paragraph::new(log_text)
            .style(theme.muted())
            .wrap(Wrap { trim: true });
        frame.render_widget(log_paragraph, log_inner);

        // Cancel button
        self.cancel_button.draw(frame, chunks[3], theme);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::Cancel) {
            return ComponentResult::Action(Action::Cancel);
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Completion screen
pub struct CompleteScreen {
    id: ComponentId,
    focused: bool,
    reboot_button: Button,
    exit_button: Button,
    focused_button: usize,
    success: bool,
}

impl CompleteScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(14),
            focused: false,
            reboot_button: Button::new(ComponentId(14), "Reboot Now").primary(),
            exit_button: Button::new(ComponentId(14), "Exit"),
            focused_button: 0,
            success: true,
        }
    }
}

impl Screen for CompleteScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Complete }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        self.reboot_button = self.reboot_button.clone()
            .on_click(|| ComponentResult::Action(Action::Quit));
        self.exit_button = self.exit_button.clone()
            .on_click(|| ComponentResult::Action(Action::Quit));
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { None }
    fn prev_screen(&self) -> Option<ScreenId> { None }
}

impl Focusable for CompleteScreen {
    fn focus(&mut self, focused: bool) { self.focused = focused; }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for CompleteScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(6),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = if self.success {
            Paragraph::new("Installation Complete!")
        } else {
            Paragraph::new("Installation Failed")
        }.style(if self.success { theme.success() } else { theme.error() })
        .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        let message = if self.success {
            "Void Linux has been successfully installed.\n\nPress 'Reboot Now' to restart into your new system,\nor 'Exit' to return to the live environment."
        } else {
            "The installation encountered an error.\n\nPlease check the logs for details.\nYou can retry or exit to the live environment."
        };
        let msg_paragraph = Paragraph::new(message)
            .style(theme.base())
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .block(Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme.border(false)));
        frame.render_widget(msg_paragraph, chunks[1]);

        // Buttons
        let button_area = chunks[3];
        let button_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
            .split(button_area);

        self.reboot_button.focus(self.focused_button == 0);
        self.exit_button.focus(self.focused_button == 1);
        self.reboot_button.draw(frame, button_layout[0], theme);
        self.exit_button.draw(frame, button_layout[1], theme);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::Left) || keymap.matches(key, Action::PrevField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Right) || keymap.matches(key, Action::NextField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm) {
            if self.focused_button == 0 {
                return self.reboot_button.handle_key(key, keymap);
            } else {
                return self.exit_button.handle_key(key, keymap);
            }
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

/// Error screen
pub struct ErrorScreen {
    id: ComponentId,
    focused: bool,
    error_message: String,
    retry_button: Button,
    exit_button: Button,
    focused_button: usize,
}

impl ErrorScreen {
    pub fn new() -> Self {
        Self {
            id: ComponentId(15),
            focused: false,
            error_message: String::new(),
            retry_button: Button::new(ComponentId(15), "Retry").primary(),
            exit_button: Button::new(ComponentId(15), "Exit"),
            focused_button: 0,
        }
    }

    pub fn set_error(&mut self, message: String) {
        self.error_message = message;
    }
}

impl Screen for ErrorScreen {
    fn screen_id(&self) -> ScreenId { ScreenId::Error }

    fn init(&mut self, config: &InstallConfig, i18n: &LocalizationManager, _theme: &Theme) -> Result<()> {
        self.retry_button = self.retry_button.clone()
            .on_click(|| ComponentResult::ChangeScreen(ScreenId::Confirm));
        self.exit_button = self.exit_button.clone()
            .on_click(|| ComponentResult::Action(Action::Quit));
        Ok(())
    }

    fn update_config(&mut self, _config: &mut InstallConfig) {}
    fn validate(&self, _config: &InstallConfig) -> Result<()> { Ok(()) }
    fn next_screen(&self) -> Option<ScreenId> { None }
    fn prev_screen(&self) -> Option<ScreenId> { None }
}

impl Focusable for ErrorScreen {
    fn focus(&mut self, focused: bool) { self.focused = focused; }
    fn is_focused(&self) -> bool { self.focused }
    fn id(&self) -> ComponentId { self.id }
}

impl Component for ErrorScreen {
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("Installation Error")
            .style(theme.error())
            .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        let error_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title("Error Details")
            .border_style(theme.error());
        let error_inner = error_block.inner(chunks[1]);
        frame.render_widget(error_block, chunks[1]);

        let error_paragraph = Paragraph::new(self.error_message.as_str())
            .style(theme.error())
            .wrap(Wrap { trim: true });
        frame.render_widget(error_paragraph, error_inner);

        // Buttons
        let button_area = chunks[2];
        let button_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
            .split(button_area);

        self.retry_button.focus(self.focused_button == 0);
        self.exit_button.focus(self.focused_button == 1);
        self.retry_button.draw(frame, button_layout[0], theme);
        self.exit_button.draw(frame, button_layout[1], theme);
    }

    fn handle_key(&mut self, key: KeyEvent, keymap: &KeyBindings) -> ComponentResult {
        if keymap.matches(key, Action::Left) || keymap.matches(key, Action::PrevField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Right) || keymap.matches(key, Action::NextField) {
            self.focused_button = (self.focused_button + 1) % 2;
            return ComponentResult::Consumed;
        }
        if keymap.matches(key, Action::Select) || keymap.matches(key, Action::Confirm) {
            if self.focused_button == 0 {
                return self.retry_button.handle_key(key, keymap);
            } else {
                return self.exit_button.handle_key(key, keymap);
            }
        }
        ComponentResult::None
    }

    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_screen_manager() {
        let mut manager = ScreenManager::new();
        assert_eq!(manager.current_screen(), ScreenId::Welcome);
        
        manager.next_screen();
        assert_eq!(manager.current_screen(), ScreenId::Language);
        
        manager.prev_screen();
        assert_eq!(manager.current_screen(), ScreenId::Welcome);
    }
}