//! du - Estimate file space usage

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use walkdir::WalkDir;

#[derive(Parser, Debug)]
#[command(name = "du", about = "Estimate file space usage")]
pub struct Du {
    /// All files (not just directories)
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Human readable sizes
    #[arg(short = 'h', long = "human-readable")]
    human: bool,
    
    /// Use powers of 1000 instead of 1024
    #[arg(short = 'H', long = "si")]
    si: bool,
    
    /// Block size (default 1K)
    #[arg(short = 'B', long = "block-size")]
    block_size: Option<String>,
    
    /// Max depth
    #[arg(short = 'd', long = "max-depth")]
    max_depth: Option<usize>,
    
    /// Summarize (only show total)
    #[arg(short = 's', long = "summarize")]
    summarize: bool,
    
    /// Count hard links only once
    #[arg(short = 'l', long = "count-links")]
    count_links: bool,
    
    /// Apparent size (not disk usage)
    #[arg(short = 'b', long = "apparent-size")]
    apparent_size: bool,
    
    /// Exclude pattern
    #[arg(short = 'X', long = "exclude")]
    exclude: Vec<String>,
    
    /// Exclude from file
    #[arg(long = "exclude-from")]
    exclude_from: Option<String>,
    
    /// One file system
    #[arg(short = 'x', long = "one-file-system")]
    one_file_system: bool,
    
    /// Paths to analyze
    #[arg(default_value = ".")]
    paths: Vec<String>,
}

impl Du {
    pub fn run(&self) -> Result<()> {
        let mut all_entries = Vec::new();
        
        for path in &self.paths {
            let entries = self.analyze_path(path)?;
            all_entries.extend(entries);
        }
        
        self.print_results(&all_entries)
    }
    
    fn analyze_path(&self, path: &str) -> Result<Vec<DuEntry>> {
        let path = Path::new(path);
        let mut entries = Vec::new();
        let mut seen_inodes = std::collections::HashSet::new();
        
        let walker = WalkDir::new(path)
            .max_depth(self.max_depth.unwrap_or(usize::MAX))
            .follow_links(false);
        
        for entry in walker.into_iter().filter_map(|e| e.ok()) {
            // Check depth
            if let Some(max_depth) = self.max_depth {
                if entry.depth() > max_depth {
                    continue;
                }
            }
            
            // Check one file system
            if self.one_file_system && entry.depth() > 0 {
                let meta = entry.metadata()?;
                let root_meta = path.metadata()?;
                if meta.dev() != root_meta.dev() {
                    continue;
                }
            }
            
            // Check excludes
            let path_str = entry.path().to_string_lossy();
            if self.should_exclude(&path_str) {
                continue;
            }
            
            // Check hard links
            let meta = entry.metadata()?;
            if self.count_links {
                let inode = (meta.dev(), meta.ino());
                if seen_inodes.contains(&inode) {
                    continue;
                }
                seen_inodes.insert(inode);
            }
            
            let size = if self.apparent_size {
                meta.len()
            } else {
                meta.blocks() * 512 // 512-byte blocks
            };
            
            let is_dir = meta.is_dir();
            
            if self.all || is_dir || (self.summarize && entry.depth() == 0) {
                entries.push(DuEntry {
                    path: entry.path().to_path_buf(),
                    size,
                    depth: entry.depth(),
                    is_dir,
                });
            }
        }
        
        // Calculate directory sizes
        if !self.all {
            entries.sort_by(|a, b| b.path.components().count().cmp(&a.path.components().count()));
            
            let mut dir_sizes: std::collections::HashMap<std::path::PathBuf, u64> = std::collections::HashMap::new();
            
            for entry in &entries {
                if entry.is_dir {
                    let mut total = entry.size;
                    for other in &entries {
                        if other.path.starts_with(&entry.path) && other.path != entry.path {
                            total += other.size;
                        }
                    }
                    dir_sizes.insert(entry.path.clone(), total);
                } else {
                    dir_sizes.insert(entry.path.clone(), entry.size);
                }
            }
            
            // Update entries with computed sizes
            for entry in &mut entries {
                if let Some(&size) = dir_sizes.get(&entry.path) {
                    entry.size = size;
                }
            }
        }
        
        Ok(entries)
    }
    
