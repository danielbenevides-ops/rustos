//! Command implementations for mkiso

pub mod build;
pub mod list_profiles;
pub mod show_profile;
pub mod validate;
pub mod generate_config;
pub mod clean;
pub mod verify;

use crate::error::Result;
use crate::cli::Command;
use crate::config::Config;

/// Execute a command
pub fn execute_command(config: &Config, command: &Command) -> Result<()> {
    match command {
        Command::Build { profile } => {
            let profile_name = profile.as_deref().unwrap_or(&config.global.default_profile);
            build::build_iso(config, profile_name)
        }
        Command::ListProfiles => list_profiles::list_profiles(config),
        Command::ShowProfile { profile } => show_profile::show_profile(config, profile),
        Command::Validate => validate::validate_config(config),
        Command::GenerateConfig { output } => generate_config::generate_config(config, output),
        Command::Clean { temp_dir } => clean::clean_temp(temp_dir),
        Command::Verify { iso_file, signature, checksums } => verify::verify_iso(iso_file, signature, checksums),
    }
}