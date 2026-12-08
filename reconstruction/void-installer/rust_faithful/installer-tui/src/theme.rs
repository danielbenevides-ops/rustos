//! Theme and styling for the TUI

use ratatui::style::{Color, Style, Modifier};
use ratatui::widgets::BorderType;

/// Color palette
pub struct Palette {
    pub bg: Color,
    pub fg: Color,
    pub bg_light: Color,
    pub fg_dark: Color,
    pub primary: Color,
    pub primary_light: Color,
    pub secondary: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,
    pub border: Color,
    pub border_focus: Color,
    pub selection: Color,
    pub selection_text: Color,
}

impl Palette {
    /// Default dark theme (Void Linux inspired)
    pub fn void_dark() -> Self {
        Self {
            bg: Color::Rgb(0x1a, 0x1a, 0x2e),       // Deep purple-black
            fg: Color::Rgb(0xe0, 0xe0, 0xe0),       // Light gray
            bg_light: Color::Rgb(0x25, 0x25, 0x45), // Slightly lighter
            fg_dark: Color::Rgb(0x80, 0x80, 0x90),  // Muted gray
            primary: Color::Rgb(0x6c, 0x5c, 0xe7),  // Void purple
            primary_light: Color::Rgb(0x8a, 0x7c, 0xff),
            secondary: Color::Rgb(0x00, 0xd4, 0xff), // Cyan accent
            accent: Color::Rgb(0xff, 0x6b, 0x6b),   // Coral red
            success: Color::Rgb(0x00, 0xe6, 0x76),  // Green
            warning: Color::Rgb(0xff, 0xbe, 0x0b),  // Amber
            error: Color::Rgb(0xff, 0x47, 0x57),    // Red
            info: Color::Rgb(0x00, 0xd4, 0xff),     // Cyan
            border: Color::Rgb(0x3d, 0x3d, 0x5c),
            border_focus: Color::Rgb(0x6c, 0x5c, 0xe7),
            selection: Color::Rgb(0x6c, 0x5c, 0xe7),
            selection_text: Color::Rgb(0xff, 0xff, 0xff),
        }
    }

    /// Light theme
    pub fn void_light() -> Self {
        Self {
            bg: Color::Rgb(0xf8, 0xf8, 0xfc),
            fg: Color::Rgb(0x2d, 0x2d, 0x44),
            bg_light: Color::Rgb(0xe8, 0xe8, 0xf0),
            fg_dark: Color::Rgb(0x6d, 0x6d, 0x80),
            primary: Color::Rgb(0x5c, 0x4c, 0xd7),
            primary_light: Color::Rgb(0x7a, 0x6c, 0xf7),
            secondary: Color::Rgb(0x00, 0xb4, 0xdf),
            accent: Color::Rgb(0xe0, 0x5b, 0x5b),
            success: Color::Rgb(0x00, 0xc6, 0x66),
            warning: Color::Rgb(0xde, 0x9e, 0x0b),
            error: Color::Rgb(0xe0, 0x37, 0x47),
            info: Color::Rgb(0x00, 0xb4, 0xdf),
            border: Color::Rgb(0xc8, 0xc8, 0xd8),
            border_focus: Color::Rgb(0x5c, 0x4c, 0xd7),
            selection: Color::Rgb(0x5c, 0x4c, 0xd7),
            selection_text: Color::Rgb(0xff, 0xff, 0xff),
        }
    }

    /// High contrast theme for accessibility
    pub fn high_contrast() -> Self {
        Self {
            bg: Color::Black,
            fg: Color::White,
            bg_light: Color::Rgb(0x33, 0x33, 0x33),
            fg_dark: Color::Rgb(0xaa, 0xaa, 0xaa),
            primary: Color::Yellow,
            primary_light: Color::Rgb(0xff, 0xff, 0x88),
            secondary: Color::Cyan,
            accent: Color::Red,
            success: Color::Green,
            warning: Color::Yellow,
            error: Color::Red,
            info: Color::Cyan,
            border: Color::White,
            border_focus: Color::Yellow,
            selection: Color::Yellow,
            selection_text: Color::Black,
        }
    }
}

/// Theme configuration
#[derive(Clone)]
pub struct Theme {
    pub palette: Palette,
    pub border_type: BorderType,
    pub show_icons: bool,
    pub compact_mode: bool,
}

impl Theme {
    pub fn new(palette: Palette) -> Self {
        Self {
            palette,
            border_type: BorderType::Rounded,
            show_icons: true,
            compact_mode: false,
        }
    }

    pub fn dark() -> Self {
        Self::new(Palette::void_dark())
    }

    pub fn light() -> Self {
        Self::new(Palette::void_light())
    }

    pub fn high_contrast() -> Self {
        Self::new(Palette::high_contrast())
    }

