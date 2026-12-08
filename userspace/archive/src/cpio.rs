//! cpio - Copy files to and from archives

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Parser;
use cpio::{newc::Builder, newc::Entry, read::Entry as ReadEntry, write::WriteEntry};
use walkdir::WalkDir;
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Parser, Debug)]
#[command(name = "cpio", about = "Copy files to and from archives")]
pub struct Cpio {
    /// Create archive
    #[arg(short = 'o', long = "create")]
    create: bool,
    
    /// Extract archive
    #[arg(short = 'i', long = "extract")]
    extract: bool,
    
    /// List archive contents
    #[arg(short = 't', long = "list")]
    list: bool,
    
    /// Append to archive
    #[arg(short = 'a', long = "append")]
    append: bool,
    
    /// Input/output file
    #[arg(short = 'f', long = "file")]
    file: Option<String>,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Preserve modification time
    #[arg(short = 'm', long = "preserve-modification-time")]
    preserve_mtime: bool,
    
    /// Make directories
    #[arg(short = 'd', long = "make-directories")]
    make_directories: bool,
    
    /// Unconditional overwrite
    #[arg(short = 'u', long = "unconditional")]
    unconditional: bool,
    
    /// Extract to directory
    #[arg(short = 'D', long = "directory")]
    directory: Option<String>,
    
    /// Format (newc, crc, ustar, etc.)
    #[arg(long = "format", default_value = "newc")]
    format: String,
    
    /// Files to process
    #[arg()]
    files: Vec<String>,
}

impl Cpio {
    pub fn run(&self) -> Result<()> {
        if self.create || self.append {
            self.create_archive()
        } else if self.extract {
            self.extract_archive()
        } else if self.list {
            self.list_archive()
        } else {
            Err(anyhow::anyhow!("No operation specified"))
        }
    }
    
    fn create_archive(&self) -> Result<()> {
        let output: Box<dyn Write> = if let Some(file) = &self.file {
            Box::new(BufWriter::new(File::create(file)?))
        } else {
            Box::new(BufWriter::new(std::io::stdout()))
        };
        
        let mut builder = Builder::new(output);
        
        // Read file list from stdin if no files specified
        let files = if self.files.is_empty() {
            let stdin = std::io::stdin();
            let reader = BufReader::new(stdin.lock());
            reader.lines().filter_map(|l| l.ok()).collect()
        } else {
            self.files.clone()
        };
        
        let pb = if self.verbose {
            let pb = ProgressBar::new(files.len() as u64);
            pb.set_style(ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {pos}/{len}")?
                .progress_chars("=>-"));
            pb.set_message("Archiving");
            Some(pb)
        } else {
            None
        };
        
        for file in files {
            let path = Path::new(&file);
            self.add_to_archive(&mut builder, path)?;
            if let Some(ref pb) = pb {
                pb.inc(1);
            }
        }
        
        builder.finish()?;
        
        if let Some(ref pb) = pb {
            pb.finish_with_message("Done");
        }
        
        Ok(())
    }
    
    fn add_to_archive(&self, builder: &mut Builder<Box<dyn Write>>, path: &Path) -> Result<()> {
        let metadata = path.metadata()?;
        
        let mut entry = Entry::new();
        entry.set_path(path.to_string_lossy().to_string());
        entry.set_mode(metadata.permissions().mode() & 0o7777);
        entry.set_uid(0);
        entry.set_gid(0);
        entry.set_mtime(metadata.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_secs() as u32);
        entry.set_size(metadata.len());
        
        if metadata.is_dir() {
            entry.set_file_type(cpio::FileType::Directory);
            builder.append(&entry, std::io::empty())?;
            
            if self.verbose {
                println!("{}", path.display());
            }
            
            // Recurse into directory
            for entry in WalkDir::new(path).min_depth(1).into_iter().filter_map(|e| e.ok()) {
                self.add_to_archive(builder, entry.path())?;
            }
        } else if metadata.is_file() {
            entry.set_file_type(cpio::FileType::Regular);
            let mut file = File::open(path)?;
            builder.append(&entry, &mut file)?;
            
            if self.verbose {
                println!("{}", path.display());
            }
        } else if metadata.is_symlink() {
            entry.set_file_type(cpio::FileType::Symlink);
            let target = std::fs::read_link(path)?;
            entry.set_link_name(target.to_string_lossy().to_string());
            builder.append(&entry, std::io::empty())?;
            
            if self.verbose {
                println!("{} -> {}", path.display(), target.display());
            }
        }
        
        Ok(())
    }
    
    fn extract_archive(&self) -> Result<()> {
        let input: Box<dyn Read> = if let Some(file) = &self.file {
            Box::new(BufReader::new(File::open(file)?))
        } else {
            Box::new(BufReader::new(std::io::stdin()))
        };
        
        let dest_dir = self.directory.as_deref().unwrap_or(".");
        std::fs::create_dir_all(dest_dir)?;
        
        // Use cpio reader
        let reader = cpio::read::newc::Reader::new(input);
        
        for entry in reader {
            let entry = entry?;
            
            let path = PathBuf::from(entry.path());
            
            // Security: prevent directory traversal
            if path.components().any(|c| c.as_os_str() == "..") {
                continue;
            }
            
            let full_path = Path::new(dest_dir).join(&path);
            
            if self.verbose {
                println!("{}", path.display());
            }
            
            match entry.file_type() {
                cpio::FileType::Directory => {
                    if self.make_directories {
                        std::fs::create_dir_all(&full_path)?;
                    }
                }
                cpio::FileType::Regular => {
                    if let Some(parent) = full_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut output = File::create(&full_path)?;
                    std::io::copy(&mut entry.as_bytes(), &mut output)?;
                    
                    if self.preserve_mtime {
                        let mtime = std::time::UNIX_EPOCH + std::time::Duration::from_secs(entry.mtime() as u64);
                        filetime::set_file_times(&full_path, filetime::FileTime::from_system_time(mtime), filetime::FileTime::from_system_time(mtime))?;
                    }
                }
                cpio::FileType::Symlink => {
                    if let Ok(link) = entry.link_name() {
                        if let Some(parent) = full_path.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        std::os::unix::fs::symlink(link, &full_path)?;
                    }
                }
                _ => {}
            }
        }
        
        Ok(())
    }
    
    fn list_archive(&self) -> Result<()> {
        let input: Box<dyn Read> = if let Some(file) = &self.file {
            Box::new(BufReader::new(File::open(file)?))
        } else {
            Box::new(BufReader::new(std::io::stdin()))
        };
        
        let reader = cpio::read::newc::Reader::new(input);
        
        for entry in reader {
            let entry = entry?;
            
            let mut output = String::new();
            
            if self.verbose {
                let mode = entry.mode();
                let uid = entry.uid();
                let gid = entry.gid();
                let size = entry.size();
                let mtime = entry.mtime();
                
                output.push_str(&format!("{:o} {}/{} {:>10} {} ",
                    mode, uid, gid, size,
                    chrono::DateTime::from_timestamp(mtime as i64, 0)
                        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                        .unwrap_or_default()
                ));
            }
            
            output.push_str(&entry.path());
            
            println!("{}", output);
        }
        
        Ok(())
    }
}