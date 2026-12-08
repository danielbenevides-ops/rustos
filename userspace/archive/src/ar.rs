//! ar - Create, modify, and extract from archives

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use anyhow::{Context, Result};
use clap::Parser;
use ar::Archive;

#[derive(Parser, Debug)]
#[command(name = "ar", about = "Create, modify, and extract from archives")]
pub struct Ar {
    /// Delete files from archive
    #[arg(short = 'd', long = "delete")]
    delete: bool,
    
    /// Move files in archive
    #[arg(short = 'm', long = "move")]
    move_: bool,
    
    /// Print files
    #[arg(short = 'p', long = "print")]
    print: bool,
    
    /// Quick append
    #[arg(short = 'q', long = "quick-append")]
    quick_append: bool,
    
    /// Replace or insert files
    #[arg(short = 'r', long = "replace")]
    replace: bool,
    
    /// List archive contents
    #[arg(short = 't', long = "list")]
    list: bool,
    
    /// Extract files
    #[arg(short = 'x', long = "extract")]
    extract: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Preserve dates
    #[arg(short = 'o', long = "preserve-dates")]
    preserve_dates: bool,
    
    /// Archive file
    #[arg()]
    archive: String,
    
    /// Files to process
    #[arg()]
    files: Vec<String>,
}

impl Ar {
    pub fn run(&self) -> Result<()> {
        if self.delete {
            self.delete_files()
        } else if self.move_ {
            self.move_files()
        } else if self.print {
            self.print_files()
        } else if self.quick_append {
            self.quick_append()
        } else if self.replace {
            self.replace_files()
        } else if self.list {
            self.list_archive()
        } else if self.extract {
            self.extract_files()
        } else {
            Err(anyhow::anyhow!("No operation specified"))
        }
    }
    
    fn open_archive(&self) -> Result<Archive<BufReader<File>>> {
        let file = File::open(&self.archive)?;
        let reader = BufReader::new(file);
        Ok(Archive::new(reader))
    }
    
    fn create_archive(&self) -> Result<Archive<BufWriter<File>>> {
        let file = File::create(&self.archive)?;
        let writer = BufWriter::new(file);
        Ok(Archive::new(writer))
    }
    
    fn list_archive(&self) -> Result<()> {
        let mut archive = self.open_archive()?;
        
        while let Some(header) = archive.next_header()? {
            let header = header?;
            
            let mut output = String::new();
            
            if self.verbose {
                output.push_str(&format!("{:o} {}/{} {:>10} {} ",
                    header.mode(),
                    header.uid(),
                    header.gid(),
                    header.size(),
                    chrono::DateTime::from_timestamp(header.timestamp() as i64, 0)
                        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                        .unwrap_or_default()
                ));
            }
            
            output.push_str(header.identifier());
            
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn extract_files(&self) -> Result<()> {
        let mut archive = self.open_archive()?;
        
        while let Some(header) = archive.next_header()? {
            let header = header?;
            
            let name = header.identifier();
            
            // Check if we should extract this file
            if !self.files.is_empty() && !self.files.contains(&name) {
                // Skip this entry
                let mut skipped = vec![0u8; header.size() as usize];
                archive.read_exact(&mut skipped)?;
                continue;
            }
            
            if self.verbose {
                println!("x - {}", name);
            }
            
            let mut output = File::create(name)?;
            let mut entry_data = vec![0u8; header.size() as usize];
            archive.read_exact(&mut entry_data)?;
            output.write_all(&entry_data)?;
            
            if self.preserve_dates {
                let mtime = std::time::UNIX_EPOCH + std::time::Duration::from_secs(header.timestamp() as u64);
                filetime::set_file_times(name, filetime::FileTime::from_system_time(mtime), filetime::FileTime::from_system_time(mtime))?;
            }
        }
        
        Ok(())
    }
    
    fn print_files(&self) -> Result<()> {
        let mut archive = self.open_archive()?;
        
        while let Some(header) = archive.next_header()? {
            let header = header?;
            
            let name = header.identifier();
            
            if !self.files.is_empty() && !self.files.contains(&name) {
                let mut skipped = vec![0u8; header.size() as usize];
                archive.read_exact(&mut skipped)?;
                continue;
            }
            
            let mut entry_data = vec![0u8; header.size() as usize];
            archive.read_exact(&mut entry_data)?;
            std::io::stdout().write_all(&entry_data)?;
        }
        
        Ok(())
    }
    
    fn replace_files(&self) -> Result<()> {
        println!("Replace operation not fully implemented");
        Ok(())
    }
    
    fn quick_append(&self) -> Result<()> {
        println!("Quick append not fully implemented");
        Ok(())
    }
    
    fn move_files(&self) -> Result<()> {
        println!("Move not fully implemented");
        Ok(())
    }
    
    fn delete_files(&self) -> Result<()> {
        println!("Delete not fully implemented");
        Ok(())
    }
}