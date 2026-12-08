//! Verify initramfs integrity

use std::{fs::File, path::PathBuf};

use clap::Parser;
use initramfs_core::{compress, cpio::CpioArchive, Error, Result, utils::sha256_file};

#[derive(Parser, Debug)]
#[command(name = "initramfs-verify")]
#[command(about = "Verify initramfs integrity")]
struct Cli {
    /// Input initramfs file
    input: PathBuf,

    /// Expected SHA256 checksum
    #[arg(long)]
    sha256: Option<String>,

    /// Expected BLAKE3 checksum
    #[arg(long)]
    blake3: Option<String>,

    /// Verify CPIO structure
    #[arg(long)]
    verify_cpio: bool,
}

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    // Verify file checksums
    if let Some(expected) = cli.sha256 {
        let actual = sha256_file(&cli.input)?;
        if actual == expected {
            println!("SHA256: OK");
        } else {
            eprintln!("SHA256: MISMATCH");
            eprintln!("  Expected: {}", expected);
            eprintln!("  Actual:   {}", actual);
            return Err(Error::InvalidArgument("SHA256 mismatch".to_string()));
        }
    }

    if let Some(expected) = cli.blake3 {
        let actual = initramfs_core::utils::blake3_file(&cli.input)?;
        if actual == expected {
            println!("BLAKE3: OK");
        } else {
            eprintln!("BLAKE3: MISMATCH");
            eprintln!("  Expected: {}", expected);
            eprintln!("  Actual:   {}", actual);
            return Err(Error::InvalidArgument("BLAKE3 mismatch".to_string()));
        }
    }

    // Verify CPIO structure
    if cli.verify_cpio {
        let file = File::open(&cli.input)?;
        let compression = compress::detect_compression(&cli.input);
        let decompressor = compress::Decompressor::new(compression, file)?;
        
        let archive = CpioArchive::read(decompressor)?;
        println!("CPIO structure: OK ({} entries)", archive.entries.len());
    }

    println!("Verification successful");
    Ok(())
}