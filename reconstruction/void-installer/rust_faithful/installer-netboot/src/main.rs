//! Netboot support for void-installer

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::{info, warn, error};
use installer_core::config::*;

#[derive(Parser)]
#[command(name = "void-installer-netboot")]
#[command(about = "Netboot server for void-installer", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Bind address
    #[arg(short, long, default_value = "0.0.0.0")]
    bind: String,

    /// Port
    #[arg(short, long, default_value = "8080")]
    port: u16,

    /// TFTP root directory
    #[arg(long, default_value = "/var/lib/tftpboot")]
    tftp_root: PathBuf,

    /// HTTP root directory
    #[arg(long, default_value = "/var/www/void-installer")]
    http_root: PathBuf,

    /// Enable DHCP server
    #[arg(long)]
    dhcp: bool,

    /// DHCP range start
    #[arg(long)]
    dhcp_start: Option<Ipv4Addr>,

    /// DHCP range end
    #[arg(long)]
    dhcp_end: Option<Ipv4Addr>,

    /// Gateway IP
    #[arg(long)]
    gateway: Option<Ipv4Addr>,

    /// DNS server
    #[arg(long)]
    dns: Option<Ipv4Addr>,

    /// Network interface
    #[arg(long)]
    interface: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start netboot server
    Serve,
    
    /// Generate netboot artifacts
    Generate {
        /// Output directory
        #[arg(short, long, default_value = "./netboot")]
        output: PathBuf,
        
        /// Kernel path
        #[arg(long)]
        kernel: PathBuf,
        
        /// Initramfs path
        #[arg(long)]
        initramfs: PathBuf,
        
        /// Installer binary path
        #[arg(long)]
        installer: PathBuf,
        
        /// Architecture
        #[arg(long, default_value = "x86_64")]
        arch: String,
    },
    
    /// Create PXE configuration
    PxeConfig {
        /// Output directory
        #[arg(short, long, default_value = "./pxe")]
        output: PathBuf,
        
        /// Kernel path
        #[arg(long)]
        kernel: PathBuf,
        
        /// Initramfs path
        #[arg(long)]
        initramfs: PathBuf,
        
        /// Installer args
        #[arg(long)]
        installer_args: Vec<String>,
    },
    
    /// Show version
    Version,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    installer_core::logging::init_console_logging(false)?;

    match cli.command {
        Commands::Serve => {
            serve(cli).await?;
        }
        Commands::Generate { output, kernel, initramfs, installer, arch } => {
            generate_netboot(output, kernel, initramfs, installer, arch)?;
        }
        Commands::PxeConfig { output, kernel, initramfs, installer_args } => {
            generate_pxe_config(output, kernel, initramfs, installer_args)?;
        }
        Commands::Version => {
            show_version();
        }
    }

    Ok(())
}

async fn serve(cli: Cli) -> Result<()> {
    info!("Starting netboot server on {}:{}", cli.bind, cli.port);
    
    let bind_addr: SocketAddr = format!("{}:{}", cli.bind, cli.port).parse()?;
    
    // Start HTTP server for installer distribution
    let http_handle = start_http_server(cli.http_root, bind_addr.port()).await?;
    
    // Start TFTP server for PXE boot files
    let tftp_handle = start_tftp_server(cli.tftp_root).await?;
    
    // Start DHCP server if enabled
    let dhcp_handle = if cli.dhcp {
        Some(start_dhcp_server(cli).await?)
    } else {
        None
    };
    
    // Wait for shutdown signal
    tokio::signal::ctrl_c().await?;
    info!("Shutting down netboot server");
    
    http_handle.abort();
    tftp_handle.abort();
    if let Some(h) = dhcp_handle {
        h.abort();
    }
    
    Ok(())
}

async fn start_http_server(root: PathBuf, port: u16) -> Result<tokio::task::JoinHandle<()>> {
    use axum::{Router, routing::get, serve::Serve, extract::Path};
    use tower_http::services::ServeDir;
    use std::net::SocketAddr;
    
    let app = Router::new()
        .route("/installer", get(serve_installer))
        .route("/config/*path", get(serve_config))
        .fallback_service(ServeDir::new(root));
    
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    
    Ok(handle)
}

