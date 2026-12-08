//! Custom widgets for the installer TUI

use ratatui::{
    layout::{Rect, Layout, Constraint, Direction},
    style::{Style, Color, Modifier},
    widgets::{Widget, Block, Borders, BorderType, Paragraph, Gauge, List, ListItem, 
               Table, Row, Cell, Tabs, Wrap, Padding},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::theme::Theme;

/// Custom progress gauge with multiple segments
pub struct MultiProgressGauge {
    segments: Vec<ProgressSegment>,
    show_labels: bool,
    label_width: u16,
}

#[derive(Debug, Clone)]
pub struct ProgressSegment {
    pub label: String,
    pub progress: f32, // 0.0 to 1.0
    pub style: ProgressStyle,
}

#[derive(Debug, Clone, Copy)]
pub enum ProgressStyle {
    Solid,
    Gradient,
    Striped,
}

impl MultiProgressGauge {
    pub fn new() -> Self {
        Self {
            segments: Vec::new(),
            show_labels: true,
            label_width: 20,
        }
    }

    pub fn add_segment(mut self, label: &str, progress: f32) -> Self {
        self.segments.push(ProgressSegment {
            label: label.to_string(),
            progress: progress.clamp(0.0, 1.0),
            style: ProgressStyle::Solid,
        });
        self
    }

    pub fn set_progress(&mut self, index: usize, progress: f32) {
        if let Some(seg) = self.segments.get_mut(index) {
            seg.progress = progress.clamp(0.0, 1.0);
        }
    }
}

impl Widget for MultiProgressGauge {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        if self.segments.is_empty() {
            return;
        }

        let segment_height = if self.show_labels { 2 } else { 1 };
        let total_height = self.segments.len() as u16 * segment_height;
        
        if total_height > area.height {
            return;
        }

        for (i, segment) in self.segments.iter().enumerate() {
            let y = area.y + i as u16 * segment_height;
            
            if self.show_labels {
                // Label
                let label_area = Rect {
                    x: area.x,
                    y,
                    width: self.label_width.min(area.width),
                    height: 1,
                };
                Paragraph::new(segment.label.as_str())
                    .style(Style::default().fg(Color::White))
                    .render(label_area, buf);

                // Progress bar
                let bar_area = Rect {
                    x: area.x + self.label_width + 1,
                    y,
                    width: area.width.saturating_sub(self.label_width + 1),
                    height: 1,
                };
                render_progress_bar(bar_area, buf, segment.progress, segment.style);
            } else {
                let bar_area = Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                };
                render_progress_bar(bar_area, buf, segment.progress, segment.style);
            }
        }
    }
}

fn render_progress_bar(area: Rect, buf: &mut ratatui::buffer::Buffer, progress: f32, style: ProgressStyle) {
    if area.width == 0 {
        return;
    }

    let filled = (area.width as f32 * progress) as u16;
    let empty = area.width - filled;

    for x in 0..area.width {
        let style = if x < filled {
            Style::default().bg(Color::Green).fg(Color::Black)
        } else {
            Style::default().bg(Color::DarkGray).fg(Color::Black)
        };
        
        buf.get_mut(area.x + x, area.y)
            .set_symbol(if x < filled { "█" } else { "░" })
            .set_style(style);
    }
}

/// Disk usage visualization widget
pub struct DiskUsageWidget {
    total: u64,
    used: u64,
    partitions: Vec<PartitionUsage>,
}

#[derive(Debug, Clone)]
pub struct PartitionUsage {
    pub name: String,
    pub size: u64,
    pub used: u64,
    pub fstype: String,
    pub mountpoint: String,
}

impl DiskUsageWidget {
    pub fn new(total: u64, used: u64) -> Self {
        Self {
            total,
            used,
            partitions: Vec::new(),
        }
    }

    pub fn add_partition(mut self, partition: PartitionUsage) -> Self {
        self.partitions.push(partition);
        self
    }
}

impl Widget for DiskUsageWidget {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        if area.height < 5 {
            return;
        }

        // Overall usage bar
        let overall_usage = if self.total > 0 { self.used as f32 / self.total as f32 } else { 0.0 };
        let bar_area = Rect { x: area.x, y: area.y, width: area.width, height: 1 };
        render_usage_bar(bar_area, buf, overall_usage, "Overall");

