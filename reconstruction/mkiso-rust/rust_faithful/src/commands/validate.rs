//! Validate configuration command

use crate::config::Config;
use crate::error::Result;
use crate::util::validate_arch;

/// Validate configuration
pub fn validate_config(config: &Config) -> Result<()> {
    println!("Validating configuration...");
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    
    // Validate global config
    if let Err(e) = validate_arch(&config.global.arch) {
        errors.push(format!("Global: {}", e));
    }
    
    if config.global.repositories.is_empty() {
        errors.push("Global: No repositories configured".to_string());
    }
    
    for repo in &config.global.repositories {
        if repo.url.is_empty() {
            errors.push("Repository: URL cannot be empty".to_string());
        }
    }
    
    if config.global.jobs == 0 {
        errors.push("Global: jobs must be > 0".to_string());
    }
    
    // Validate profiles
    for (name, profile) in &config.profiles {
        if profile.packages.is_empty() {
            warnings.push(format!("Profile '{}': No base packages defined", name));
        }
        
        if let Err(e) = validate_arch(&config.global.arch) {
            errors.push(format!("Profile '{}': {}", name, e));
        }
        
        if profile.kernel.is_empty() {
            errors.push(format!("Profile '{}': Kernel not specified", name));
        }
        
        // Validate bootloader
        if !profile.bootloader.grub_bios && !profile.bootloader.grub_efi {
            warnings.push(format!("Profile '{}': No bootloader enabled", name));
        }
        
        // Validate filesystem
        if profile.filesystem.squashfs_block_size == 0 {
            warnings.push(format!("Profile '{}': squashfs block size is 0", name));
        }
        
        // Validate overlays
        for overlay in &profile.overlays {
            if !overlay.source.exists() {
                warnings.push(format!("Profile '{}': Overlay source not found: {}", name, overlay.source.display()));
            }
        }
        
        // Validate users
        for user in &profile.users {
            if user.name.is_empty() {
                errors.push(format!("Profile '{}': User with empty name", name));
            }
        }
        
        // Validate groups
        for group in &profile.groups {
            if group.name.is_empty() {
                errors.push(format!("Profile '{}': Group with empty name", name));
            }
        }
    }
    
    // Check default profile exists
    if !config.profiles.contains_key(&config.global.default_profile) {
        errors.push(format!("Default profile '{}' not found", config.global.default_profile));
    }
    
    // Output results
    if !warnings.is_empty() {
        println!("\nWarnings:");
        for w in &warnings {
            println!("  WARNING: {}", w);
        }
    }
    
    if !errors.is_empty() {
        println!("\nErrors:");
        for e in &errors {
            println!("  ERROR: {}", e);
        }
        println!("\nValidation FAILED");
        return Err(crate::error::MkisoError::Config("Configuration validation failed".to_string()));
    }
    
    println!("\nValidation PASSED");
    Ok(())
}