//! tar - Archive utility

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::collections::HashSet;

use anyhow::{Context, Result};
use clap::Parser;
use tar::{Archive, Builder, EntryType};
use walkdir::WalkDir;
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Parser, Debug)]
#[command(name = "tar", about = "Archive utility")]
pub struct Tar {
    /// Create archive
    #[arg(short = 'c', long = "create")]
    create: bool,
    
    /// Extract archive
    #[arg(short = 'x', long = "extract")]
    extract: bool,
    
    /// List archive contents
    #[arg(short = 't', long = "list")]
    list: bool,
    
    /// Append to archive
    #[arg(short = 'r', long = "append")]
    append: bool,
    
    /// Update archive
    #[arg(short = 'u', long = "update")]
    update: bool,
    
    /// Archive file
    #[arg(short = 'f', long = "file")]
    file: Option<String>,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Compress with gzip
    #[arg(short = 'z', long = "gzip")]
    gzip: bool,
    
    /// Compress with bzip2
    #[arg(short = 'j', long = "bzip2")]
    bzip2: bool,
    
    /// Compress with xz
    #[arg(short = 'J', long = "xz")]
    xz: bool,
    
    /// Compress with zstd
    #[arg(long = "zstd")]
    zstd: bool,
    
    /// Decompress (auto-detect)
    #[arg(short = 'a', long = "auto-compress")]
    auto_compress: bool,
    
    /// Preserve permissions
    #[arg(short = 'p', long = "preserve-permissions")]
    preserve_permissions: bool,
    
    /// Same as -p
    #[arg(long = "same-permissions")]
    same_permissions: bool,
    
    /// Extract to directory
    #[arg(short = 'C', long = "directory")]
    directory: Option<String>,
    
    /// Strip components
    #[arg(long = "strip-components", default_value = "0")]
    strip_components: usize,
    
    /// Exclude pattern
    #[arg(short = 'X', long = "exclude")]
    exclude: Vec<String>,
    
    /// Files to add/extract
    #[arg()]
    files: Vec<String>,
}

