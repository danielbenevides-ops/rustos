# Void Linux 20250202-base Filesystem Structure

## Overview
- **ISO**: void-live-x86_64-20250202-base.iso (1.0 GB)
- **Kernel**: 6.12.11_1
- **Bootloader**: GRUB2 (UEFI) + ISOLINUX (BIOS)
- **Init System**: runit
- **Package Manager**: XBPS
- **Root FS**: SquashFS (877 MB) → ext3fs.img (3.2 GB uncompressed)

## Filesystem Hierarchy (from ext3fs.img)

### Root Directories
```
/bin          -> symlink to /usr/bin
/sbin         -> symlink to /usr/sbin
/lib          -> symlink to /usr/lib
/lib32        -> symlink to /usr/lib32
/lib64        -> symlink to /usr/lib64
/usr          (main hierarchy)
/etc          (configuration)
/var          (variable data)
/run          (runtime data)
/tmp          (temporary)
/home         (user homes)
/root         (root home)
/boot         (empty - kernel on ISO)
/dev          (device nodes - populated at runtime)
/proc         (procfs - populated at runtime)
/sys          (sysfs - populated at runtime)
/mnt          (mount points)
/media        (removable media)
/opt          (optional packages)
/lost+found   (fsck recovery)
```

### /usr Structure
```
/usr/bin      (user binaries)
/usr/sbin     (system binaries)
/usr/lib      (libraries, 64-bit)
/usr/lib32    (32-bit libraries)
/usr/lib64    -> symlink to /usr/lib
/usr/include  (C headers)
/usr/share    (architecture-independent data)
/usr/src      (kernel sources - if installed)
/usr/local    (local installations)
```

### Key Configuration (/etc)

#### System Configuration
- `/etc/os-release` - OS identification
- `/etc/issue` - Pre-login message
- `/etc/hostname` - System hostname
- `/etc/locale.conf` - Locale settings
- `/etc/vconsole.conf` - Console keymap/font
- `/etc/shells` - Valid login shells
- `/etc/fstab` - Filesystem table
- `/etc/crypttab` - Encrypted partitions
- `/etc/rc.conf` - Void rc configuration
- `/etc/rc.local` - Local boot script
- `/etc/rc.shutdown` - Shutdown script

#### User/Group Management
- `/etc/passwd` / `/etc/passwd-` - User accounts
- `/etc/group` / `/etc/group-` - Groups
- `/etc/shadow` / `/etc/shadow-` - Password hashes
- `/etc/gshadow` / `/etc/gshadow-` - Group passwords
- `/etc/subuid` / `/etc/subgid` - Subordinate UID/GID ranges
- `/etc/login.defs` - Login defaults
- `/etc/securetty` - Secure TTYs
- `/etc/pam.d/` - PAM configuration
- `/etc/security/` - Security limits

#### Network
- `/etc/hosts` - Hostname resolution
- `/etc/resolv.conf` - DNS resolver (symlink to /run)
- `/etc/nsswitch.conf` - Name service switch
- `/etc/host.conf` - Host lookup
- `/etc/hostname` - Hostname
- `/etc/dhcpcd.conf` - DHCP client config
- `/etc/wpa_supplicant/` - WiFi config

#### Service Management (runit)
- `/etc/runit/` - runit configuration
- `/etc/sv/` - Service definitions (27 services in base)
- `/etc/sv/*/run` - Service start script
- `/etc/sv/*/finish` - Service stop script (optional)
- `/etc/sv/*/conf` - Service configuration (optional)
- `/etc/sv/*/log/run` - Logger script

#### Boot/Kernel
- `/etc/kernel.d/` - Kernel hooks
- `/etc/grub.d/` - GRUB scripts
- `/etc/default/grub` - GRUB defaults
- `/etc/modules-load.d/` - Modules to load at boot
- `/etc/modprobe.d/` - Module parameters
- `/etc/depmod.d/` - Depmod configuration
- `/etc/dracut.conf` / `/etc/dracut.conf.d/` - Initramfs generation

#### Package Manager (XBPS)
- `/etc/xbps.d/` - Repository configuration
- `/var/db/xbps/` - Package database (populated at runtime)

#### Device Management
- `/etc/udev/` - udev rules
- `/etc/modprobe.d/` - Module blacklisting/parameters

#### Security
- `/etc/sudoers` / `/etc/sudoers.d/` - Sudo configuration
- `/etc/ssh/` - SSH server config
- `/etc/ssl/` - CA certificates, OpenSSL config
- `/etc/ca-certificates/` - CA certificate management
- `/etc/pkcs11/` - PKCS#11 modules

