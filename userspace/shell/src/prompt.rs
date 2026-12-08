//! Shell prompt rendering

use std::collections::HashMap;
use std::time::SystemTime;

pub struct Prompt {
    format: String,
}

impl Prompt {
    pub fn new() -> Self {
        Self {
            format: "\\u@\\h:\\w\\$ ".to_string(),
        }
    }
    
    pub fn render(&self, variables: &HashMap<String, String>, last_exit_code: i32) -> String {
        let mut result = self.format.clone();
        
        // Username
        if let Some(user) = variables.get("USER") {
            result = result.replace("\\u", user);
        }
        
        // Hostname
        if let Some(host) = variables.get("HOSTNAME") {
            result = result.replace("\\h", host);
        }
        
        // Current directory
        if let Some(pwd) = variables.get("PWD") {
            let home = variables.get("HOME").unwrap_or("/");
            let display = if pwd == home {
                "~".to_string()
            } else if pwd.starts_with(&format!("{}/", home)) {
                format!("~{}", &pwd[home.len()..])
            } else {
                pwd.clone()
            };
            result = result.replace("\\w", &display);
            result = result.replace("\\W", &PathBuf::from(pwd).file_name().unwrap_or_default().to_string_lossy());
        }
        
        // Root/user prompt
        let prompt_char = if variables.get("USER") == Some(&"root".to_string()) { "#" } else { "$" };
        result = result.replace("\\$", prompt_char);
        
        // Exit code
        result = result.replace("\\?", &last_exit_code.to_string());
        
        // Time
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let time_str = chrono::DateTime::<chrono::Local>::from_timestamp(now as i64, 0)
            .map(|dt| dt.format("%H:%M:%S").to_string())
            .unwrap_or_default();
        result = result.replace("\\t", &time_str);
        result = result.replace("\\@", &chrono::DateTime::<chrono::Local>::from_timestamp(now as i64, 0)
            .map(|dt| dt.format("%I:%M %p").to_string())
            .unwrap_or_default());
        result = result.replace("\\T", &chrono::DateTime::<chrono::Local>::from_timestamp(now as i64, 0)
            .map(|dt| dt.format("%H:%M:%S").to_string())
            .unwrap_or_default());
        
        // Date
        let date_str = chrono::DateTime::<chrono::Local>::from_timestamp(now as i64, 0)
            .map(|dt| dt.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        result = result.replace("\\d", &date_str);
        
        // Shell name
        result = result.replace("\\s", "rsh");
        
        // History number
        result = result.replace("\\!", "1"); // TODO: actual history number
        
        // Command number
        result = result.replace("\\#", "1"); // TODO: actual command number
        
        // Newline
        result = result.replace("\\n", "\n");
        
        // Raw characters
        result = result.replace("\\[", "");
        result = result.replace("\\]", "");
        
        result
    }
    
    pub fn set_format(&mut self, format: String) {
        self.format = format;
    }
    
    pub fn get_format(&self) -> &str {
        &self.format
    }
}

impl Default for Prompt {
    fn default() -> Self {
        Self::new()
    }
}

use std::path::PathBuf;