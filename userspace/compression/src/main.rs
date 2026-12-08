//! rustos-compression: Compression utilities for rustos

use clap::Parser;

mod gzip;
mod bzip2;
mod xz;
mod zstd;
mod tar;

use gzip::Gzip;
use bzip2::Bzip2;
use xz::Xz;
use zstd::Zstd;
use tar::Tar;

#[derive(Parser, Debug)]
#[command(name = "rustos-compress", version, about = "Compression utilities")]
enum Command {
    /// Gzip compression
    Gzip(Gzip),
    /// Bzip2 compression
    Bzip2(Bzip2),
    /// XZ compression
    Xz(Xz),
    /// Zstd compression
    Zstd(Zstd),
    /// Tar archive
    Tar(Tar),
}

fn main() {
    let cmd = Command::parse();
    
    let result = match cmd {
        Command::Gzip(cmd) => cmd.run(),
        Command::Bzip2(cmd) => cmd.run(),
        Command::Xz(cmd) => cmd.run(),
        Command::Zstd(cmd) => cmd.run(),
        Command::Tar(cmd) => cmd.run(),
    };
    
    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}