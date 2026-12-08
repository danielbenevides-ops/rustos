//! List profiles command

use crate::config::Config;
use crate::error::Result;

/// List available profiles
pub fn list_profiles(config: &Config) -> Result<()> {
    println!("Available profiles:");
    println!();
    
    for (name, profile) in &config.profiles {
        println!("  {}", name);
        println!("    Description: {}", profile.description);
        println!("    Packages: {}", profile.packages.len());
        println!("    Kernel: {}", profile.kernel);
        println!("    Bootloader: BIOS={}, UEFI={}", profile.bootloader.grub_bios, profile.bootloader.grub_efi);
        println!();
    }
    
    Ok(())
}