        // Partition table
        if !self.partitions.is_empty() && area.height > 3 {
            let table_area = Rect {
                x: area.x,
                y: area.y + 2,
                width: area.width,
                height: area.height - 2,
            };
            
            let rows: Vec<Row> = self.partitions.iter().map(|p| {
                let usage = if p.size > 0 { p.used as f32 / p.size as f32 } else { 0.0 };
                let usage_str = format!("{:.1}%", usage * 100.0);
                let size_str = format_bytes(p.size);
                let used_str = format_bytes(p.used);
                
                Row::new(vec![
                    Cell::from(p.name.as_str()),
                    Cell::from(p.mountpoint.as_str()),
                    Cell::from(p.fstype.as_str()),
                    Cell::from(size_str),
                    Cell::from(used_str),
                    Cell::from(usage_str),
                ])
            }).collect();

            let table = Table::new(
                rows,
                [Constraint::Length(15), Constraint::Length(20), Constraint::Length(10), 
                 Constraint::Length(12), Constraint::Length(12), Constraint::Length(10)]
            )
            .header(Row::new(vec!["Partition", "Mountpoint", "FS", "Size", "Used", "Usage%"])
                .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
            .block(ratatui::widgets::Block::default()
                .borders(Borders::ALL)
                .title("Partitions"))
            .row_highlight_style(Style::default().bg(Color::Blue));

            table.render(table_area, buf);
        }
    }
}

