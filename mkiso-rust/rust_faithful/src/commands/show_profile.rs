//! Show profile command

use crate::config::Config;
use crate::error::Result;
use crate::profile::get_profiles;

pub fn execute(config: &Config, name: &str) -> Result<()> {
    let profiles = get_profiles();

    let profile = profiles.get(name).ok_or_else(|| {
        crate::error::MkisoError::InvalidProfile(format!("Profile '{}' not found", name))
    })?;

    println!("Profile: {}", profile.name);
    println!("Description: {}", profile.description);
    println!();

    println!("Packages ({}):", profile.packages.len());
    for pkg in &profile.packages {
        println!("  {}", pkg);
    }
    println!();

    println!("Services ({}):", profile.services.len());
    for svc in &profile.services {
        println!("  {}", svc);
    }
    println!();

    println!("Overlays ({}):", profile.overlays.len());
    for overlay in &profile.overlays {
        println!(
            "  {} -> {}",
            overlay.source.display(),
            overlay.destination.display()
        );
    }
    println!();

    println!("Users ({}):", profile.users.len());
    for user in &profile.users {
        println!("  {} (groups: {})", user.name, user.groups.join(", "));
    }
    println!();

    println!("Groups ({}):", profile.groups.len());
    for group in &profile.groups {
        println!("  {} (members: {})", group.name, group.members.join(", "));
    }

    Ok(())
}
