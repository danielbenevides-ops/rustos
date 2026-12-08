//! List profiles command

use crate::config::Config;
use crate::error::Result;
use crate::profile::get_profiles;

pub fn execute(config: &Config) -> Result<()> {
    let profiles = get_profiles();
    
    println!("Available profiles:");
    println!();
    
    for (name, profile) in profiles {
        let is_default = name == config.global.default_profile;
        let marker = if is_default { " (default)" } else { "" };
        println!("  {}{}", name, marker);
        println!("    {}", profile.description);
        println!("    Packages: {}", profile.packages.len());
        println!("    Services: {}", profile.services.len());
        println!();
    }
    
    Ok(())
}