//! Show profile details command

use crate::config::Config;
use crate::error::Result;

/// Show profile details
pub fn show_profile(config: &Config, profile_name: &str) -> Result<()> {
    let profile = config.get_profile(profile_name)?;
    
    println!("Profile: {}", profile.name);
    println!("Description: {}", profile.description);
    println!();
    
    println!("Packages ({})", profile.packages.len());
    for pkg in &profile.packages {
        println!("  {}", pkg);
    }
    println!();
    
    if !profile.extra_packages.is_empty() {
        println!("Extra packages ({})", profile.extra_packages.len());
        for pkg in &profile.extra_packages {
            println!("  {}", pkg);
        }
        println!();
    }
    
    if !profile.exclude_packages.is_empty() {
        println!("Excluded packages ({})", profile.exclude_packages.len());
        for pkg in &profile.exclude_packages {
            println!("  {}", pkg);
        }
        println!();
    }
    
    println!("Kernel: {}", profile.kernel);
    println!("Kernel parameters: {}", profile.kernel_params.join(" "));
    println!();
    
    println!("Initramfs modules: {}", profile.initramfs_modules.join(", "));
    println!("Initramfs hostonly: {}", profile.initramfs_hostonly);
    println!();
    
    println!("Bootloader:");
    println!("  GRUB BIOS: {}", profile.bootloader.grub_bios);
    println!("  GRUB UEFI: {}", profile.bootloader.grub_efi);
    println!("  Timeout: {}s", profile.bootloader.grub_timeout);
    println!("  Secure boot: {}", profile.bootloader.secure_boot);
    println!("  ESP size: {}MB", profile.bootloader.esp_size_mb);
    println!();
    
    if !profile.overlays.is_empty() {
        println!("Overlays:");
        for overlay in &profile.overlays {
            println!("  {} -> {} (perms: {}, ownership: {})", 
                overlay.source.display(), 
                overlay.destination.display(),
                overlay.preserve_permissions,
                overlay.preserve_ownership);
        }
        println!();
    }
    
    println!("System:");
    println!("  Hostname: {}", profile.system.hostname);
    println!("  Timezone: {}", profile.system.timezone);
    println!("  Locale: {}", profile.system.locale);
    println!("  Keymap: {}", profile.system.keymap);
    println!("  Root password: {}", if profile.system.root_password.is_some() { "set" } else { "not set" });
    println!("  Sudo wheel: {}", profile.system.sudo_wheel);
    println!();
    
    println!("Network:");
    println!("  DHCP: {}", profile.system.network.dhcp);
    if let Some(ip) = &profile.system.network.static_ip {
        println!("  Static IP: {}", ip);
    }
    if let Some(gw) = &profile.system.network.gateway {
        println!("  Gateway: {}", gw);
    }
    if !profile.system.network.dns.is_empty() {
        println!("  DNS: {}", profile.system.network.dns.join(", "));
    }
    println!();
    
    println!("Services enabled:");
    for svc in &profile.services {
        println!("  {}", svc);
    }
    println!();
    
    println!("Services disabled:");
    for svc in &profile.disabled_services {
        println!("  {}", svc);
    }
    println!();
    
    println!("Users:");
    for user in &profile.users {
        println!("  {} (uid: {:?}, groups: {:?}, sudo: {})", 
            user.name, user.uid, user.groups, user.sudo);
    }
    println!();
    
    println!("Groups:");
    for group in &profile.groups {
        println!("  {} (gid: {:?}, members: {:?})", 
            group.name, group.gid, group.members);
    }
    println!();
    
    println!("Filesystem:");
    println!("  Type: {}", profile.filesystem.fs_type);
    println!("  Size: {}MB", if profile.filesystem.fs_size_mb == 0 { "auto".to_string() } else { profile.filesystem.fs_size_mb.to_string() });
    println!("  Label: {}", profile.filesystem.fs_label);
    println!("  Compression: {}", profile.filesystem.squashfs_compression);
    println!("  Block size: {}", profile.filesystem.squashfs_block_size);
    println!();
    
    println!("ISO metadata:");
    println!("  Label: {}", profile.iso_label);
    println!("  Publisher: {}", profile.iso_publisher);
    println!("  Application: {}", profile.iso_application);
    
    Ok(())
}