//! List contents of initramfs

use std::{fs::File, path::PathBuf};

use clap::Parser;
use initramfs_core::{compress, cpio::CpioArchive, Error, Result};

#[derive(Parser, Debug)]
#[command(name = "initramfs-list")]
#[command(about = "List contents of initramfs")]
struct Cli {
    /// Input initramfs file
    input: PathBuf,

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
    
    // Read CPIO archive
    let archive = CpioArchive::read(decompressor)?;
    
    for entry in archive.entries {
        if cli.verbose {
            println!("{} {} {} {} {}", 
                entry.file_type_str(),
                format_mode(entry.mode),
                entry.size,
                entry.mtime,
                entry.path.display()
            );
        } else {
            println!("{}", entry.path.display());
        }
    }
    
    Ok(())
}

fn format_mode(mode: u32) -> String {
    let mut s = String::new();
    s.push(if mode & 0o400 != 0 { 'r' } else { '-' });
    s.push(if mode & 0o200 != 0 { 'w' } else { '-' });
    s.push(if mode & 0o100 != 0 { 'x' } else { '-' });
    s.push(if mode & 0o040 != 0 { 'r' } else { '-' });
    s.push(if mode & 0o020 != 0 { 'w' } else { '-' });
    s.push(if mode & 0o010 != 0 { 'x' } else { '-' });
    s.push(if mode & 0o004 != 0 { 'r' } else { '-' });
    s.push(if mode & 0o002 != 0 { 'w' } else { '-' });
    s.push(if mode & 0o001 != 0 { 'x' } else { '-' });
    s
}

trait FileTypeStr {
    fn file_type_str(&self) -> &'static str;
}

impl FileTypeStr for initramfs_core::cpio::CpioEntry {
    fn file_type_str(&self) -> &'static str {
        match self.file_type {
            initramfs_core::cpio::CpioFileType::Regular => "-",
            initramfs_core::cpio::CpioFileType::Directory => "d",
            initramfs_core::cpio::CpioFileType::Symlink => "l",
            initramfs_core::cpio::CpioFileType::CharacterDevice => "c",
            initramfs_core::cpio::CpioFileType::BlockDevice => "b",
            initramfs_core::cpio::CpioFileType::Fifo => "p",
            initramfs_core::cpio::CpioFileType::Socket => "s",
        }
    }
}