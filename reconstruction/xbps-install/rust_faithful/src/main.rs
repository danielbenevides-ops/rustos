//! xbps-install - Faithful pure-Rust reconstruction of Void Linux xbps-install
//!
//! This is the main entry point for the xbps-install command.

use xbps_install::cli::{Cli, Commands};
use xbps_install::install::{Installer, InstallOptions};
use xbps_install::Handle;
use xbps_install::error::Result;
use clap::Parser;

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Create a function to initialize handle
    let init_handle = || -> Result<Handle> {
        let mut handle = Handle::new();
        handle.rootdir = cli.rootdir.clone().unwrap_or("/".to_string());
        handle.confdir = cli.confdir.clone().unwrap_or_default();
        handle.sysconfdir = cli.sysconfdir.clone().unwrap_or_default();
        handle.cachedir = cli.cachedir.clone().unwrap_or_default();
        handle.flags = if cli.verbose { xbps_install::XBPS_FLAG_VERBOSE } else { 0 };
        handle.flags |= if cli.debug { xbps_install::XBPS_FLAG_DEBUG } else { 0 };
        
        // Set repository URI from CLI if provided
        if let Some(repo) = &cli.repository {
            handle.repo_uri = Some(repo.clone());
        }
        
        let rv = handle.init();
        if rv != 0 {
            return Err(xbps_install::error::XbpsInstallError::Internal(
                format!("failed to initialize: {}", xbps_install::strerror(rv))
            ));
        }
        
        let rv = handle.pkgdb_init();
        if rv != 0 {
            return Err(xbps_install::error::XbpsInstallError::Internal(
                format!("failed to initialize pkgdb: {}", xbps_install::strerror(rv))
            ));
        }
        
        Ok(handle)
    };
    
    // Execute the command
    match cli.command {
        Commands::Install(args) => {
            let handle = init_handle()?;
            let options = InstallOptions {
                dry_run: args.dry_run,
                force: args.force,
                update: args.update,
                recursive: args.recursive,
                ignore_conflicts: args.ignore_conflicts,
                download_only: args.download_only,
                yes: args.yes,
                packages: args.packages,
            };
            let mut installer = Installer::new(handle, options)?;
            installer.run()?;
        }
        Commands::Update(args) => {
            let handle = init_handle()?;
            let options = InstallOptions {
                dry_run: args.dry_run,
                force: args.force,
                update: true,
                recursive: args.recursive,
                ignore_conflicts: args.ignore_conflicts,
                download_only: args.download_only,
                yes: args.yes,
                packages: args.packages,
            };
            let mut installer = Installer::new(handle, options)?;
            installer.run()?;
        }
        Commands::Remove(_args) => {
            // TODO: Implement remove
            eprintln!("Remove command not yet implemented");
            std::process::exit(1);
        }
        Commands::Sync(_args) => {
            // TODO: Implement sync
            eprintln!("Sync command not yet implemented");
            std::process::exit(1);
        }
    }
    
    Ok(())
}