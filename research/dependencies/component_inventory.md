# Void Linux Component Inventory

*Generated from ISO structure analysis and known Void Linux architecture*
*Date: 2026-12-06*
*Status: Preliminary - will be refined after squashfs extraction*

---

## 1. Boot Components (ISO Structure)

### 1.1 Kernel
| Component | Path (ISO) | Purpose |
|-----------|------------|---------|
| vmlinuz | /boot/vmlinuz or /isolinux/vmlinuz | Linux kernel binary (compressed) |
| initrd.img | /boot/initrd.img or /isolinux/initrd.img | Initial ramdisk (cpio.gz) |

### 1.2 Bootloader
| Component | Path (ISO) | Purpose |
|-----------|------------|---------|
| isolinux.bin | /isolinux/isolinux.bin | BIOS bootloader (ISOLINUX) |
| ldlinux.c32 | /isolinux/ldlinux.c32 | COM32 module loader |
| vesamenu.c32 | /isolinux/vesamenu.c32 | Graphical menu module |
| menu.c32 | /isolinux/menu.c32 | Text menu module |
| libcom32.c32 | /isolinux/libcom32.c32 | COM32 library |
| libutil.c32 | /isolinux/libutil.c32 | Utility library |
| isolinux.cfg | /isolinux/isolinux.cfg | Boot configuration |
| grub.cfg | /boot/grub/grub.cfg | GRUB2 config (UEFI) |
| grubx64.efi | /EFI/BOOT/grubx64.efi | UEFI bootloader |

### 1.3 SquashFS Root Filesystem
| Component | Path (ISO) | Purpose |
|-----------|------------|---------|
| rootfs.squashfs | /live/rootfs.squashfs or /void-live/rootfs.squashfs | Compressed read-only rootfs |

---

## 2. Userspace Components (Expected in SquashFS)

### 2.1 Init System: runit
| Binary | Path | Purpose | Dependencies |
|--------|------|---------|--------------|
| runsvdir | /sbin/runsvdir | Service directory supervisor (PID 1) | libc |
| runsv | /sbin/runsv | Individual service supervisor | libc |
| sv | /usr/bin/sv | Service control CLI | libc |
| chpst | /usr/bin/chpst | Process state changer (uid/gid/env) | libc |
| utmpset | /usr/bin/utmpset | utmp/wtmp login records | libc |
| runit-init | /sbin/runit-init | Init entry point (symlink to runsvdir) | libc |

**Service Directory Structure:**
`
/etc/runit/          # System service definitions
/etc/runit/runsvdir/ # Active service symlinks (current runlevel)
/var/service/        # Symlink to /etc/runit/runsvdir/default
`

### 2.2 Package Manager: XBPS
| Binary | Path | Purpose | Key Dependencies |
|--------|------|---------|------------------|
| xbps-install | /usr/bin/xbps-install | Install/upgrade packages | glibc, libarchive, libcurl, openssl, libfetch |
| xbps-query | /usr/bin/xbps-query | Query package database | glibc, libarchive |
| xbps-remove | /usr/bin/xbps-remove | Remove packages | glibc, libarchive |
| xbps-reconfigure | /usr/bin/xbps-reconfigure | Reconfigure installed packages | glibc |
| xbps-pkgdb | /usr/bin/xbps-pkgdb | Package database maintenance | glibc, libarchive |
| xbps-rindex | /usr/bin/xbps-rindex | Repository index management | glibc, libarchive, openssl |
| xbps-uhelper | /usr/bin/xbps-uhelper | User helper utilities | glibc |
| xbps-uchroot | /usr/bin/xbps-uchroot | Unprivileged chroot helper | glibc, libcap |

**XBPS Libraries:**
- libxbps.so - Core XBPS library
- libarchive.so - Archive handling
- libcurl.so - HTTP/FTP downloads
- libssl.so / libcrypto.so - TLS/crypto (OpenSSL)
- libfetch.so - URL fetching (BSD fetch)
- libz.so - Compression
- liblzma.so - LZMA compression
- libbz2.so - Bzip2 compression

