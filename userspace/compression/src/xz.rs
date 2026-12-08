//! xz - Compress or expand files using xz

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use anyhow::{Context, Result};
use clap::Parser;
use xz2::read::XzDecoder;
use xz2::write::XzEncoder;
use xz2::stream::Action;
use indicatif::{ProgressBar, ProgressStyle};
use walkdir::WalkDir;

#[derive(Parser, Debug)]
#[command(name = "xz", about = "Compress or expand files using xz")]
pub struct Xz {
    /// Decompress
    #[arg(short = 'd', long = "decompress")]
    decompress: bool,
    
    /// Force compression/decompression
    #[arg(short = 'f', long = "force")]
    force: bool,
    
    /// Keep input files
    #[arg(short = 'k', long = "keep")]
    keep: bool,
    
    /// Compression level (0-9)
    #[arg(short = 'l', long = "level", default_value = "6")]
    level: u32,
    
    /// Extreme compression
    #[arg(short = 'e', long = "extreme")]
    extreme: bool,
    
    /// Test compressed file integrity
    #[arg(short = 't', long = "test")]
    test: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Quiet
    #[arg(short = 'q', long = "quiet")]
    quiet: bool,
    
    /// Write to stdout
    #[arg(short = 'c', long = "stdout")]
    stdout: bool,
    
    /// Recursive
    #[arg(short = 'r', long = "recursive")]
    recursive: bool,
    
    /// Files to compress/decompress
    #[arg()]
    files: Vec<String>,
}

impl Xz {
    pub fn run(&self) -> Result<()> {
        if self.test {
            return self.test_files();
        }
        
        if self.files.is_empty() && !self.stdout {
            return self.process_stdin();
        }
        
        for file in &self.files {
            self.process_file(file)?;
        }
        
        Ok(())
    }
    
    fn process_stdin(&self) -> Result<()> {
        let stdin = std::io::stdin();
        let stdout = std::io::stdout();
        
        if self.decompress {
            let mut decoder = XzDecoder::new(stream::auto());
            let mut stdout = stdout.lock();
            std::io::copy(&mut decoder, &mut stdout)?;
        } else {
            let mut encoder = XzEncoder::new(stdout.lock(), self.level as u8);
            let mut stdin = stdin.lock();
            std::io::copy(&mut stdin, &mut encoder)?;
            encoder.finish()?;
        }
        
        Ok(())
    }
    
    fn process_file(&self, file: &str) -> Result<()> {
        let path = Path::new(file);
        
        if path.is_dir() {
            if self.recursive {
                for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
                    if entry.file_type().is_file() {
                        self.process_file(entry.path().to_str().unwrap())?;
                    }
                }
            }
            return Ok(());
        }
        
        if self.decompress {
            self.decompress_file(path)
        } else {
            self.compress_file(path)
        }
    }
    
    fn compress_file(&self, path: &Path) -> Result<()> {
        let output_path = if self.stdout {
            None
        } else {
            Some(path.with_extension("xz"))
        };
        
        let input = File::open(path).context("Failed to open input file")?;
        let mut reader = BufReader::new(input);
        
        let output: Box<dyn Write> = if let Some(out_path) = &output_path {
            if out_path.exists() && !self.force {
                return Err(anyhow::anyhow!("Output file exists: {}", out_path.display()));
            }
            Box::new(BufWriter::new(File::create(out_path)?))
        } else {
            Box::new(BufWriter::new(std::io::stdout()))
        };
        
        let mut encoder = XzEncoder::new(output, self.level as u8);
        
        let mut buffer = vec![0u8; 64 * 1024];
        let pb = if self.verbose && !self.quiet {
            let pb = ProgressBar::new(reader.get_ref().metadata()?.len());
            pb.set_style(ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")?
                .progress_chars("=>-"));
            pb.set_message(format!("Compressing {}", path.display()));
            Some(pb)
        } else {
            None
        };
        
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            encoder.write_all(&buffer[..n])?;
            if let Some(ref pb) = pb {
                pb.inc(n as u64);
            }
        }
        
        encoder.finish()?;
        
        if let Some(ref pb) = pb {
            pb.finish_with_message("Done");
        }
        
        if self.verbose && !self.quiet {
            let input_size = path.metadata()?.len();
            let output_size = output_path.as_ref().map(|p| p.metadata().unwrap().len()).unwrap_or(0);
            let ratio = if input_size > 0 { output_size as f64 / input_size as f64 * 100.0 } else { 0.0 };
            println!("{}: {:.1}% -- replaced with {}", path.display(), ratio, output_path.unwrap().display());
        }
        
        if !self.keep && output_path.is_some() {
            std::fs::remove_file(path)?;
        }
        
        Ok(())
    }
    
    fn decompress_file(&self, path: &Path) -> Result<()> {
        let output_path = if self.stdout {
            None
        } else {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let stem = name.strip_suffix(".xz").unwrap_or(&name);
            Some(path.with_file_name(stem))
        };
        
        let input = File::open(path).context("Failed to open input file")?;
        let mut decoder = XzDecoder::new(stream::auto());
        
        let output: Box<dyn Write> = if let Some(out_path) = &output_path {
            if out_path.exists() && !self.force {
                return Err(anyhow::anyhow!("Output file exists: {}", out_path.display()));
            }
            Box::new(BufWriter::new(File::create(out_path)?))
        } else {
            Box::new(BufWriter::new(std::io::stdout()))
        };
        
        let mut buffer = vec![0u8; 64 * 1024];
        let mut output = output;
        
        let pb = if self.verbose && !self.quiet {
            let pb = ProgressBar::new(path.metadata()?.len());
            pb.set_style(ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")?
                .progress_chars("=>-"));
            pb.set_message(format!("Decompressing {}", path.display()));
            Some(pb)
        } else {
            None
        };
        
        loop {
            let n = decoder.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            output.write_all(&buffer[..n])?;
            if let Some(ref pb) = pb {
                pb.inc(n as u64);
            }
        }
        
        output.flush()?;
        
        if let Some(ref pb) = pb {
            pb.finish_with_message("Done");
        }
        
        if self.verbose && !self.quiet {
            println!("{}: decompressed", path.display());
        }
        
        if !self.keep && output_path.is_some() {
            std::fs::remove_file(path)?;
        }
        
        Ok(())
    }
    
    fn test_files(&self) -> Result<()> {
        for file in &self.files {
            let path = Path::new(file);
            let input = File::open(path).context("Failed to open file")?;
            let mut decoder = XzDecoder::new(stream::auto());
            let mut buffer = vec![0u8; 64 * 1024];
            
            loop {
                let n = decoder.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
            }
            
            if !self.quiet {
                println!("{}: OK", path.display());
            }
        }
        
        Ok(())
    }
}

mod stream {
    pub fn auto() -> xz2::stream::Stream {
        xz2::stream::Stream::new_auto()
    }
}