fn render_usage_bar(area: Rect, buf: &mut ratatui::buffer::Buffer, usage: f32, label: &str) {
    let filled = (area.width as f32 * usage) as u16;
    
    // Label
    let label_width = label.len() as u16 + 2;
    for (i, ch) in label.chars().enumerate() {
        buf.get_mut(area.x + i as u16, area.y)
            .set_symbol(ch.to_string())
            .set_style(Style::default().fg(Color::White));
    }
    buf.get_mut(area.x + label.len() as u16, area.y).set_symbol(":").set_style(Style::default().fg(Color::White));
    buf.get_mut(area.x + label.len() as u16 + 1, area.y).set_symbol(" ").set_style(Style::default());

    // Bar
    let bar_start = area.x + label_width.min(area.width);
    let bar_width = area.width.saturating_sub(label_width);
    
    for x in 0..bar_width {
        let abs_x = bar_start + x;
        let style = if x < filled {
            Style::default().bg(Color::Green).fg(Color::Black)
        } else {
            Style::default().bg(Color::DarkGray).fg(Color::Black)
        };
        buf.get_mut(abs_x, area.y)
            .set_symbol(if x < filled { "█" } else { "░" })
            .set_style(style);
    }

    // Percentage
    let pct_str = format!("{:.0}%", usage * 100.0);
    let pct_x = area.x + area.width.saturating_sub(pct_str.len() as u16);
    for (i, ch) in pct_str.chars().enumerate() {
        if pct_x + i as u16 < area.x + area.width {
            buf.get_mut(pct_x + i as u16, area.y)
                .set_symbol(ch.to_string())
                .set_style(Style::default().fg(Color::White));
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    
    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

/// Keyboard layout preview widget
pub struct KeyboardPreview {
    layout: String,
    variant: Option<String>,
    keys: Vec<KeyRow>,
}

#[derive(Debug, Clone)]
pub struct KeyRow {
    pub keys: Vec<KeyDef>,
}

#[derive(Debug, Clone)]
pub struct KeyDef {
    pub label: String,
    pub width: u16,
    pub primary: bool,
}

impl KeyboardPreview {
    pub fn new(layout: &str, variant: Option<&str>) -> Self {
        Self {
            layout: layout.to_string(),
            variant: variant.map(|s| s.to_string()),
            keys: Self::generate_keys(layout),
        }
    }

    fn generate_keys(layout: &str) -> Vec<KeyRow> {
        // Simplified US layout
        match layout {
            "us" => vec![
                KeyRow { keys: vec![
                    KeyDef { label: "`".to_string(), width: 2, primary: true },
                    KeyDef { label: "1".to_string(), width: 2, primary: true },
                    KeyDef { label: "2".to_string(), width: 2, primary: true },
                    KeyDef { label: "3".to_string(), width: 2, primary: true },
                    KeyDef { label: "4".to_string(), width: 2, primary: true },
                    KeyDef { label: "5".to_string(), width: 2, primary: true },
                    KeyDef { label: "6".to_string(), width: 2, primary: true },
                    KeyDef { label: "7".to_string(), width: 2, primary: true },
                    KeyDef { label: "8".to_string(), width: 2, primary: true },
                    KeyDef { label: "9".to_string(), width: 2, primary: true },
                    KeyDef { label: "0".to_string(), width: 2, primary: true },
                    KeyDef { label: "-".to_string(), width: 2, primary: true },
                    KeyDef { label: "=".to_string(), width: 2, primary: true },
                    KeyDef { label: "Backspace".to_string(), width: 8, primary: true },
                ]},
                KeyRow { keys: vec![
                    KeyDef { label: "Tab".to_string(), width: 6, primary: true },
                    KeyDef { label: "Q".to_string(), width: 2, primary: true },
                    KeyDef { label: "W".to_string(), width: 2, primary: true },
                    KeyDef { label: "E".to_string(), width: 2, primary: true },
                    KeyDef { label: "R".to_string(), width: 2, primary: true },
                    KeyDef { label: "T".to_string(), width: 2, primary: true },
                    KeyDef { label: "Y".to_string(), width: 2, primary: true },
                    KeyDef { label: "U".to_string(), width: 2, primary: true },
                    KeyDef { label: "I".to_string(), width: 2, primary: true },
                    KeyDef { label: "O".to_string(), width: 2, primary: true },
                    KeyDef { label: "P".to_string(), width: 2, primary: true },
                    KeyDef { label: "[".to_string(), width: 2, primary: true },
                    KeyDef { label: "]".to_string(), width: 2, primary: true },
                    KeyDef { label: "\\".to_string(), width: 2, primary: true },
                ]},
                KeyRow { keys: vec![
                    KeyDef { label: "Caps".to_string(), width: 7, primary: true },
                    KeyDef { label: "A".to_string(), width: 2, primary: true },
                    KeyDef { label: "S".to_string(), width: 2, primary: true },
                    KeyDef { label: "D".to_string(), width: 2, primary: true },
                    KeyDef { label: "F".to_string(), width: 2, primary: true },
                    KeyDef { label: "G".to_string(), width: 2, primary: true },
                    KeyDef { label: "H".to_string(), width: 2, primary: true },
                    KeyDef { label: "J".to_string(), width: 2, primary: true },
                    KeyDef { label: "K".to_string(), width: 2, primary: true },
                    KeyDef { label: "L".to_string(), width: 2, primary: true },
                    KeyDef { label: ";".to_string(), width: 2, primary: true },
                    KeyDef { label: "'".to_string(), width: 2, primary: true },
                    KeyDef { label: "Enter".to_string(), width: 7, primary: true },
                ]},
                KeyRow { keys: vec![
                    KeyDef { label: "Shift".to_string(), width: 8, primary: true },
                    KeyDef { label: "Z".to_string(), width: 2, primary: true },
                    KeyDef { label: "X".to_string(), width: 2, primary: true },
                    KeyDef { label: "C".to_string(), width: 2, primary: true },
                    KeyDef { label: "V".to_string(), width: 2, primary: true },
                    KeyDef { label: "B".to_string(), width: 2, primary: true },
                    KeyDef { label: "N".to_string(), width: 2, primary: true },
                    KeyDef { label: "M".to_string(), width: 2, primary: true },
                    KeyDef { label: ",".to_string(), width: 2, primary: true },
                    KeyDef { label: ".".to_string(), width: 2, primary: true },
                    KeyDef { label: "/".to_string(), width: 2, primary: true },
                    KeyDef { label: "Shift".to_string(), width: 8, primary: true },
                ]},
                KeyRow { keys: vec![
                    KeyDef { label: "Ctrl".to_string(), width: 5, primary: true },
                    KeyDef { label: "Win".to_string(), width: 5, primary: true },
                    KeyDef { label: "Alt".to_string(), width: 5, primary: true },
                    KeyDef { label: "Space".to_string(), width: 30, primary: true },
                    KeyDef { label: "Alt".to_string(), width: 5, primary: true },
                    KeyDef { label: "Win".to_string(), width: 5, primary: true },
                    KeyDef { label: "Menu".to_string(), width: 5, primary: true },
                    KeyDef { label: "Ctrl".to_string(), width: 5, primary: true },
                ]},
            ],
            _ => vec![],
        }
    }
}

impl Widget for KeyboardPreview {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        if self.keys.is_empty() || area.height < self.keys.len() as u16 {
            return;
        }

        for (row_idx, row) in self.keys.iter().enumerate() {
            let y = area.y + row_idx as u16;
            if y >= area.y + area.height {
                break;
            }

            let mut x = area.x;
            for key in &row.keys {
                let key_width = key.width.min(area.width.saturating_sub(x - area.x));
                if key_width == 0 {
                    break;
                }

                let style = if key.primary {
                    Style::default().bg(Color::DarkGray).fg(Color::White)
                } else {
                    Style::default().bg(Color::Black).fg(Color::Gray)
                };

                // Draw key background
                for i in 0..key_width {
                    buf.get_mut(x + i, y).set_style(style);
                }

                // Draw key label
                let label = &key.label;
                let label_x = x + (key_width.saturating_sub(label.len() as u16)) / 2;
                for (i, ch) in label.chars().enumerate() {
                    if label_x + i as u16 < x + key_width {
                        buf.get_mut(label_x + i as u16, y)
                            .set_symbol(ch.to_string())
                            .set_style(style);
                    }
                }

                x += key_width + 1; // Gap between keys
            }
        }
    }
}

/// Timezone selector widget with map
pub struct TimezoneSelector {
    regions: Vec<TimezoneRegion>,
    selected_region: usize,
    selected_zone: usize,
    search_query: String,
}

#[derive(Debug, Clone)]
pub struct TimezoneRegion {
    pub name: String,
    pub zones: Vec<String>,
}

impl TimezoneSelector {
    pub fn new() -> Self {
        Self {
            regions: vec![
                TimezoneRegion { name: "Africa".to_string(), zones: vec!["Africa/Cairo".to_string(), "Africa/Johannesburg".to_string(), "Africa/Lagos".to_string()] },
                TimezoneRegion { name: "America".to_string(), zones: vec!["America/New_York".to_string(), "America/Chicago".to_string(), "America/Denver".to_string(), "America/Los_Angeles".to_string(), "America/Toronto".to_string(), "America/Vancouver".to_string()] },
                TimezoneRegion { name: "Antarctica".to_string(), zones: vec!["Antarctica/McMurdo".to_string()] },
                TimezoneRegion { name: "Arctic".to_string(), zones: vec!["Arctic/Longyearbyen".to_string()] },
                TimezoneRegion { name: "Asia".to_string(), zones: vec!["Asia/Tokyo".to_string(), "Asia/Shanghai".to_string(), "Asia/Seoul".to_string(), "Asia/Dubai".to_string(), "Asia/Singapore".to_string()] },
                TimezoneRegion { name: "Atlantic".to_string(), zones: vec!["Atlantic/Azores".to_string(), "Atlantic/Bermuda".to_string()] },
                TimezoneRegion { name: "Australia".to_string(), zones: vec!["Australia/Sydney".to_string(), "Australia/Melbourne".to_string(), "Australia/Perth".to_string()] },
                TimezoneRegion { name: "Europe".to_string(), zones: vec!["Europe/London".to_string(), "Europe/Paris".to_string(), "Europe/Berlin".to_string(), "Europe/Rome".to_string(), "Europe/Madrid".to_string(), "Europe/Moscow".to_string()] },
                TimezoneRegion { name: "Indian".to_string(), zones: vec!["Indian/Mauritius".to_string()] },
                TimezoneRegion { name: "Pacific".to_string(), zones: vec!["Pacific/Auckland".to_string(), "Pacific/Honolulu".to_string(), "Pacific/Fiji".to_string()] },
                TimezoneRegion { name: "UTC".to_string(), zones: vec!["UTC".to_string()] },
            ],
            selected_region: 0,
            selected_zone: 0,
            search_query: String::new(),
        }
    }

    pub fn selected_timezone(&self) -> Option<String> {
        self.regions.get(self.selected_region)
            .and_then(|r| r.zones.get(self.selected_zone))
            .cloned()
    }
}

impl Widget for TimezoneSelector {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        if area.width < 40 || area.height < 10 {
            return;
        }

        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(25), Constraint::Min(0)])
            .split(area);

        // Region list
        let region_items: Vec<ListItem> = self.regions.iter().enumerate().map(|(i, region)| {
            let style = if i == self.selected_region {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(region.name.as_str()).style(style)
        }).collect();

        let region_list = List::new(region_items)
            .block(ratatui::widgets::Block::default()
                .borders(Borders::ALL)
                .title("Regions"))
            .highlight_style(Style::default().bg(Color::Blue));

        // We can't render stateful widget here easily, so render manually
        for (i, region) in self.regions.iter().enumerate() {
            let y = chunks[0].y + i as u16;
            if y >= chunks[0].y + chunks[0].height {
                break;
            }
            let style = if i == self.selected_region {
                Style::default().bg(Color::Blue).fg(Color::White)
            } else {
                Style::default().fg(Color::White)
            };
            for x in 0..chunks[0].width {
                buf.get_mut(chunks[0].x + x, y).set_style(style);
            }
            for (j, ch) in region.name.chars().enumerate() {
                if chunks[0].x + j as u16 < chunks[0].x + chunks[0].width {
                    buf.get_mut(chunks[0].x + j as u16, y).set_symbol(ch.to_string());
                }
            }
        }

        // Zone list
        if let Some(region) = self.regions.get(self.selected_region) {
            for (i, zone) in region.zones.iter().enumerate() {
                let y = chunks[1].y + i as u16;
                if y >= chunks[1].y + chunks[1].height {
                    break;
                }
                let style = if i == self.selected_zone {
                    Style::default().bg(Color::Green).fg(Color::Black)
                } else {
                    Style::default().fg(Color::White)
                };
                for x in 0..chunks[1].width {
                    buf.get_mut(chunks[1].x + x, y).set_style(style);
                }
                for (j, ch) in zone.chars().enumerate() {
                    if chunks[1].x + j as u16 < chunks[1].x + chunks[1].width {
                        buf.get_mut(chunks[1].x + j as u16, y).set_symbol(ch.to_string());
                    }
                }
            }
        }
    }
}