### 2.3 Device Management: eudev
| Binary | Path | Purpose | Dependencies |
|--------|------|---------|--------------|
| udevd | /sbin/udevd | Device event daemon | glibc, libkmod, libudev |
| udevadm | /usr/bin/udevadm | udev control/monitor | glibc, libudev |
| systemd-udevd | /sbin/systemd-udevd | Compat symlink to udevd | - |
| libudev.so | /usr/lib/libudev.so | udev client library | glibc |

**eudev Dependencies:**
- libkmod.so - Kernel module handling
- libblkid.so - Block device identification
- libc.so - glibc

### 2.4 Network Stack
| Component | Binary | Path | Purpose | Dependencies |
|-----------|--------|------|---------|--------------|
| DHCP Client | dhcpcd | /sbin/dhcpcd | DHCPv4/v6 client | glibc, libudev |
| iproute2 | ip | /usr/bin/ip | Network configuration | glibc, libmnl, libelf |
|  | ss | /usr/bin/ss | Socket statistics | glibc, libmnl |
|  | tc | /usr/bin/tc | Traffic control | glibc, libmnl |
| Firewall | iptables | /usr/sbin/iptables | IPv4 firewall (legacy) | glibc, libxtables, libip4tc |
|  | iptables-nft | /usr/sbin/iptables-nft | iptables over nftables | glibc, libnftables |
|  | nft | /usr/sbin/nft | nftables CLI | glibc, libnftables, libmnl |
|  | nftables | /usr/sbin/nftables | nftables daemon | glibc, libnftables |
| Resolution | resolvconf | /usr/sbin/resolvconf | DNS resolver config | glibc |
| Wireless | wpa_supplicant | /usr/sbin/wpa_supplicant | WiFi/WPA | glibc, libssl, libcrypto, libnl |
|  | iw | /usr/sbin/iw | Wireless configuration | glibc, libnl |

### 2.5 Shells
| Shell | Path | Role | Dependencies |
|-------|------|------|--------------|
| dash | /bin/dash | POSIX /bin/sh (fast, minimal) | glibc |
| bash | /usr/bin/bash | Interactive login shell | glibc, readline, ncurses |
| sh | /bin/sh | Symlink to dash | - |

