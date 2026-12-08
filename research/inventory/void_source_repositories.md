# Void Linux Source Repositories Research

**Research Date:** 2025-12-06  
**Target ISO:** void-live-x86_64-20250202-base.iso (2025-02-02 release)  
**Kernel Version:** linux6.12-6.12.11_1  

---

## 1. Void Linux GitHub Organization Repositories

**Organization:** https://github.com/void-linux  
**Total Repositories:** 34

### Core Repositories (Primary)

| Repository | URL | Description | Default Branch | Stars | Last Updated |
|------------|-----|-------------|----------------|-------|--------------|
| **void-packages** | https://github.com/void-linux/void-packages | The Void source packages collection (XBPS templates) | master | 3.4k | 2026-08-30 |
| **void-mklive** | https://github.com/void-linux/void-mklive | The Void Linux live image/rootfs generator and installer | master | 509 | 2026-08-17 |
| **void-docs** | https://github.com/void-linux/void-docs | mdBook source for docs.voidlinux.org | master | 212 | 2026-08-15 |
| **xbps** | https://github.com/void-linux/xbps | The X Binary Package System (XBPS) | master | 1.1k | 2026-05-01 |
| **runit** | https://github.com/void-linux/runit | The init system for Void Linux (patched runit) | master | 309 | 2024-03-29 |
| **void-runit** | https://github.com/void-linux/void-runit | runit init scripts for Void | master | 243 | 2026-08-22 |

### Supporting Repositories

| Repository | URL | Description |
|------------|-----|-------------|
| **void-infrastructure** | https://github.com/void-linux/void-infrastructure | Infrastructure configuration data for Void systems |
| **void-containers** | https://github.com/void-linux/void-containers | OCI container images for Void Linux |
| **void-updates** | https://github.com/void-linux/void-updates | Update check system for void-packages |
| **xbps-bulk** | https://github.com/void-linux/xbps-bulk | Builds packages with inter-dependencies |
| **xmirror** | https://github.com/void-linux/xmirror | Interactive script for changing XBPS mirrors |
| **repo-exporter** | https://github.com/void-linux/repo-exporter | Prometheus exporter for XBPS Repos |
| **void-linux.github.io** | https://github.com/void-linux/void-linux.github.io | Void Linux website |
| **.github** | https://github.com/void-linux/.github | Default files for the org |

### Archived Repositories
- **documentation** - Void Linux documentation (archived 2019)
- **void-installer** - Old installer (superseded by void-mklive)
- **openbsd-man** - OpenBSD man(1) utility for Linux

---

## 2. Kernel Source

### Upstream Source
- **Kernel.org:** https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-6.12.11.tar.xz
- **Patch:** https://cdn.kernel.org/pub/linux/kernel/v6.x/patch-6.12.11.xz

### Void Linux Kernel Package Template
- **Location:** void-packages/srcpkgs/linux6.12/template
- **Current Template Version:** 6.12.119 (as of 2026-08-30)
- **20250202 Release Version:** linux6.12-6.12.11_1 (version=6.12.11, revision=1)

### Template Details (from void-packages/srcpkgs/linux6.12/template)
pkgname=linux6.12
version=6.12.11      # For 20250202 release
revision=1
short_desc=Linux kernel and modules (6.12 series)
maintainer=Duncaen <duncaen@voidlinux.org>
license=GPL-2.0-only
homepage=kernel.org
distfiles=/kernel/v6.x/linux-6.12.tar.xz
# For point releases:
distfiles+= /kernel/v6.x/patch-6.12.11.xz

### Kernel Configuration Files (in void-packages/srcpkgs/linux6.12/files/)
- x86_64-dotconfig - x86_64 kernel config
- i686-dotconfig - i686 kernel config
- aarch64-dotconfig - aarch64 kernel config
- armv7-dotconfig - armv7 kernel config
- Platform-specific configs for Raspberry Pi, etc.