async fn serve_installer() -> axum::response::Response {
    // Serve the installer binary
    axum::response::Response::new("Installer binary would be served here".into())
}

async fn serve_config(Path(path): Path<String>) -> axum::response::Response {
    // Serve configuration files
    axum::response::Response::new(format!("Config: {}", path).into())
}

async fn start_tftp_server(root: PathBuf) -> Result<tokio::task::JoinHandle<()>> {
    use tftp::server::Server;
    use std::net::UdpSocket;
    
    let socket = UdpSocket::bind("0.0.0.0:69")?;
    
    let handle = tokio::spawn(async move {
        let server = Server::new(socket, root);
        server.run().await.unwrap();
    });
    
    Ok(handle)
}

async fn start_dhcp_server(cli: Cli) -> Result<tokio::task::JoinHandle<()>> {
    use dhcp::server::Server;
    use std::net::UdpSocket;
    
    let socket = UdpSocket::bind("0.0.0.0:67")?;
    
    let start = cli.dhcp_start.unwrap_or(Ipv4Addr::new(192, 168, 1, 100));
    let end = cli.dhcp_end.unwrap_or(Ipv4Addr::new(192, 168, 1, 200));
    let gateway = cli.gateway.unwrap_or(Ipv4Addr::new(192, 168, 1, 1));
    let dns = cli.dns.unwrap_or(Ipv4Addr::new(1, 1, 1, 1));
    
    let handle = tokio::spawn(async move {
        // DHCP server would run here
        info!("DHCP server would serve range {}-{}", start, end);
    });
    
    Ok(handle)
}

