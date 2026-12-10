//! Validate command

use crate::config::Config;
use crate::error::Result;
use crate::profile::get_profiles;
use crate::util::verify_tools;

pub fn execute(config: &Config) -> Result<()> {
    println!("Validating configuration...");
    println!();

    // Check global config
    println!("Global configuration:");
    println!("  Arch: {}", config.global.arch);
    println!("  Default profile: {}", config.global.default_profile);
    println!("  Output dir: {}", config.global.output_dir.display());
    println!("  Temp dir: {}", config.global.temp_dir.display());
    println!("  Jobs: {}", config.global.jobs);
    println!("  Verbose: {}", config.global.verbose);
    println!("  Dry run: {}", config.global.dry_run);
    println!("  Keep temp: {}", config.global.keep_temp);
    println!("  Source date epoch: {:?}", config.global.source_date_epoch);
    println!("  Kernel path: {}", config.global.kernel_path.display());
    println!(
        "  Initramfs path: {}",
        config.global.initramfs_path.display()
    );
    println!("  Yamiwall path: {}", config.global.yamiwall_path.display());
    println!(
        "  Desktop config path: {}",
        config.global.desktop_config_path.display()
    );
    println!();

    // Check repositories
    println!("Repositories:");
    for repo in &config.global.repositories {
        if repo.enabled {
            println!(
                "  {} ({}) - {}",
                repo.name,
                repo.url,
                if repo.signed { "signed" } else { "unsigned" }
            );
        }
    }
    println!();

    // Check profiles
    println!("Profiles:");
    let package_profiles = get_profiles();
    for (name, profile) in &config.profiles {
        let pkg_profile = package_profiles.get(name);
        println!("  {}: {}", name, profile.description);
        println!("    Packages: {}", profile.packages.len());
        println!("    Extra packages: {}", profile.extra_packages.len());
        println!("    Exclude packages: {}", profile.exclude_packages.len());
        println!("    Services: {}", profile.services.len());
        println!("    Overlays: {}", profile.overlays.len());
        println!("    Users: {}", profile.users.len());
        println!("    Groups: {}", profile.groups.len());
        println!("    Include desktop: {}", profile.include_desktop);
        println!("    Include dev: {}", profile.include_dev);

        if let Some(pkg_profile) = pkg_profile {
            println!(
                "    Package profile packages: {}",
                pkg_profile.packages.len()
            );
            println!(
                "    Package profile services: {}",
                pkg_profile.services.len()
            );
        }
    }
    println!();

    // Verify tools
    println!("Verifying required tools...");
    match verify_tools() {
        Ok(()) => println!("All required tools found!"),
        Err(e) => {
            eprintln!("Missing tools: {}", e);
            return Err(e);
        }
    }
    println!();

    // Check paths
    println!("Checking paths...");
    let paths = [
        ("Kernel", &config.global.kernel_path),
        ("Initramfs", &config.global.initramfs_path),
        ("Yamiwall", &config.global.yamiwall_path),
        ("Desktop config", &config.global.desktop_config_path),
    ];

    for (name, path) in &paths {
        if path.exists() {
            println!("  {}: {} (exists)", name, path.display());
        } else {
            println!("  {}: {} (NOT FOUND)", name, path.display());
        }
    }
    println!();

    println!("Configuration validation complete!");
    Ok(())
}