/// Password strength meter
pub struct PasswordStrengthMeter {
    password: String,
}

impl PasswordStrengthMeter {
    pub fn new(password: &str) -> Self {
        Self { password: password.to_string() }
    }

    pub fn set_password(&mut self, password: &str) {
        self.password = password.to_string();
    }

    fn calculate_strength(&self) -> (u8, &'static str, Color) {
        let len = self.password.len();
        let has_upper = self.password.chars().any(|c| c.is_uppercase());
        let has_lower = self.password.chars().any(|c| c.is_lowercase());
        let has_digit = self.password.chars().any(|c| c.is_ascii_digit());
        let has_symbol = self.password.chars().any(|c| !c.is_alphanumeric());
        
        let mut score = 0;
        if len >= 8 { score += 1; }
        if len >= 12 { score += 1; }
        if len >= 16 { score += 1; }
        if has_upper { score += 1; }
        if has_lower { score += 1; }
        if has_digit { score += 1; }
        if has_symbol { score += 1; }
        
        match score {
            0..=2 => (score, "Very Weak", Color::Red),
            3..=4 => (score, "Weak", Color::LightRed),
            5..=6 => (score, "Fair", Color::Yellow),
            7 => (score, "Strong", Color::Green),
            _ => (score, "Very Strong", Color::LightGreen),
        }
    }
}