    /// Base style
    pub fn base(&self) -> Style {
        Style::default()
            .fg(self.palette.fg)
            .bg(self.palette.bg)
    }

    /// Focused style
    pub fn focused(&self) -> Style {
        Style::default()
            .fg(self.palette.fg)
            .bg(self.palette.bg_light)
            .add_modifier(Modifier::BOLD)
    }

    /// Title style
    pub fn title(&self) -> Style {
        Style::default()
            .fg(self.palette.primary)
            .bg(self.palette.bg)
            .add_modifier(Modifier::BOLD)
    }

    /// Subtitle style
    pub fn subtitle(&self) -> Style {
        Style::default()
            .fg(self.palette.secondary)
            .bg(self.palette.bg)
    }

    /// Error style
    pub fn error(&self) -> Style {
        Style::default()
            .fg(self.palette.error)
            .bg(self.palette.bg)
            .add_modifier(Modifier::BOLD)
    }

    /// Warning style
    pub fn warning(&self) -> Style {
        Style::default()
            .fg(self.palette.warning)
            .bg(self.palette.bg)
    }

    /// Success style
    pub fn success(&self) -> Style {
        Style::default()
            .fg(self.palette.success)
            .bg(self.palette.bg)
    }

    /// Info style
    pub fn info(&self) -> Style {
        Style::default()
            .fg(self.palette.info)
            .bg(self.palette.bg)
    }

    /// Muted style
    pub fn muted(&self) -> Style {
        Style::default()
            .fg(self.palette.fg_dark)
            .bg(self.palette.bg)
    }

    /// Selection style
    pub fn selected(&self) -> Style {
        Style::default()
            .fg(self.palette.selection_text)
            .bg(self.palette.selection)
            .add_modifier(Modifier::BOLD)
    }

    /// Border style
    pub fn border(&self, focused: bool) -> Style {
        Style::default()
            .fg(if focused { self.palette.border_focus } else { self.palette.border })
            .bg(self.palette.bg)
    }

    /// Progress bar style
    pub fn progress_bar(&self) -> Style {
        Style::default()
            .fg(self.palette.primary)
            .bg(self.palette.bg_light)
    }

    /// Progress bar completed style
    pub fn progress_completed(&self) -> Style {
        Style::default()
            .fg(self.palette.success)
            .bg(self.palette.bg_light)
    }

    /// Input field style
    pub fn input(&self, focused: bool) -> Style {
        if focused {
            self.focused()
        } else {
            Style::default()
                .fg(self.palette.fg)
                .bg(self.palette.bg_light)
        }
    }

    /// Button style
    pub fn button(&self, focused: bool, primary: bool) -> Style {
        if focused {
            if primary {
                Style::default()
                    .fg(self.palette.selection_text)
                    .bg(self.palette.primary)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(self.palette.fg)
                    .bg(self.palette.selection)
                    .add_modifier(Modifier::BOLD)
            }
        } else if primary {
            Style::default()
                .fg(self.palette.primary)
                .bg(self.palette.bg_light)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(self.palette.fg_dark)
                .bg(self.palette.bg_light)
        }
    }

    /// Checkbox style
    pub fn checkbox(&self, checked: bool, focused: bool) -> Style {
        if checked {
            Style::default()
                .fg(self.palette.primary)
                .bg(if focused { self.palette.bg_light } else { self.palette.bg })
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(self.palette.fg_dark)
                .bg(if focused { self.palette.bg_light } else { self.palette.bg })
        }
    }

    /// Table header style
    pub fn table_header(&self) -> Style {
        Style::default()
            .fg(self.palette.primary)
            .bg(self.palette.bg_light)
            .add_modifier(Modifier::BOLD)
    }

    /// Table row style
    pub fn table_row(&self, selected: bool, even: bool) -> Style {
        if selected {
            self.selected()
        } else if even {
            Style::default()
                .fg(self.palette.fg)
                .bg(self.palette.bg)
        } else {
            Style::default()
                .fg(self.palette.fg)
                .bg(self.palette.bg_light)
        }
    }

    /// Help text style
    pub fn help(&self) -> Style {
        Style::default()
            .fg(self.palette.fg_dark)
            .bg(self.palette.bg)
    }

    /// Keybinding style
    pub fn keybinding(&self) -> Style {
        Style::default()
            .fg(self.palette.secondary)
            .bg(self.palette.bg)
            .add_modifier(Modifier::BOLD)
    }

    /// Dialog style
    pub fn dialog(&self) -> Style {
        Style::default()
            .fg(self.palette.fg)
            .bg(self.palette.bg_light)
    }

    /// Scrollbar style
    pub fn scrollbar(&self) -> Style {
        Style::default()
            .fg(self.palette.primary)
            .bg(self.palette.bg)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}