//! Package profiles for RUSTOS
//!
//! Defines package sets for different profiles: base, desktop, dev

use std::collections::HashMap;
use std::path::PathBuf;

/// Package profile containing all packages needed for a specific configuration
#[derive(Debug, Clone)]
pub struct PackageProfile {
    pub name: String,
    pub description: String,
    pub packages: Vec<String>,
    pub exclude_packages: Vec<String>,
    pub services: Vec<String>,
    pub overlays: Vec<OverlayEntry>,
    pub users: Vec<UserEntry>,
    pub groups: Vec<GroupEntry>,
}

/// Overlay entry for copying files into rootfs
#[derive(Debug, Clone)]
pub struct OverlayEntry {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub preserve_permissions: bool,
    pub preserve_ownership: bool,
}

/// User entry for creating users
#[derive(Debug, Clone)]
pub struct UserEntry {
    pub name: String,
    pub groups: Vec<String>,
    pub shell: String,
    pub sudo: bool,
}

/// Group entry for creating groups
#[derive(Debug, Clone)]
pub struct GroupEntry {
    pub name: String,
    pub members: Vec<String>,
}

/// Get all available profiles
pub fn get_profiles() -> HashMap<String, PackageProfile> {
    let mut profiles = HashMap::new();

    // Base profile - minimal RUSTOS system
    profiles.insert(
        "base".to_string(),
        PackageProfile {
            name: "base".to_string(),
            description: "Base RUSTOS system with runit".to_string(),
            packages: vec![
                "base-files".to_string(),
                "base-system".to_string(),
                "bash".to_string(),
                "coreutils".to_string(),
                "findutils".to_string(),
                "grep".to_string(),
                "sed".to_string(),
                "gawk".to_string(),
                "diffutils".to_string(),
                "tar".to_string(),
                "gzip".to_string(),
                "bzip2".to_string(),
                "xz".to_string(),
                "zstd".to_string(),
                "less".to_string(),
                "vim".to_string(),
                "runit".to_string(),
                "runit-void".to_string(),
                "xbps".to_string(),
                "busybox".to_string(),
                "linux-firmware".to_string(),
                "grub".to_string(),
                "efibootmgr".to_string(),
            ],
            exclude_packages: vec![],
            services: vec![
                "dhcpcd".to_string(),
                "sshd".to_string(),
                "udevd".to_string(),
                "cron".to_string(),
                "ntpd".to_string(),
                "agetty-tty1".to_string(),
                "agetty-tty2".to_string(),
                "agetty-tty3".to_string(),
                "agetty-tty4".to_string(),
                "agetty-tty5".to_string(),
                "agetty-tty6".to_string(),
            ],
            overlays: vec![],
            users: vec![],
            groups: vec![],
        },
    );

    // Desktop profile - full desktop environment
    profiles.insert(
        "desktop".to_string(),
        PackageProfile {
            name: "desktop".to_string(),
            description: "RUSTOS with niri, waybar, foot, and yamiwall".to_string(),
            packages: vec![
                "base-files".to_string(),
                "base-system".to_string(),
                "bash".to_string(),
                "coreutils".to_string(),
                "findutils".to_string(),
                "grep".to_string(),
                "sed".to_string(),
                "gawk".to_string(),
                "diffutils".to_string(),
                "tar".to_string(),
                "gzip".to_string(),
                "bzip2".to_string(),
                "xz".to_string(),
                "zstd".to_string(),
                "less".to_string(),
                "vim".to_string(),
                "runit".to_string(),
                "runit-void".to_string(),
                "xbps".to_string(),
                "busybox".to_string(),
                "linux-firmware".to_string(),
                "grub".to_string(),
                "efibootmgr".to_string(),
                // Wayland/desktop
                "niri".to_string(),
                "Waybar".to_string(),
                "foot".to_string(),
                "wlroots".to_string(),
                "libseat".to_string(),
                "seatd".to_string(),
                "pipewire".to_string(),
                "wireplumber".to_string(),
                "libpipewire".to_string(),
                "gtk4".to_string(),
                "gtk+3".to_string(),
                "adwaita-icon-theme".to_string(),
                "fontconfig".to_string(),
                "noto-fonts-ttf".to_string(),
                "noto-fonts-emoji".to_string(),
                "polkit".to_string(),
                "dbus".to_string(),
                "elogind".to_string(),
                // Network
                "NetworkManager".to_string(),
                "openssh".to_string(),
                "sudo".to_string(),
                // Utils
                "curl".to_string(),
                "wget".to_string(),
                "git".to_string(),
                "htop".to_string(),
                "btop".to_string(),
            ],
            exclude_packages: vec![],
            services: vec![
                "dhcpcd".to_string(),
                "sshd".to_string(),
                "udevd".to_string(),
                "dbus".to_string(),
                "seatd".to_string(),
                "pipewire".to_string(),
                "wireplumber".to_string(),
                "NetworkManager".to_string(),
                "elogind".to_string(),
                "cron".to_string(),
                "ntpd".to_string(),
                "agetty-tty1".to_string(),
                "agetty-tty2".to_string(),
                "agetty-tty3".to_string(),
                "agetty-tty4".to_string(),
                "agetty-tty5".to_string(),
                "agetty-tty6".to_string(),
            ],
            overlays: vec![
                OverlayEntry {
                    source: PathBuf::from("/h/rustos/userspace/desktop-rice/.config"),
                    destination: PathBuf::from("/etc/skel/.config"),
                    preserve_permissions: true,
                    preserve_ownership: false,
                },
                OverlayEntry {
                    source: PathBuf::from("/h/rustos/userspace/desktop-rice/yamiwall_port"),
                    destination: PathBuf::from("/opt/yamiwall"),
                    preserve_permissions: true,
                    preserve_ownership: false,
                },
            ],
            users: vec![UserEntry {
                name: "rustos".to_string(),
                groups: vec![
                    "wheel".to_string(),
                    "video".to_string(),
                    "audio".to_string(),
                    "seat".to_string(),
                ],
                shell: "/bin/bash".to_string(),
                sudo: true,
            }],
            groups: vec![GroupEntry {
                name: "autologin".to_string(),
                members: vec!["rustos".to_string()],
            }],
        },
    );

    // Dev profile - desktop + development tools
    profiles.insert(
        "dev".to_string(),
        PackageProfile {
            name: "dev".to_string(),
            description: "RUSTOS with full development environment".to_string(),
            packages: vec![
                "base-files".to_string(),
                "base-system".to_string(),
                "bash".to_string(),
                "coreutils".to_string(),
                "findutils".to_string(),
                "grep".to_string(),
                "sed".to_string(),
                "gawk".to_string(),
                "diffutils".to_string(),
                "tar".to_string(),
                "gzip".to_string(),
                "bzip2".to_string(),
                "xz".to_string(),
                "zstd".to_string(),
                "less".to_string(),
                "vim".to_string(),
                "runit".to_string(),
                "runit-void".to_string(),
                "xbps".to_string(),
                "busybox".to_string(),
                "linux-firmware".to_string(),
                "grub".to_string(),
                "efibootmgr".to_string(),
                // Wayland/desktop
                "niri".to_string(),
                "Waybar".to_string(),
                "foot".to_string(),
                "wlroots".to_string(),
                "libseat".to_string(),
                "seatd".to_string(),
                "pipewire".to_string(),
                "wireplumber".to_string(),
                "libpipewire".to_string(),
                "gtk4".to_string(),
                "gtk+3".to_string(),
                "adwaita-icon-theme".to_string(),
                "fontconfig".to_string(),
                "noto-fonts-ttf".to_string(),
                "noto-fonts-emoji".to_string(),
                "polkit".to_string(),
                "dbus".to_string(),
                "elogind".to_string(),
                // Network
                "NetworkManager".to_string(),
                "openssh".to_string(),
                "sudo".to_string(),
                // Utils
                "curl".to_string(),
                "wget".to_string(),
                "git".to_string(),
                "htop".to_string(),
                "btop".to_string(),
                // Development
                "rust".to_string(),
                "cargo".to_string(),
                "rust-analyzer".to_string(),
                "gcc".to_string(),
                "make".to_string(),
                "cmake".to_string(),
                "pkg-config".to_string(),
                "llvm".to_string(),
                "lldb".to_string(),
                "gdb".to_string(),
                "valgrind".to_string(),
                "strace".to_string(),
                "ltrace".to_string(),
            ],
            exclude_packages: vec![],
            services: vec![
                "dhcpcd".to_string(),
                "sshd".to_string(),
                "udevd".to_string(),
                "dbus".to_string(),
                "seatd".to_string(),
                "pipewire".to_string(),
                "wireplumber".to_string(),
                "NetworkManager".to_string(),
                "elogind".to_string(),
                "cron".to_string(),
                "ntpd".to_string(),
                "agetty-tty1".to_string(),
                "agetty-tty2".to_string(),
                "agetty-tty3".to_string(),
                "agetty-tty4".to_string(),
                "agetty-tty5".to_string(),
                "agetty-tty6".to_string(),
            ],
            overlays: vec![
                OverlayEntry {
                    source: PathBuf::from("/h/rustos/userspace/desktop-rice/.config"),
                    destination: PathBuf::from("/etc/skel/.config"),
                    preserve_permissions: true,
                    preserve_ownership: false,
                },
                OverlayEntry {
                    source: PathBuf::from("/h/rustos/userspace/desktop-rice/yamiwall_port"),
                    destination: PathBuf::from("/opt/yamiwall"),
                    preserve_permissions: true,
                    preserve_ownership: false,
                },
            ],
            users: vec![UserEntry {
                name: "rustos".to_string(),
                groups: vec![
                    "wheel".to_string(),
                    "video".to_string(),
                    "audio".to_string(),
                    "seat".to_string(),
                ],
                shell: "/bin/bash".to_string(),
                sudo: true,
            }],
            groups: vec![GroupEntry {
                name: "autologin".to_string(),
                members: vec!["rustos".to_string()],
            }],
        },
    );

    // Test minimal profile - for CI/testing with available fixture packages
    profiles.insert(
        "test-minimal".to_string(),
        PackageProfile {
            name: "test-minimal".to_string(),
            description: "Minimal test profile with available fixture packages".to_string(),
            packages: vec![
                "base-files".to_string(),
                "base-system".to_string(),
                "bash".to_string(),
                "coreutils".to_string(),
                "runit".to_string(),
                "runit-void".to_string(),
                "xbps".to_string(),
                "busybox".to_string(),
                "linux-firmware".to_string(),
                "grub".to_string(),
                "efibootmgr".to_string(),
            ],
            exclude_packages: vec![],
            services: vec!["dhcpcd".to_string(), "udevd".to_string()],
            overlays: vec![],
            users: vec![],
            groups: vec![],
        },
    );

    profiles
}