impl Widget for PasswordStrengthMeter {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        if area.width < 20 || area.height < 2 {
            return;
        }

        let (score, label, color) = self.calculate_strength();
        let max_score = 7;
        let filled = (area.width as f32 * score as f32 / max_score as f32) as u16;

        // Strength bar
        for x in 0..area.width {
            let style = if x < filled {
                Style::default().bg(color).fg(Color::Black)
            } else {
                Style::default().bg(Color::DarkGray).fg(Color::Black)
            };
            buf.get_mut(area.x + x, area.y)
                .set_symbol("█")
                .set_style(style);
        }

        // Label
        let label_y = area.y + 1;
        let label_x = area.x;
        for (i, ch) in label.chars().enumerate() {
            if label_x + i as u16 < area.x + area.width {
                buf.get_mut(label_x + i as u16, label_y)
                    .set_symbol(ch.to_string())
                    .set_style(Style::default().fg(color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.0 GB");
    }

    #[test]
    fn test_password_strength() {
        let meter = PasswordStrengthMeter::new("weak");
        let (score, label, _) = meter.calculate_strength();
        assert!(score <= 2);
        assert_eq!(label, "Very Weak");

        let meter = PasswordStrengthMeter::new("StrongPass123!");
        let (score, label, _) = meter.calculate_strength();
        assert!(score >= 7);
        assert_eq!(label, "Very Strong");
    }
}