#### Hardware/Power
- `/etc/acpi/` - ACPI events
- `/etc/chrony.conf` - NTP client
- `/etc/zzz.d/` - Sleep/resume hooks

### Service Definitions (/etc/sv/)

**Base Services (27):**
1. `agetty-console` - Console getty
2. `agetty-generic` - Generic getty template
3. `agetty-hvc0` - Hypervisor console
4. `agetty-hvsi0` - HVSI console
5. `agetty-serial` - Serial console
6. `agetty-tty1` through `agetty-tty6` - Virtual consoles
7. `agetty-ttyAMA0` - ARM UART
8. `agetty-ttyS0` - Serial port
9. `agetty-ttyUSB0` - USB serial
10. `alsa` - ALSA sound state
11. `acpid` - ACPI daemon
12. `brltty` - Braille display
13. `chronyd` - NTP daemon
14. `dhcpcd` - DHCP client
15. `dhcpcd-eth0` - DHCP for eth0
16. `dmeventd` - Device-mapper events
17. `espeakup` - Speech synthesis
18. `iptables` - IPv4 firewall
19. `ip6tables` - IPv6 firewall
20. `mdadm` - RAID monitoring
21. `ntpd` - NTP daemon (alternative)
22. `sshd` - SSH server
23. `sulogin` - Single user login
24. `udevd` - Device manager
25. `uuidd` - UUID daemon
26. `wpa_supplicant` - WiFi management

### Key Binaries (expected in /usr/bin, /usr/sbin)

#### Init/Service Management
- `runsvdir` - Service directory supervisor (PID 1)
- `runsv` - Service supervisor
- `sv` - Service control
- `chpst` - Process state changer
- `utmpset` - UTMP management

#### Package Management (XBPS)
- `xbps-install` - Install packages
- `xbps-query` - Query packages
- `xbps-remove` - Remove packages
- `xbps-reconfigure` - Reconfigure packages
- `xbps-pkgdb` - Package database tools
- `xbps-rindex` - Repository index
- `xbps-uhelper` - User helpers
- `xbps-uchroot` - Chroot helper

#### System Tools
- `udevd` / `udevadm` - Device management
- `dhcpcd` - DHCP client
- `ip` / `ss` / `tc` - Network (iproute2)
- `iptables` / `nft` - Firewall
- `mount` / `umount` / `blkid` / `lsblk` - Storage
- `systemctl` - NOT PRESENT (no systemd)
- `dmesg` - Kernel log
- `journalctl` - NOT PRESENT (no systemd-journald)

#### Shell/Scripting
- `bash` - Interactive shell
- `dash` - POSIX shell (/bin/sh)
- `awk` / `sed` / `grep` - Text processing

### Libraries
- `glibc` - GNU C Library (version TBD)
- `libstdc++` - C++ standard library
- `libgcc_s` - GCC support
- `libpthread` - POSIX threads
- `librt` - Real-time extensions
- `libdl` - Dynamic loading
- `libm` - Math library
- `libcrypt` - Cryptography
- `libresolv` - DNS resolution
- `libnsl` - Network services
- `libutil` - Utility functions
- `libz` - Compression
- `liblzma` - XZ compression
- `libarchive` - Archive handling
- `libcurl` - HTTP client
- `libssl` / `libcrypto` - OpenSSL
- `libudev` - udev library
- `libblkid` - Block device ID
- `libuuid` - UUID generation

### Kernel Modules Location
- `/lib/modules/6.12.11_1/` - Kernel modules (populated at runtime from ISO)

## Package Database
- Location: `/var/db/xbps/` (runtime)
- Repository configs: `/etc/xbps.d/*.conf`
- Base packages expected: `base-system`, `base-files`, `base-kernel`, `void-repo-*`

## Boot Process
1. **GRUB/ISOLINUX** loads kernel + initrd
2. **Kernel** mounts initrd, loads modules
3. **initrd** (dracut) finds squashfs, mounts it
4. **OverlayFS** created over squashfs
5. **switch_root** to real root
6. **runit** (PID 1) starts via `/sbin/init`
7. **runsvdir** manages `/etc/runit/runsvdir/default/` (symlink to `/etc/sv`)

## File Counts (from 7z listing)
- **Total files**: 20,273
- **Total folders**: 2,529
- **Uncompressed size**: ~1.7 GB
- **Compressed (squashfs)**: 877 MB
- **ext3fs.img**: 3.2 GB (with journal/free space)

## Next Steps
1. Complete extraction of rootfs
2. Analyze /usr/bin, /usr/sbin for binary inventory
3. Extract XBPS package database
4. List kernel modules
5. Document exact package versions