fn generate_netboot(
    output: PathBuf, 
    kernel: PathBuf, 
    initramfs: PathBuf, 
    installer: PathBuf, 
    arch: String
) -> Result<()> {
    info!("Generating netboot artifacts in {}", output.display());
    
    std::fs::create_dir_all(&output)?;
    std::fs::create_dir_all(output.join("pxelinux.cfg"))?;
    std::fs::create_dir_all(output.join("grub"))?;
    std::fs::create_dir_all(output.join("efi"))?;
    
    // Copy kernel and initramfs
    std::fs::copy(&kernel, output.join("vmlinuz"))?;
    std::fs::copy(&initramfs, output.join("initramfs.img"))?;
    
    // Copy installer
    std::fs::copy(&installer, output.join("void-installer"))?;
    
    // Generate iPXE script
    let ipxe_script = format!(r#"#!ipxe
kernel vmlinuz initrd=initramfs.img root=/dev/ram0 rdinit=/void-installer {}
initrd initramfs.img
boot
"#, "");
    std::fs::write(output.join("boot.ipxe"), ipxe_script)?;
    
    // Generate GRUB config
    let grub_cfg = format!(r#"
set timeout=10
set default=0

menuentry "Void Linux Installer ({})" {{
    linux /vmlinuz initrd=/initramfs.img root=/dev/ram0 rdinit=/void-installer
    initrd /initramfs.img
}}
"#, arch);
    std::fs::write(output.join("grub/grub.cfg"), grub_cfg)?;
    
    // Generate syslinux config
    let syslinux_cfg = format!(r#"
DEFAULT installer
PROMPT 1
TIMEOUT 100

LABEL installer
    KERNEL vmlinuz
    APPEND initrd=initramfs.img root=/dev/ram0 rdinit=/void-installer
"#);
    std::fs::write(output.join("pxelinux.cfg/default"), syslinux_cfg)?;
    
    // Generate EFI boot entry
    let efistub = format!(r#"
\EFI\BOOT\BOOTX64.EFI
"#);
    std::fs::write(output.join("efi/startup.nsh"), efistub)?;
    
    info!("Netboot artifacts generated successfully");
    println!("Netboot artifacts generated in {}", output.display());
    println!("  - vmlinuz (kernel)");
    println!("  - initramfs.img (initramfs)");
    println!("  - void-installer (installer binary)");
    println!("  - boot.ipxe (iPXE script)");
    println!("  - grub/grub.cfg (GRUB config)");
    println!("  - pxelinux.cfg/default (Syslinux config)");
    println!("  - efi/startup.nsh (EFI startup)");
    
    Ok(())
}

fn generate_pxe_config(
    output: PathBuf, 
    kernel: PathBuf, 
    initramfs: PathBuf, 
    installer_args: Vec<String>
) -> Result<()> {
    info!("Generating PXE configuration in {}", output.display());
    
    std::fs::create_dir_all(&output)?;
    std::fs::create_dir_all(output.join("pxelinux.cfg"))?;
    std::fs::create_dir_all(output.join("grub"))?;
    
    // Copy kernel and initramfs
    std::fs::copy(&kernel, output.join("vmlinuz"))?;
    std::fs::copy(&initramfs, output.join("initramfs.img"))?;
    
    let installer_args_str = installer_args.join(" ");
    
    // Syslinux config
    let syslinux = format!(r#"
DEFAULT installer
PROMPT 1
TIMEOUT 100
ONTIMEOUT installer

LABEL installer
    MENU LABEL ^Void Linux Installer
    KERNEL vmlinuz
    APPEND initrd=initramfs.img root=/dev/ram0 rdinit=/void-installer {}

LABEL installer-debug
    MENU LABEL Void Linux Installer (Debug)
    KERNEL vmlinuz
    APPEND initrd=initramfs.img root=/dev/ram0 rdinit=/void-installer {} loglevel=7

LABEL memtest
    MENU LABEL Memory Test (memtest86+)
    KERNEL memtest86+.bin
"#, installer_args_str, installer_args_str);
    
    std::fs::write(output.join("pxelinux.cfg/default"), syslinux)?;
    
    // GRUB config
    let grub = format!(r#"
set timeout=10
set default=0
set gfxmode=auto
insmod all_video

menuentry "Void Linux Installer" {{
    linux /vmlinuz initrd=/initramfs.img root=/dev/ram0 rdinit=/void-installer {}
    initrd /initramfs.img
}}

menuentry "Void Linux Installer (Debug)" {{
    linux /vmlinuz initrd=/initramfs.img root=/dev/ram0 rdinit=/void-installer {} loglevel=7
    initrd /initramfs.img
}}

menuentry "Memory Test (memtest86+)" {{
    linux16 /memtest86+.bin
}}
"#, installer_args_str, installer_args_str);
    
    std::fs::write(output.join("grub/grub.cfg"), grub)?;
    
    // iPXE script
    let ipxe = format!(r#"#!ipxe
set installer-args {}
kernel vmlinuz initrd=initramfs.img root=/dev/ram0 rdinit=/void-installer ${installer-args}
initrd initramfs.img
boot
"#, installer_args_str);
    
    std::fs::write(output.join("boot.ipxe"), ipxe)?;
    
    info!("PXE configuration generated successfully");
    println!("PXE configuration generated in {}", output.display());
    
    Ok(())
}

fn show_version() {
    println!("void-installer-netboot {}", env!("CARGO_PKG_VERSION"));
    println!("Netboot server for Void Linux installer");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_pxe_config() {
        let temp_dir = tempfile::tempdir().unwrap();
        let kernel = temp_dir.path().join("vmlinuz");
        let initramfs = temp_dir.path().join("initramfs.img");
        std::fs::write(&kernel, b"kernel").unwrap();
        std::fs::write(&initramfs, b"initramfs").unwrap();
        
        let output = temp_dir.path().join("pxe");
        generate_pxe_config(output, kernel, initramfs, vec![]).unwrap();
        
        assert!(temp_dir.path().join("pxe/vmlinuz").exists());
        assert!(temp_dir.path().join("pxe/initramfs.img").exists());
        assert!(temp_dir.path().join("pxe/pxelinux.cfg/default").exists());
        assert!(temp_dir.path().join("pxe/grub/grub.cfg").exists());
        assert!(temp_dir.path().join("pxe/boot.ipxe").exists());
    }
}