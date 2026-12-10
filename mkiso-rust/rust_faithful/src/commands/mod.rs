//! Command implementations for rustos-mkiso

pub mod build;
pub mod clean;
pub mod generate_config;
pub mod list_profiles;
pub mod show_profile;
pub mod validate;
pub mod verify;

use crate::cli::Command;
use crate::config::Config;
use crate::error::Result;

pub fn execute_command(config: &Config, command: &Command) -> Result<()> {
    match command {
        Command::Build { profile } => build::execute(config, profile),
        Command::ListProfiles => list_profiles::execute(config),
        Command::ShowProfile { name } => show_profile::execute(config, name),
        Command::Validate => validate::execute(config),
        Command::GenerateConfig { output } => generate_config::execute(config, output),
        Command::Clean { temp_dir } => clean::execute(config, temp_dir),
        Command::Verify { iso } => verify::execute(config, iso),
    }
}