    fn should_exclude(&self, path: &str) -> bool {
        for pattern in &self.exclude {
            if path.contains(pattern) || glob_match(pattern, path) {
                return true;
            }
        }
        
        if let Some(file) = &self.exclude_from {
            if let Ok(content) = fs::read_to_string(file) {
                for line in content.lines() {
                    let pattern = line.trim();
                    if !pattern.is_empty() && (path.contains(pattern) || glob_match(pattern, path)) {
                        return true;
                    }
                }
            }
        }
        
        false
    }
    
    fn print_results(&self, entries: &[DuEntry]) -> Result<()> {
        if self.summarize {
            // Show only totals for each top-level path
            let mut totals: std::collections::HashMap<std::path::PathBuf, u64> = std::collections::HashMap::new();
            
            for entry in entries {
                if entry.depth == 0 {
                    *totals.entry(entry.path.clone()).or_insert(0) += entry.size;
                }
            }
            
            for (path, size) in totals {
                println!("{}\t{}", self.format_size(size), path.display());
            }
        } else {
            for entry in entries {
                if self.max_depth.map_or(true, |d| entry.depth <= d) {
                    println!("{}\t{}", self.format_size(entry.size), entry.path.display());
                }
            }
        }
        
        Ok(())
    }
    
    fn format_size(&self, size_bytes: u64) -> String {
        if self.human {
            let size = size_bytes as f64;
            const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
            let mut size = size;
            let mut unit = 0;
            let base = if self.si { 1000.0 } else { 1024.0 };
            
            while size >= base && unit < UNITS.len() - 1 {
                size /= base;
                unit += 1;
            }
            
            if unit == 0 {
                format!("{:.0}{}", size, UNITS[unit])
            } else {
                format!("{:.1}{}", size, UNITS[unit])
            }
        } else if let Some(bs) = &self.block_size {
            let multiplier = self.parse_block_size(bs);
            (size_bytes / multiplier).to_string()
        } else {
            // Default to 1K blocks
            (size_bytes / 1024).to_string()
        }
    }
    
    fn parse_block_size(&self, s: &str) -> u64 {
        let s = s.to_lowercase();
        if s.ends_with('k') {
            s[..s.len()-1].parse::<u64>().unwrap_or(1) * 1024
        } else if s.ends_with('m') {
            s[..s.len()-1].parse::<u64>().unwrap_or(1) * 1024 * 1024
        } else if s.ends_with('g') {
            s[..s.len()-1].parse::<u64>().unwrap_or(1) * 1024 * 1024 * 1024
        } else {
            s.parse::<u64>().unwrap_or(1024)
        }
    }
}

#[derive(Debug)]
struct DuEntry {
    path: std::path::PathBuf,
    size: u64,
    depth: usize,
    is_dir: bool,
}

fn glob_match(pattern: &str, text: &str) -> bool {
    // Simple glob matching
    let mut p = pattern.chars().peekable();
    let mut t = text.chars().peekable();
    
    while let Some(pc) = p.next() {
        match pc {
            '*' => {
                while let Some(tc) = t.next() {
                    if glob_match_rest(&mut p.clone(), &mut t.clone()) {
                        return true;
                    }
                }
                return glob_match_rest(&mut p, &mut t);
            }
            '?' => {
                if t.next().is_none() {
                    return false;
                }
            }
            '[' => {
                let mut class = String::new();
                while let Some(c) = p.next() {
                    if c == ']' {
                        break;
                    }
                    class.push(c);
                }
                if let Some(tc) = t.next() {
                    if !class.contains(tc) {
                        return false;
                    }
                } else {
                    return false;
                }
            }
            _ => {
                if t.next() != Some(pc) {
                    return false;
                }
            }
        }
    }
    
    t.next().is_none()
}

fn glob_match_rest(p: &mut std::iter::Peekable<std::str::Chars>, t: &mut std::iter::Peekable<std::str::Chars>) -> bool {
    true
}