//! findmnt - Find filesystem mounts

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;

#[derive(Parser, Debug)]
#[command(name = "findmnt", about = "Find filesystem mounts")]
pub struct Findmnt {
    /// Show all mounts
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Show kernel mount table
    #[arg(short = 'k', long = "kernel")]
    kernel: bool,
    
    /// Show real mount table
    #[arg(short = 'r', long = "real")]
    real: bool,
    
    /// Output format
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
    
    /// Show as JSON
    #[arg(short = 'J', long = "json")]
    json: bool,
    
    /// Show as tree (default)
    #[arg(short = 't', long = "tree")]
    tree: bool,
    
    /// Show only specific type
    #[arg(short = 't', long = "type")]
    fstype: Option<String>,
    
    /// Show only specific target
    #[arg(short = 'T', long = "target")]
    target: Option<String>,
    
    /// Show only specific source
    #[arg(short = 'S', long = "source")]
    source: Option<String>,
    
    /// No headings
    #[arg(short = 'n', long = "noheadings")]
    noheadings: bool,
    
    /// Invert match
    #[arg(short = 'i', long = "invert")]
    invert: bool,
}

#[derive(Debug, serde::Serialize)]
struct MountInfo {
    target: String,
    source: String,
    fstype: String,
    options: String,
    children: Vec<MountInfo>,
}

impl Findmnt {
    pub fn run(&self) -> Result<()> {
        let mounts = self.read_mounts()?;
        
        if self.json {
            println!("{}", serde_json::to_string_pretty(&mounts)?);
        } else if self.tree {
            self.print_tree(&mounts, 0)?;
        } else {
            self.print_list(&mounts)?;
        }
        
        Ok(())
    }
    
    fn read_mounts(&self) -> Result<Vec<MountInfo>> {
        let path = if self.kernel {
            "/proc/self/mountinfo"
        } else {
            "/proc/mounts"
        };
        
        let content = fs::read_to_string(path)?;
        let mut mounts = Vec::new();
        
        for line in content.lines() {
            if self.kernel {
                // Parse mountinfo format
                // 36 35 98:0 / /mnt rw,relatime shared:2 - ext4 /dev/sda1 rw
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 10 {
                    let mount_id = parts[0];
                    let parent_id = parts[1];
                    let major_minor = parts[2];
                    let root = parts[3];
                    let target = parts[4];
                    let options = parts[5];
                    let _optional = parts[6];
                    let _sep = parts[7];
                    let fstype = parts[8];
                    let source = parts[9];
                    let _super_options = parts.get(10).unwrap_or(&"");
                    
                    mounts.push(MountInfo {
                        target: target.to_string(),
                        source: source.to_string(),
                        fstype: fstype.to_string(),
                        options: options.to_string(),
                        children: Vec::new(),
                    });
                }
            } else {
                // Parse /proc/mounts format
                // /dev/sda1 / ext4 rw,relatime 0 0
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 4 {
                    let source = parts[0];
                    let target = parts[1];
                    let fstype = parts[2];
                    let options = parts[3];
                    
                    mounts.push(MountInfo {
                        target: target.to_string(),
                        source: source.to_string(),
                        fstype: fstype.to_string(),
                        options: options.to_string(),
                        children: Vec::new(),
                    });
                }
            }
        }
        
        // Build tree
        self.build_tree(&mut mounts)
    }
    
    fn build_tree(&self, mounts: &mut Vec<MountInfo>) -> Result<Vec<MountInfo>> {
        let mut root_mounts = Vec::new();
        let mut mount_map: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        
        for (i, mount) in mounts.iter().enumerate() {
            mount_map.insert(mount.target.clone(), i);
        }
        
        let mut children_map: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
        
        for (i, mount) in mounts.iter().enumerate() {
            // Find parent
            let parent_path = std::path::Path::new(&mount.target).parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            
            if parent_path != "/" && parent_path != mount.target {
                if let Some(&parent_idx) = mount_map.get(&parent_path) {
                    children_map.entry(parent_path).or_default().push(i);
                } else {
                    root_mounts.push(i);
                }
            } else {
                root_mounts.push(i);
            }
        }
        
        // Build tree recursively
        fn build_node(
            mounts: &mut [MountInfo],
            children_map: &std::collections::HashMap<String, Vec<usize>>,
            idx: usize,
        ) {
            let mount = &mounts[idx];
            if let Some(children) = children_map.get(&mount.target) {
                for &child_idx in children {
                    build_node(mounts, children_map, child_idx);
                    let child = mounts.remove(child_idx);
                    mounts[idx].children.push(child);
                }
            }
        }
        
        // Sort roots by path depth
        root_mounts.sort_by(|&a, &b| {
            mounts[a].target.matches('/').count().cmp(&mounts[b].target.matches('/').count())
        });
        
        let mut result = Vec::new();
        for &idx in &root_mounts {
            build_node(mounts, &children_map, idx);
            result.push(mounts.remove(idx));
        }
        
        Ok(result)
    }
    
    fn print_tree(&self, mounts: &[MountInfo], depth: usize) -> Result<()> {
        for mount in mounts {
            let indent = "  ".repeat(depth);
            
            let mut output = format!("{}{} ", indent, mount.target);
            
            if !self.noheadings && depth == 0 {
                println!("TARGET  SOURCE  FSTYPE  OPTIONS");
            }
            
            output.push_str(&format!(" {:<20} {:<8} {}", mount.source, mount.fstype, mount.options));
            
            println!("{}", output);
            
            if !mount.children.is_empty() {
                self.print_tree(&mount.children, depth + 1)?;
            }
        }
        
        Ok(())
    }
    
    fn print_list(&self, mounts: &[MountInfo]) -> Result<()> {
        if !self.noheadings {
            println!("TARGET  SOURCE  FSTYPE  OPTIONS");
        }
        
        for mount in mounts {
            println!("{} {} {} {}", mount.target, mount.source, mount.fstype, mount.options);
        }
        
        Ok(())
    }
}