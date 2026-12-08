//! Extract initramfs

use std::{fs::File, path::PathBuf};

use clap::Parser;
use initramfs_core::{compress, cpio::CpioArchive, Error, Result};

#[derive(Parser, Debug)]
#[command(name = "initramfs-extract")]
#[command(about = "Extract initramfs")]
struct Cli {
    /// Input initramfs file
    input: PathBuf,

    /// Output directory
    #[arg(short, long, default_value = ".")]
    output: PathBuf,

    /// Overwrite existing files
    #[arg(long)]
    force: bool,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    let file = File::open(&cli.input)?;
    let compression = compress::detect_compression(&cli.input);
    let decompressor = compress::Decompressor::new(compression, file)?;
    
    let archive = CpioArchive::read(decompressor)?;
    
    std::fs::create_dir_all(&cli.output)?;
    
    for entry in &archive.entries {
        let out_path = cli.output.join(entry.path.strip_prefix("/").unwrap_or(&entry.path));
        
        if out_path.exists() && !cli.force {
            if cli.verbose {
                println!("Skipping existing: {}", out_path.display());
            }
            continue;
        }
        
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        match entry.file_type {
            initramfs_core::cpio::CpioFileType::Regular => {
                if let Some(ref data) = entry.data {
                    std::fs::write(&out_path, data)?;
                }
            }
            initramfs_core::cpio::CpioFileType::Directory => {
                std::fs::create_dir_all(&out_path)?;
            }
            initramfs_core::cpio::CpioFileType::Symlink => {
                if let Some(ref target) = entry.link_target {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::symlink;
                        symlink(target, &out_path)?;
                    }
                    #[cfg(windows)]
                    {
                        // On Windows, create a junction or copy
                        std::fs::write(&out_path, target.to_string_lossy().as_bytes())?;
                    }
                }
            }
            _ => {
                if cli.verbose {
                    println!("Skipping special file: {}", out_path.display());
                }
            }
        }
        
        // Set permissions
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&out_path)?.permissions();
            perms.set_mode(entry.mode);
            std::fs::set_permissions(&out_path, perms)?;
        }
        
        if cli.verbose {
            println!("Extracted: {}", out_path.display());
        }
    }
    
    println!("Extracted {} entries to {}", archive.entries.len(), cli.output.display());
    Ok(())
}