//! Shell command history

use std::fs;
use std::path::PathBuf;
use anyhow::Result;

pub struct History {
    entries: Vec<String>,
    max_size: usize,
    file_path: PathBuf,
}

impl History {
    pub fn new() -> Result<Self> {
        let file_path = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/"))
            .join(".rsh_history");
        
        let max_size = 10000;
        let mut entries = Vec::new();
        
        if file_path.exists() {
            let content = fs::read_to_string(&file_path)?;
            for line in content.lines() {
                if !line.is_empty() {
                    entries.push(line.to_string());
                }
            }
        }
        
        // Keep only last max_size entries
        if entries.len() > max_size {
            entries = entries[entries.len() - max_size..].to_vec();
        }
        
        Ok(Self { entries, max_size, file_path })
    }
    
    pub fn load(&mut self) -> Result<()> {
        if self.file_path.exists() {
            let content = fs::read_to_string(&self.file_path)?;
            self.entries.clear();
            for line in content.lines() {
                if !line.is_empty() {
                    self.entries.push(line.to_string());
                }
            }
            if self.entries.len() > self.max_size {
                self.entries = self.entries[self.entries.len() - self.max_size..].to_vec();
            }
        }
        Ok(())
    }
    
    pub fn save(&self) -> Result<()> {
        let content = self.entries.join("\n");
        fs::write(&self.file_path, content)?;
        Ok(())
    }
    
    pub fn add(&mut self, entry: String) -> Result<()> {
        // Don't add duplicates of the last entry
        if self.entries.last() != Some(&entry) {
            self.entries.push(entry);
            
            // Trim to max size
            if self.entries.len() > self.max_size {
                self.entries.remove(0);
            }
        }
        Ok(())
    }
    
    pub fn get(&self, index: usize) -> Option<&String> {
        self.entries.get(index)
    }
    
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    
    pub fn search(&self, query: &str, reverse: bool) -> Option<(usize, &String)> {
        let entries = if reverse {
            self.entries.iter().rev().enumerate()
        } else {
            self.entries.iter().enumerate()
        };
        
        for (i, entry) in entries {
            if entry.contains(query) {
                let actual_index = if reverse { self.entries.len() - 1 - i } else { i };
                return Some((actual_index, entry));
            }
        }
        None
    }
    
    pub fn clear(&mut self) -> Result<()> {
        self.entries.clear();
        self.save()
    }
    
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.entries.iter()
    }
}