### 2.6 Core Utilities
| Implementation | Status | Key Binaries |
|----------------|--------|--------------|
| GNU coreutils | Primary | ls, cp, mv, rm, mkdir, rmdir, cat, echo, printf, date, test, [, true, false, basename, dirname, readlink, stat, du, df, head, tail, wc, sort, uniq, cut, tr, sed, awk (gawk), grep, find, xargs |
| busybox | Minimal/fallback | Symlinks for rescue: sh, ls, cp, mv, etc. |
| util-linux | System utils | mount, umount, blkid, lsblk, fdisk, mkfs, fsck, dmesg, kill, ps, top, logger, hwclock, losetup, swapon, swapoff |

**Core Utilities Dependencies:**
- glibc - All binaries
- libacl - ACL support (cp, mv, ls)
- libattr - Extended attributes
- libcap - Capabilities
- libselinux - SELinux (if enabled)
- ncurses - Terminal handling (top, etc.)
- readline - Line editing (bash)

### 2.7 C Library: glibc
| Component | Version (Expected) | Path | Notes |
|-----------|-------------------|------|-------|
| libc.so.6 | 2.38+ (Void current) | /usr/lib/libc.so.6 | Core C library |
| libm.so.6 | Same | /usr/lib/libm.so.6 | Math library |
| libpthread.so.0 | Same | /usr/lib/libpthread.so.0 | POSIX threads |
| libdl.so.2 | Same | /usr/lib/libdl.so.2 | Dynamic linking |
| librt.so.1 | Same | /usr/lib/librt.so.1 | Real-time extensions |
| libresolv.so.2 | Same | /usr/lib/libresolv.so.2 | DNS resolution |
| libnsl.so.1 | Same | /usr/lib/libnsl.so.1 | Network services (legacy) |
| libnss_*.so | Same | /usr/lib/libnss_*.so | Name service switch modules |
| ld-linux-x86-64.so.2 | Same | /usr/lib/ld-linux-x86-64.so.2 | Dynamic linker |

### 2.8 Service Definitions (runit services)
**Expected core services in /etc/runit/sv/:**

| Service | Description | Dependencies |
|---------|-------------|--------------|
| udevd | Device manager | kernel, eudev |
| dhcpcd | Network configuration | udevd, kernel |
| sshd | SSH daemon | network, openssl, libc |
| agetty / getty | Virtual terminals | libc, ncurses |
| syslogd | System logging | libc |
| cron | Scheduled tasks | libc |
| dbus | Message bus | libc, libdbus |
| polkitd | Authorization | libc, libpolkit |
| elogind | Login management | libc, libudev, dbus |
| NetworkManager | Network management (optional) | dbus, udevd, libc |

---

## 3. Filesystem Hierarchy (Expected)

`
/                     # Root (squashfs)
|-- bin/              # Essential binaries (dash, coreutils)
|-- sbin/             # System binaries (runsvdir, udevd, dhcpcd)
|-- usr/
|   |-- bin/          # User binaries (xbps-*, bash, ip, ss, etc.)
|   |-- sbin/         # System binaries (iptables, nft, etc.)
|   |-- lib/          # Libraries (glibc, libxbps, libudev, etc.)
|   |-- libexec/      # Internal executables
|   |-- include/      # Headers
|   |-- share/        # Architecture-independent data
|   \-- src/          # Source (if present)
|-- etc/
|   |-- runit/        # Service definitions
|   |-- xbps.d/       # XBPS configuration
|   |-- dhcpcd.conf   # DHCP client config
|   |-- resolv.conf   # DNS (symlink to /run/resolv.conf)
|   \-- ...
|-- var/
|   |-- service/      # Active services (symlink to /etc/runit/runsvdir/default)
|   |-- lib/xbps/     # XBPS package database
|   |-- cache/xbps/   # XBPS package cache
|   |-- log/          # Logs
|   \-- run/          # Runtime data (tmpfs)
|-- run/              # Runtime (tmpfs, symlink to /var/run)
|-- tmp/              # Temporary (tmpfs)
|-- dev/              # Device nodes (devtmpfs)
|-- proc/             # Process info (procfs)
|-- sys/              # Kernel sysfs
\-- lib/              # Symlink to usr/lib (merged-usr)
`

---

## 4. Version Assumptions (from Void Linux Rolling, Dec 2026)

| Component | Expected Version |
|-----------|------------------|
| Linux Kernel | 6.11+ |
| glibc | 2.39+ |
| runit | 2.1.2+ |
| XBPS | 0.59+ |
| eudev | 3.2.14+ |
| dhcpcd | 10.0+ |
| iproute2 | 6.11+ |
| iptables/nftables | 1.8.11+ / 1.1.1+ |
| bash | 5.2+ |
| dash | 0.5.12+ |
| coreutils | 9.5+ |
| util-linux | 2.40+ |
| busybox | 1.36+ |
| openssl | 3.3+ |
| libarchive | 3.7+ |
| libcurl | 8.9+ |

---

## 5. Extraction Priority

Once squashfs is available, extract in this order:

1. /sbin/runsvdir + /sbin/runsv + /usr/bin/sv - Verify init system
2. /usr/bin/xbps-install + libxbps.so - Verify package manager
3. /sbin/udevd + /usr/bin/udevadm - Verify device management
4. /sbin/dhcpcd + /usr/bin/ip - Verify network stack
5. /bin/dash + /usr/bin/bash - Verify shells
6. /usr/lib/libc.so.6 - Verify glibc version
7. /etc/runit/sv/* - Enumerate services

---

*End of Component Inventory*
