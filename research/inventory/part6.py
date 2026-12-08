part6 = '''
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
xbps-query -R --repository=https://repo-default.voidlinux.org/current -s \\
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
'''
