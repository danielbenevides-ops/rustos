#!/usr/bin/env rust-script
//! {{name}} - {{description}}
//!
//! A rustOS binary application.

#![forbid(unsafe_code)]
#![warn(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
    missing_docs,
    missing_debug_implementations
)]

use std::process;

/// Application entry point.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if let Err(e) = run(&args) {
        eprintln!("Error: {}", e);
        process::exit(1);
    }

    Ok(())
}

/// Main application logic.
fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    // Parse command line arguments
    let matches = clap::Command::new(env!("CARGO_PKG_NAME"))
        .version(env!("CARGO_PKG_VERSION"))
        .about(env!("CARGO_PKG_DESCRIPTION"))
        .arg(
            clap::Arg::new("verbose")
                .short('v')
                .long("verbose")
                .action(clap::ArgAction::Count)
                .help("Increase verbosity"),
        )
        .arg(
            clap::Arg::new("config")
                .short('c')
                .long("config")
                .value_name("FILE")
                .help("Configuration file path"),
        )
        .get_matches_from(args);

    // Initialize logging
    let verbosity = matches.get_count("verbose");
    init_logging(verbosity);

    tracing::info!("Starting {{name}} v{}", env!("CARGO_PKG_VERSION"));

    // Load configuration if provided
    if let Some(config_path) = matches.get_one::<String>("config") {
        tracing::debug!("Loading config from: {}", config_path);
        // TODO: Load configuration
    }

    // TODO: Implement main application logic
    println!("Hello from {{name}}!");

    Ok(())
}

/// Initialize logging based on verbosity level.
fn init_logging(verbosity: u8) {
    use tracing_subscriber::{EnvFilter, FmtSubscriber};

    let filter = match verbosity {
        0 => EnvFilter::new("warn"),
        1 => EnvFilter::new("info"),
        2 => EnvFilter::new("debug"),
        _ => EnvFilter::new("trace"),
    };

    let subscriber = FmtSubscriber::builder()
        .with_env_filter(filter)
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .finish();

    tracing::subscriber::set_global_default(subscriber).expect("Failed to set logger");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run() {
        assert!(run(&[String::from("test")]).is_ok());
    }
}