impl Tar {
    pub fn run(&self) -> Result<()> {
        if self.create || self.append || self.update {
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
        let archive_path = self.file.as_deref().unwrap_or("-");
        let output: Box<dyn Write> = if archive_path == "-" {
            Box::new(BufWriter::new(std::io::stdout()))
        } else {
            Box::new(BufWriter::new(File::create(archive_path)?))
        };
        
        let output = self.wrap_compressor(output)?;
        
        let mut builder = Builder::new(output);
        
        if self.files.is_empty() {
            return Err(anyhow::anyhow!("No files specified"));
        }
        
        let pb = if self.verbose {
            let pb = ProgressBar::new(self.files.len() as u64);
            pb.set_style(ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {pos}/{len}")?
                .progress_chars("=>-"));
            pb.set_message("Archiving");
            Some(pb)
        } else {
            None
        };
        
        let mut seen = HashSet::new();
        
        for file in &self.files {
            let path = Path::new(file);
            self.add_to_archive(&mut builder, path, path, &mut seen)?;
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
    
    fn add_to_archive(
        &self,
        builder: &mut Builder<Box<dyn Write>>,
        base: &Path,
        path: &Path,
        seen: &mut HashSet<PathBuf>,
    ) -> Result<()> {
        let canonical = path.canonicalize()?;
        if seen.contains(&canonical) {
            return Ok(());
        }
        seen.insert(canonical.clone());
        
        if path.is_dir() {
            // Add directory entry
            let mut header = tar::Header::new_gnu();
            header.set_path(path.strip_prefix(base.parent().unwrap_or(Path::new("")))?)?;
            header.set_mode(0o755);
            header.set_entry_type(EntryType::Directory);
            header.set_size(0);
            builder.append(&header, std::io::empty())?;
            
            if self.verbose {
                println!("{}", path.display());
            }
            
            // Recurse into directory
            for entry in std::fs::read_dir(path)? {
                let entry = entry?;
                let child_path = entry.path();
                
                // Check exclude patterns
                if self.should_exclude(&child_path) {
                    continue;
                }
                
                self.add_to_archive(builder, base, &child_path, seen)?;
            }
        } else if path.is_file() {
            // Add file
            let mut file = File::open(path)?;
            let metadata = file.metadata()?;
            
            let mut header = tar::Header::new_gnu();
            header.set_path(path.strip_prefix(base.parent().unwrap_or(Path::new("")))?)?;
            header.set_mode(metadata.permissions().mode() & 0o7777);
            header.set_entry_type(EntryType::Regular);
            header.set_size(metadata.len());
            
            if self.preserve_permissions {
                // Preserve owner/group if possible
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    header.set_uid(metadata.uid());
                    header.set_gid(metadata.gid());
                }
            }
            
            builder.append(&header, file)?;
            
            if self.verbose {
                println!("{}", path.display());
            }
        } else if path.is_symlink() {
            // Add symlink
            let target = std::fs::read_link(path)?;
            
            let mut header = tar::Header::new_gnu();
            header.set_path(path.strip_prefix(base.parent().unwrap_or(Path::new("")))?)?;
            header.set_entry_type(EntryType::Symlink);
            header.set_link_name(&target)?;
            builder.append(&header, std::io::empty())?;
            
            if self.verbose {
                println!("{} -> {}", path.display(), target.display());
            }
        }
        
        Ok(())
    }
    
    fn should_exclude(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();
        for pattern in &self.exclude {
            if path_str.contains(pattern) || glob_match(pattern, &path_str) {
                return true;
            }
        }
        false
    }
    
    fn extract_archive(&self) -> Result<()> {
        let archive_path = self.file.as_deref().unwrap_or("-");
        let input: Box<dyn Read> = if archive_path == "-" {
            Box::new(BufReader::new(std::io::stdin()))
        } else {
            Box::new(BufReader::new(File::open(archive_path)?))
        };
        
        let input = self.wrap_decompressor(input)?;
        
        let mut archive = Archive::new(input);
        
        let dest_dir = self.directory.as_deref().unwrap_or(".");
        std::fs::create_dir_all(dest_dir)?;
        
        let entries = archive.entries()?;
        let pb = if self.verbose {
            let pb = ProgressBar::new_spinner();
            pb.set_style(ProgressStyle::default_spinner()
                .template("{spinner} {msg}")?);
            pb.set_message("Extracting");
            Some(pb)
        } else {
            None
        };
        
        for entry in entries {
            let mut entry = entry?;
            let path = entry.path()?;
            
            // Strip components
            let path = if self.strip_components > 0 {
                path.components().skip(self.strip_components).collect::<PathBuf>()
            } else {
                path.to_path_buf()
            };
            
            let full_path = Path::new(dest_dir).join(&path);
            
            // Check exclude patterns
            if self.should_exclude(&path) {
                continue;
            }
            
            entry.unpack(&full_path)?;
            
            if self.verbose {
                println!("{}", path.display());
            }
            
            if let Some(ref pb) = pb {
                pb.inc(1);
            }
        }
        
        if let Some(ref pb) = pb {
            pb.finish_with_message("Done");
        }
        
        Ok(())
    }
    
    fn list_archive(&self) -> Result<()> {
        let archive_path = self.file.as_deref().unwrap_or("-");
        let input: Box<dyn Read> = if archive_path == "-" {
            Box::new(BufReader::new(std::io::stdin()))
        } else {
            Box::new(BufReader::new(File::open(archive_path)?))
        };
        
        let input = self.wrap_decompressor(input)?;
        
        let mut archive = Archive::new(input);
        
        for entry in archive.entries()? {
            let entry = entry?;
            let path = entry.path()?;
            let header = entry.header();
            
            let mut output = String::new();
            
            if self.verbose {
                let mode = header.mode()?;
                let uid = header.uid()?;
                let gid = header.gid()?;
                let size = header.size()?;
                let mtime = header.mtime()?;
                
                output.push_str(&format!("{:o} {}/{} {:>10} {} ",
                    mode, uid, gid, size,
                    chrono::DateTime::from_timestamp(mtime as i64, 0)
                        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                        .unwrap_or_default()
                ));
            }
            
            output.push_str(&path.display().to_string());
            
            if header.entry_type().is_dir() {
                output.push('/');
            } else if header.entry_type().is_symlink() {
                if let Ok(Some(link)) = header.link_name() {
                    output.push_str(&format!(" -> {}", link.display()));
                }
            }
            
            println!("{}", output);
        }
        
        Ok(())
    }
    
    fn wrap_compressor(&self, output: Box<dyn Write>) -> Result<Box<dyn Write>> {
        if self.gzip {
            Ok(Box::new(flate2::write::GzEncoder::new(output, flate2::Compression::default())))
        } else if self.bzip2 {
            Ok(Box::new(bzip2::write::BzEncoder::new(output, bzip2::Compression::default())))
        } else if self.xz {
            Ok(Box::new(xz2::write::XzEncoder::new(output, 6)))
        } else if self.zstd {
            Ok(Box::new(zstd::stream::Encoder::new(output, 3)?.auto_finish()))
        } else if self.auto_compress {
            // Auto-detect based on file extension
            if let Some(file) = &self.file {
                if file.ends_with(".gz") || file.ends_with(".tgz") {
                    return Ok(Box::new(flate2::write::GzEncoder::new(output, flate2::Compression::default())));
                } else if file.ends_with(".bz2") || file.ends_with(".tbz2") {
                    return Ok(Box::new(bzip2::write::BzEncoder::new(output, bzip2::Compression::default())));
                } else if file.ends_with(".xz") || file.ends_with(".txz") {
                    return Ok(Box::new(xz2::write::XzEncoder::new(output, 6)));
                } else if file.ends_with(".zst") || file.ends_with(".tzst") {
                    return Ok(Box::new(zstd::stream::Encoder::new(output, 3)?.auto_finish()));
                }
            }
            Ok(output)
        } else {
            Ok(output)
        }
    }
    
    fn wrap_decompressor(&self, input: Box<dyn Read>) -> Result<Box<dyn Read>> {
        if self.gzip {
            Ok(Box::new(flate2::read::GzDecoder::new(input)))
        } else if self.bzip2 {
            Ok(Box::new(bzip2::read::BzDecoder::new(input)))
        } else if self.xz {
            Ok(Box::new(xz2::read::XzDecoder::new(input)))
        } else if self.zstd {
            Ok(Box::new(zstd::stream::Decoder::new(input)?))
        } else if self.auto_compress {
            // Try to detect compression
            // For simplicity, just return input
            Ok(input)
        } else {
            Ok(input)
        }
    }
}

fn glob_match(pattern: &str, text: &str) -> bool {
    // Simple glob matching
    let mut p = pattern.chars().peekable();
    let mut t = text.chars().peekable();
    
    while let Some(pc) = p.next() {
        match pc {
            '*' => {
                // Match any sequence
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
                // Character class - simplified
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
    // This is a simplified implementation
    true
}