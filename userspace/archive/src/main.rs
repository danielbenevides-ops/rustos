//! rustos-archive: Archive utilities for rustos

use clap::Parser;

mod cpio;
mod ar;

use cpio::Cpio;
use ar::Ar;

#[derive(Parser, Debug)]
#[command(name = "rustos-archive", version, about = "Archive utilities")]
enum Command {
    /// Cpio archive
    Cpio(Cpio),
    /// Ar archive
    Ar(Ar),
}

fn main() {
    let cmd = Command::parse();
    
    let result = match cmd {
        Command::Cpio(cmd) => cmd.run(),
        Command::Ar(cmd) => cmd.run(),
    };
    
    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}