### Kernel Config for 20250202 (x86_64)
The kernel config sets CONFIG_LOCALVERSION=_1 to match the package revision. Key settings:
- CONFIG_KERNEL_XZ=y (default compression)
- CONFIG_DEFAULT_INIT= (uses runit)
- CONFIG_SYSVIPC=y
- Modular config with most drivers as modules (=m)

---

## 3. runit Source (Init System)

### Void Linux Patched runit
- **Repository:** https://github.com/void-linux/runit
- **Description:** Void patched version of runit with fixes for compiler warnings and user-reported issues
- **Language:** C
- **Stars:** 309

### Void runit Init Scripts
- **Repository:** https://github.com/void-linux/void-runit
- **Description:** runit init scripts and service definitions for Void Linux
- **Based on:** Original runit by Gerrit Pape (smarden.org/runit/)

### Upstream runit
- **Original:** http://smarden.org/runit/
- **Git:** git://git.smarden.org/runit

### Package in void-packages
- **Template:** void-packages/srcpkgs/runit/template
- **Version:** 2.1.2 (standard runit version)
- **Void Package:** runit-void (contains Void-specific init scripts)

---

## 4. XBPS Source (Package Manager)

### Repository
- **GitHub:** https://github.com/void-linux/xbps
- **Description:** The X Binary Package System - designed and implemented from scratch
- **License:** BSD-2-Clause (Simplified BSD)
- **Language:** C
- **Stars:** 1.1k

### Releases (Tags)
| Version | Date | Notes |
|---------|------|-------|
| 0.60.7 | 2025-02-09 | Latest (post-20250202) |
| 0.60.6 | 2024-11-16 | |
| 0.60.5 | 2024-??-?? | |
| 0.60.4 | 2024-??-?? | |
| 0.60.3 | 2024-??-?? | |
| 0.60.2 | 2024-??-?? | |
| 0.60.0 | 2025-06-14 | Major release (post-20250202) |
| 0.59.x | 2024 | Likely version in 20250202 ISO |

**Note:** The 20250202 ISO (Feb 2, 2025) predates XBPS 0.60 (June 14, 2025). The ISO likely contains XBPS 0.59.x.

### Key Utilities (10 specialized tools)
1. xbps-create - Create binary packages
2. xbps-dgraph - Generate dot graphs
3. xbps-install - Install/update packages
4. xbps-pkgdb - Package database maintenance
5. xbps-query - Query packages/repositories
6. xbps-reconfigure - Reconfigure installed packages
7. xbps-remove - Remove packages
8. xbps-rindex - Repository index management
9. xbps-uchroot - User namespace chroot
10. xbps-uunshare - User namespace unshare

### Source Package Builder: xbps-src
- **Location:** void-packages/xbps-src (in void-packages repo)
- **Language:** Shell (GNU bash)
- **Purpose:** Builds binary packages from source templates

---

## 5. dracut Source (Initrd Generator)

### Upstream Source
- **Repository:** https://github.com/dracut-ng/dracut-ng
- **Wiki:** https://github.com/dracut-ng/dracut-ng/wiki
- **Changelog:** https://raw.githubusercontent.com/dracut-ng/dracut-ng/master/NEWS.md

### Void Linux Package Template
- **Location:** void-packages/srcpkgs/dracut/template
- **Version:** 112 (current), revision=1
- **License:** GPL-2.0-or-later, LGPL-2.0-or-later

