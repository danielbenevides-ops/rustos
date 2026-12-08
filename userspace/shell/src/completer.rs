//! Shell tab completion

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use reedline::{Completer, Suggestion};
use which;

pub struct ShellCompleter {
    builtins: Vec<String>,
    commands: Vec<String>,
}

impl ShellCompleter {
    pub fn new() -> Self {
        let builtins = vec![
            "cd", "pwd", "pushd", "popd", "dirs",
            "export", "unset", "set", "env",
            "alias", "unalias",
            "jobs", "fg", "bg", "kill", "wait",
            "history", "fc",
            "help", "type", "command", "builtin",
            "echo", "printf", "true", "false", ":",
            ".", "source", "exec", "eval",
            "shift", "read", "declare", "local", "readonly",
            "trap", "ulimit", "umask", "times",
            "exit", "logout",
        ].into_iter().map(|s| s.to_string()).collect();
        
        // Find available commands in PATH
        let commands = Self::find_commands();
        
        Self { builtins, commands }
    }
    
    fn find_commands() -> Vec<String> {
        let mut cmds = Vec::new();
        if let Ok(path) = std::env::var("PATH") {
            for dir in path.split(':') {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        if let Ok(metadata) = entry.metadata() {
                            if metadata.is_file() {
                                // Check if executable
                                #[cfg(unix)]
                                {
                                    use std::os::unix::fs::MetadataExt;
                                    if metadata.mode() & 0o111 != 0 {
                                        if let Some(name) = entry.file_name().to_str() {
                                            cmds.push(name.to_string());
                                        }
                                    }
                                }
                                #[cfg(windows)]
                                {
                                    if let Some(name) = entry.file_name().to_str() {
                                        if name.ends_with(".exe") || name.ends_with(".bat") || name.ends_with(".cmd") {
                                            cmds.push(name.to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        cmds.sort();
        cmds.dedup();
        cmds
    }
    
    pub fn refresh_commands(&mut self) {
        self.commands = Self::find_commands();
    }
}

impl Completer for ShellCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let mut suggestions = Vec::new();
        
        // Get the word being completed
        let (word_start, word) = get_word_at(line, pos);
        
        // If at start of line or after pipe/redirect, complete commands
        let is_command_pos = word_start == 0 || 
            line[..word_start].trim_end().ends_with('|') ||
            line[..word_start].trim_end().ends_with(';') ||
            line[..word_start].trim_end().ends_with('&') ||
            line[..word_start].trim_end().ends_with("&&") ||
            line[..word_start].trim_end().ends_with("||");
        
        if is_command_pos {
            // Complete builtins
            for builtin in &self.builtins {
                if builtin.starts_with(word) {
                    suggestions.push(Suggestion {
                        value: builtin.clone(),
                        description: Some("builtin".to_string()),
                        extra: None,
                        span: reedline::Span::new(word_start, pos),
                    });
                }
            }
            
            // Complete external commands
            for cmd in &self.commands {
                if cmd.starts_with(word) {
                    suggestions.push(Suggestion {
                        value: cmd.clone(),
                        description: Some("command".to_string()),
                        extra: None,
                        span: reedline::Span::new(word_start, pos),
                    });
                }
            }
        } else {
            // Complete file paths
            let path = Path::new(word);
            let parent = path.parent().unwrap_or(Path::new("."));
            let prefix = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            
            if let Ok(entries) = std::fs::read_dir(parent) {
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.starts_with(&prefix) {
                            let mut full = parent.join(name).to_string_lossy().to_string();
                            if entry.path().is_dir() {
                                full.push('/');
                            }
                            suggestions.push(Suggestion {
                                value: full,
                                description: Some(if entry.path().is_dir() { "directory" } else { "file" }.to_string()),
                                extra: None,
                                span: reedline::Span::new(word_start, pos),
                            });
                        }
                    }
                }
            }
            
            // Complete variables ($VAR)
            if word.starts_with('$') {
                let var_name = &word[1..];
                for (k, v) in std::env::vars() {
                    if k.starts_with(var_name) {
                        suggestions.push(Suggestion {
                            value: format!("${}", k),
                            description: Some(format!("={}", v)),
                            extra: None,
                            span: reedline::Span::new(word_start, pos),
                        });
                    }
                }
            }
        }
        
        suggestions
    }
}

fn get_word_at(line: &str, pos: usize) -> (usize, &str) {
    let line = &line[..pos.min(line.len())];
    let mut start = line.len();
    
    for (i, c) in line.char_indices().rev() {
        if c.is_whitespace() || c == '|' || c == ';' || c == '&' || c == '<' || c == '>' {
            start = i + 1;
            break;
        }
        start = i;
    }
    
    (start, &line[start..])
}