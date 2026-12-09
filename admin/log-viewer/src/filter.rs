use regex::Regex;
use std::collections::HashMap;

pub struct LogFilter {
    patterns: Vec<FilterPattern>,
    highlight_colors: HashMap<String, (u8, u8, u8)>,
}

#[derive(Clone)]
pub struct FilterPattern {
    pub regex: Regex,
    pub color: Option<(u8, u8, u8)>,
    pub invert: bool,
}

impl LogFilter {
    pub fn new() -> Self {
        let mut highlight_colors = HashMap::new();
        highlight_colors.insert("error".to_string(), (255, 0, 0));
        highlight_colors.insert("warn".to_string(), (255, 255, 0));
        highlight_colors.insert("info".to_string(), (0, 255, 0));
        highlight_colors.insert("debug".to_string(), (0, 255, 255));
        highlight_colors.insert("crit".to_string(), (255, 0, 255));
        highlight_colors.insert("alert".to_string(), (255, 128, 0));
        highlight_colors.insert("emerg".to_string(), (255, 0, 0));

        Self {
            patterns: Vec::new(),
            highlight_colors,
        }
    }

    pub fn add_pattern(&mut self, pattern: &str, color: Option<(u8, u8, u8)>, invert: bool) -> Result<(), regex::Error> {
        let regex = Regex::new(pattern)?;
        self.patterns.push(FilterPattern { regex, color, invert });
        Ok(())
    }

    pub fn matches(&self, line: &str) -> bool {
        if self.patterns.is_empty() {
            return true;
        }

        for pattern in &self.patterns {
            let matches = pattern.regex.is_match(line);
            if pattern.invert {
                if matches {
                    return false;
                }
            } else {
                if matches {
                    return true;
                }
            }
        }

        // If no positive matches and no invert patterns, return true
        self.patterns.iter().all(|p| p.invert)
    }

    pub fn get_highlight_color(&self, line: &str) -> Option<(u8, u8, u8)> {
        for (keyword, color) in &self.highlight_colors {
            if line.to_lowercase().contains(keyword) {
                return Some(*color);
            }
        }
        None
    }
}

impl Default for LogFilter {
    fn default() -> Self {
        Self::new()
    }
}