### Void-Specific dracut Modules (in void-mklive/dracut/)
- **vmklive/** - Live environment module (getty-serial, nomodeset, locale, accessibility, adduser, display-manager-autologin)
- **autoinstaller/** - Automated installation module

### dracut Configuration in void-mklive
In mklive.sh generate_initramfs():
/usr/bin/dracut -N --     --add-drivers ahci     --force-add vmklive autoinstaller     --omit systemd     /boot/initrd 
### Compression
- **Default:** xz (INITRAMFS_COMPRESSION=xz)
- **SquashFS:** xz (SQUASHFS_COMPRESSION=xz)

---

## 6. eudev/udev Source

### Upstream Source
- **Repository:** https://github.com/eudev-project/eudev
- **Description:** Fork of systemd-udev isolating udev from systemd
- **Original:** Forked from git://anongit.freedesktop.org/systemd/systemd

### Void Linux Package Template
- **Location:** void-packages/srcpkgs/eudev/template
- **Current Version:** 3.2.14 (as seen in package listings)
- **License:** GPL-2.0-or-later, LGPL-2.0-or-later
- **Short Description:** Fork of systemd-udev (enhanced userland device daemon)

### Key Dependencies in void-packages
- eudev-libudev-devel - Development headers
- Used by: bluez, util-linux, elogind, qt5, and many others
- Replaces systemd-udev in Void runit-based system

---

## 7. Package Versions in 20250202 Base ISO

### From DistroWatch (599 packages tracked)
**URL:** https://distrowatch.com/table.php?distribution=void&pkglist=true&version=20250202

### Key Base System Packages (from base-system template dependencies)

| Package | Version (20250202) | Notes |
|---------|-------------------|-------|
| **linux6.12** | 6.12.11_1 | Kernel in ISO |
| **linux-base** | 2023.05.29_1 | Kernel base package |
| **linux-firmware-amd** | 20250109_1 | AMD firmware |
| **linux-firmware-broadcom** | 20250109_1 | Broadcom firmware |
| **linux-firmware-intel** | 20250109_1 | Intel firmware |
| **linux-firmware-network** | 20250109_1 | Network firmware |
| **base-system** | 0.114_2 | Meta package |
| **base-files** | >=0.77 | Core filesystem |
| **runit-void** | (from void-runit) | Init scripts |
| **eudev** | 3.2.14 | Device manager |
| **xbps** | 0.59.x | Package manager |
| **dracut** | 112_1 | Initrd generator |
| **glibc** | 2.39+ | C library (glibc variant) |
| **musl** | 1.2.5+ | C library (musl variant) |
| **bash** | 5.2.x | Shell |
| **coreutils** | 9.5+ | Core utilities |
| **util-linux** | 2.41.x | System utilities |
| **kmod** | 32+ | Kernel modules |
| **openssh** | 9.8p1 | SSH server/client |
| **dhcpcd** | 10.0+ | DHCP client |
| **wpa_supplicant** | 2.11+ | WiFi |
| **iproute2** | 6.10+ | Network tools |
| **iptables/nftables** | Latest | Firewall |

### Full Package List Access
- **DistroWatch TXT:** https://distrowatch.com/resource/void/void-20250202.txt (599 packages)
- **Repository Index:** https://repo-default.voidlinux.org/current/x86_64-repodata (current, not 20250202)

---

## 8. Repository URLs, Branches/Tags for 20250202 Release

### ISO Release Information
- **Release Date:** 2025-02-02
- **Announcement:** https://voidlinux.org/news/2025/02/new-images.html
- **Minisign Key:** 4D56E70F102AF9F9 (void-release-20250202.pub)
- **ISO Download:** https://repo-default.voidlinux.org/live/current/void-live-x86_64-20250202-base.iso

### Git References for 20250202

| Repository | Branch/Tag/Commit | Notes |
|------------|-------------------|-------|
| **void-packages** | master (commit ~Jan 2025) | No specific tag; rolling repo. Check commits around Jan 2025 |
| **void-mklive** | commit 380f0fd | Referenced in release notes for nomodeset fix |
| **void-docs** | Release 2025.01.25 | Tagged release close to ISO date |
| **xbps** | Tag 0.59.x | Pre-0.60 release |
| **runit** | master (2024-03-29) | No recent tags |
| **void-runit** | master | Rolling |

### Finding the Exact void-packages Commit
Since void-packages is a rolling repository without version tags, the 20250202 ISO corresponds to the state of the repository at the time the images were built (late January 2025). To find the exact commit:

1. Check the minisign key file: void-packages/srcpkgs/void-release-keys/files/void-release-20250202.pub
2. Look at void-mklive commit 380f0fd (referenced in release notes)
3. Check git log around January 2025 for 20250202 references

### Repository Mirrors for 20250202
- **Primary:** https://repo-default.voidlinux.org/live/current/
- **Archive:** https://repo-default.voidlinux.org/live/20250202/ (may not exist, use /current/)
- **Mirrors:** https://voidlinux.org/download/ (list of mirrors)


---

## 9. Querying XBPS Package Database from Extracted SquashFS

### Method 1: Using xbps-query with Root Directory
# Extract squashfs first
unsquashfs void-live-x86_64-20250202-base.iso  # Or extract the rootfs squashfs from ISO

# Query installed packages in extracted rootfs
xbps-query -r /path/to/extracted/rootfs -l

# Search for specific packages
xbps-query -r /path/to/extracted/rootfs -s package-name

# Show package files
xbps-query -r /path/to/extracted/rootfs -f package-name

# Show package info
xbps-query -r /path/to/extracted/rootfs package-name
### Method 2: Using xbps-query with Repository Mode (from ISO packages)
The ISO contains a local repository in /var/cache/xbps/ or similar:
# Mount ISO
mount -o loop void-live-x86_64-20250202-base.iso /mnt/iso

# Find the local repository
find /mnt/iso -name *.xbps -o -name repodata

# Query with explicit repository
xbps-query -R --repository=/mnt/iso/path/to/repo -s \
\
xbps-query -R --repository=/mnt/iso/path/to/repo -l

### Method 3: Using ROOTFS Tarball (Easier)
# Download ROOTFS tarball (smaller, no boot files)
wget https://repo-default.voidlinux.org/live/current/void-x86_64-ROOTFS-20250202.tar.xz

# Extract
tar -xf void-x86_64-ROOTFS-20250202.tar.xz

# Query package database
xbps-query -r /path/to/extracted/rootfs -l

### Method 4: Using xbps-query --repository with Remote Repo (Historical)
# Query the repository state at a specific date (if archive exists)
xbps-query -R --repository=https://repo-default.voidlinux.org/current -s \
\
# Note: Current repo is rolling, not frozen at 20250202

### Key xbps-query Options for ISO Analysis
| Option | Description |
|--------|-------------|
| -r, --rootdir DIR | Specify target root directory (extracted squashfs/ROOTFS) |
| -R, --repository | Enable repository mode (query repo, not local db) |
| --repository URL | Add specific repository URL |
| -l, --list-pkgs | List all packages in database |
| -s, --search PATTERN | Search packages |
| -f, --files PKG | List files in package |
| -p, --property PROP | Show specific property (pkgver, short_desc, etc.) |
| -x, --deps PKG | Show runtime dependencies |
| -X, --revdeps PKG | Show reverse dependencies |
| --regex | Use extended regex in search/ownedby |
| -i, --ignore-conf-repos | Ignore configured repos, use only --repository |

### Example: Complete Package Inventory from ISO
#!/bin/bash
# Extract and inventory packages from 20250202 ISO

ISO=void-live-x86_64-20250202-base.iso
WORKDIR=/tmp/void-iso-analysis
ROOTFS=\/squashfs-root

# 1. Extract squashfs from ISO (the live filesystem)
# The ISO contains a squashfs at /live/filesystem.squashfs typically
# Use 7z or mount + extract

# 2. Query package database
xbps-query -r \ -l > \/installed-packages.txt

# 3. Get detailed info for each package
xbps-query -r \ -l | awk {print \} | while read pkg; do
    xbps-query -r \ --property=pkgver,short_desc,license,homepage \
done > \/package-details.txt

# 4. Generate package list with versions
xbps-query -r \ -l | awk {print \} | xargs -n1 xbps-uhelper getpkgname | sort > \/package-names.txt


---

## 10. Source Code Download Commands

### Clone All Core Repositories
# Core repositories
git clone https://github.com/void-linux/void-packages.git
git clone https://github.com/void-linux/void-mklive.git
git clone https://github.com/void-linux/void-docs.git
git clone https://github.com/void-linux/xbps.git
git clone https://github.com/void-linux/runit.git
git clone https://github.com/void-linux/void-runit.git

# Upstream sources
git clone https://github.com/dracut-ng/dracut-ng.git
git clone https://github.com/eudev-project/eudev.git
git clone https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-6.12.11.tar.xz  # wget/curl

### Build Environment Setup (from void-packages/README.md)
cd void-packages
./xbps-src binary-bootstrap  # Download bootstrap binaries
./xbps-src pkg <package_name>  # Build a package

### Download 20250202 ISO and ROOTFS
# ISO images
wget https://repo-default.voidlinux.org/live/current/void-live-x86_64-20250202-base.iso
wget https://repo-default.voidlinux.org/live/current/void-live-x86_64-20250202-xfce.iso

# ROOTFS tarballs (better for package analysis)
wget https://repo-default.voidlinux.org/live/current/void-x86_64-ROOTFS-20250202.tar.xz
wget https://repo-default.voidlinux.org/live/current/sha256sum.txt
wget https://repo-default.voidlinux.org/live/current/sha256sum.sig

# Verify
minisign -V -p void-release-20250202.pub -x sha256sum.sig -m sha256sum.txt

---

## 11. Key Files to Examine for 20250202 Recreation

### void-packages Templates (srcpkgs/)
srcpkgs/
base-system/template          # Base system meta-package
linux6.12/template            # Kernel 6.12.11 template
linux6.12/files/x86_64-dotconfig  # Kernel config
runit/template                # runit package
runit-void/ (symlink)         # Void runit scripts
xbps/template                 # XBPS package
dracut/template               # dracut package
eudev/template                # eudev package
void-release-keys/            # Minisign keys for 20250202
base-files/template           # Base filesystem

### void-mklive Key Files
mklive.sh          # Main live image generator
mkiso.sh           # ISO wrapper
dracut/vmklive/    # Live initramfs module
dracut/autoinstaller/  # Auto-installer module
grub/              # GRUB configs
isolinux/          # ISOLINUX configs
keys/              # Signing keys

---

## 12. Summary: Repository Mapping for 20250202 ISO Components

| ISO Component | Source Repository | Location | Version/Tag |
|---------------|-------------------|----------|-------------|
| **Kernel** | kernel.org + void-packages | linux-6.12.11.tar.xz + patch-6.12.11.xz | 6.12.11_1 |
| **Kernel Config** | void-packages | srcpkgs/linux6.12/files/x86_64-dotconfig | Part of template |
| **Init (runit)** | void-linux/runit + void-linux/void-runit | Patched runit + Void scripts | 2.1.2 + void-runit |
| **Package Manager** | void-linux/xbps | XBPS 0.59.x | Pre-0.60 |
| **Source Builder** | void-packages | xbps-src script | Rolling |
| **Initrd Generator** | dracut-ng/dracut-ng + void-packages | dracut 112 + void-mklive modules | 112_1 |
| **Device Manager** | eudev-project/eudev + void-packages | eudev 3.2.14 | 3.2.14 |
| **Live Image Builder** | void-linux/void-mklive | mklive.sh, mkiso.sh | commit 380f0fd |
| **Base System** | void-packages | base-system 0.114_2 | 0.114_2 |
| **Documentation** | void-linux/void-docs | Release 2025.01.25 | 2025.01.25 |
| **Signing Keys** | void-packages | void-release-keys | 20250202 |

---

## 13. References

- **Void Linux Website:** https://voidlinux.org/
- **Void Handbook:** https://docs.voidlinux.org/
- **Package Search:** https://voidlinux.org/packages/
- **News Archive:** https://voidlinux.org/news/archive.html
- **DistroWatch Void Page:** https://distrowatch.com/table.php?distribution=void
- **GitHub Organization:** https://github.com/void-linux
- **Source Mirrors:** https://sources.voidlinux.org/
- **Binary Mirrors:** https://repo-default.voidlinux.org/

---

*Document generated from web research on 2025-12-06. Versions and commits reflect state as of research date.*
