# Package Management

## XBPS Overview

**XBPS (X Binary Package System)** is the native package manager of RUSTOS, inherited from Void Linux. It provides fast, reliable package management with atomic transactions and cryptographic verification.

### Key Features

| Feature | Description |
|---------|-------------|
| **Binary Packages** | Pre-compiled `.xbps` packages |
| **Atomic Transactions** | Install/remove/update as single transaction |
| **Rollback** | `xbps-pkgdb -m` for hold/unhold, transaction undo |
| **Signatures** | RSA/ECDSA signed repositories and packages |
| **Dependencies** | Automatic resolution with virtual packages |
| **Alternatives** | `xbps-alternatives` for command selection |
| **Triggers** | Post-install hooks (update-desktop-database, etc.) |

---

## Repository Configuration

### Default Repositories

```bash
# List configured repositories
xbps-query --list-repos

# Output example:
# https://repo.rustos.org/current/x86_64    rustos-main (signed)
# https://repo.rustos.org/current/nonfree   rustos-nonfree (signed)
# https://repo.rustos.org/current/multilib  rustos-multilib (signed)
```

### Repository Structure

```
/etc/xbps.d/
├── 00-repository-main.conf
├── 10-repository-nonfree.conf
├── 20-repository-multilib.conf
└── 99-local-repository.conf
```

**Example repo config (`00-repository-main.conf`):**
```conf
repository=https://repo.rustos.org/current/x86_64
```

### Enable/Disable Repositories

```bash
# Enable nonfree
xbps-install -S void-repo-nonfree

# Enable multilib (32-bit on 64-bit)
xbps-install -S void-repo-multilib void-repo-multilib-nonfree

# Disable a repository
mv /etc/xbps.d/10-repository-nonfree.conf /etc/xbps.d/10-repository-nonfree.conf.disabled

# Add local repository
echo "repository=file:///home/user/local-repo" > /etc/xbps.d/99-local.conf
xbps-install -S
```

---

## Package Operations

### Search & Query

| Command | Description |
|---------|-------------|
| `xbps-query -Rs <pattern>` | Search remote repositories |
| `xbps-query -s <pattern>` | Search installed packages |
| `xbps-query -l` | List all installed packages |
| `xbps-query -l <pkg>` | List files in installed package |
| `xbps-query -x <pkg>` | Show package info (remote) |
| `xbps-query -X <pkg>` | Show package info (installed) |
| `xbps-query -d <pkg>` | Show dependencies |
| `xbps-query -D <pkg>` | Show reverse dependencies |
| `xbps-query -o <pkg>` | Show package origin/repo |
| `xbps-query -p <pkg>` | Show package properties |

### Installation

```bash
# Install package(s)
xbps-install -S package_name
xbps-install -S pkg1 pkg2 pkg3

# Install from specific repo
xbps-install -r https://repo.rustos.org/current/x86_64 package_name

# Install local .xbps file
xbps-install /path/to/package-1.0_1.xbps

# Dry run (show what would be installed)
xbps-install -n package_name

# Force reinstall
xbps-install -f package_name

# Ignore dependencies (not recommended)
xbps-install -I package_name
```

### Removal

```bash
# Remove package (keep config files)
xbps-remove package_name

# Remove package + config files
xbps-remove -O package_name

# Remove orphans (unused dependencies)
xbps-remove -o

# Remove orphans + config files
xbps-remove -Oo

# Dry run
xbps-remove -n package_name
```

### Updates

```bash
# Sync repository data
xbps-install -S

# Update all packages
xbps-install -Su

# Update specific package
xbps-install -u package_name

# Show available updates
xbps-install -un
```

### Package Information

```bash
# Show installed package details
xbps-query -X firefox

# Output:
# firefox-132.0.1_1: Web browser (installed)
# ...
# pkgver: firefox-132.0.1_1
# architecture: x86_64
# size: 123456789
# build_date: 2025-01-15
# maintainer: RUSTOS Team <team@rustos.org>
# license: MPL-2.0
# short_desc: Web browser
# long_desc: Mozilla Firefox web browser
# homepage: https://mozilla.org/firefox
# provides: firefox=132.0.1_1
# run_depends: glibc>=2.38, libgtk-3>=3.24, ...
# build_depends: rust>=1.75, cargo, clang, ...
# conf_files: etc/firefox/pref/distribution.ini
# replaces: firefox-esr
# conflicts: firefox-bin
```

---

## Transaction System

### Atomic Transactions

Every `xbps-install`, `xbps-remove`, `xbps-reconfigure` operation is a **transaction**:

```
Transaction Steps:
1. Calculate dependency graph
2. Download packages (parallel)
3. Verify signatures & checksums
4. Acquire global lock (/var/db/xbps/lock)
5. Run pre-install scripts
6. Unpack packages to staging
7. Run post-install scripts
8. Commit: atomic rename to /var/db/xbps/
9. Run triggers (ldconfig, update-desktop-database, etc.)
10. Release lock
```

### Transaction Rollback

```bash
# Hold package at current version
xbps-pkgdb -m hold package_name

# Unhold
xbps-pkgdb -m unhold package_name

# Mark as auto-installed (orphan candidate)
xbps-pkgdb -m auto package_name

# Mark as manual
xbps-pkgdb -m manual package_name

# Lock repository (prevent updates from repo)
xbps-pkgdb -m repolock repo_name

# Unlock repository
xbps-pkgdb -m repounlock repo_name
```

### Recovery from Failed Transaction

```bash
# If interrupted during install
xbps-install -S && xbps-install -f $(xbps-query -l | awk '{print $2}' | cut -d- -f1)

# Verify package database integrity
xbps-pkgdb -a

# Fix missing files
xbps-pkgdb -f

# Fix dependencies
xbps-pkgdb -d

# Fix alternatives
xbps-pkgdb -a

# Full repair
xbps-pkgdb -a && xbps-reconfigure -fa
```

---

## Package Creation (xbps-src)

### xbps-src Overview

`xbps-src` is the **source package builder** - similar to Arch's `PKGBUILD` or Debian's `debian/` directory.

### Directory Structure

```
xbps-src/
├── bootstrap/              # Bootstrap compiler/toolchain
├── builddir/               # Build directories (per package)
├── hostdir/
│   ├── bin/                # Host tools (pkg-config, etc.)
│   ├── repo/               # Local binary repository
│   └── sources/            # Downloaded source tarballs
├── masterdir/              # Chroot rootfs for building
├── packages/               # Package templates (git submodule)
└── etc/
    └── conf                # xbps-src configuration
```

### Template Format (RUSTOS Package Template)

```bash
# packages/<category>/<pkgname>/template
# Example: packages/base-files/template

pkgname=base-files
version=3.0.14
revision=1
build_style=meta
short_desc="Base filesystem hierarchy and essential files"
maintainer="RUSTOS Team <team@rustos.org>"
license="custom:base-files"
homepage="https://github.com/rustos/base-files"
distfiles=""
checksum=""

# No build steps for meta package
do_install() {
    # Create directory hierarchy
    for d in \
        bin boot dev etc home lib lib64 media mnt opt \
        root run sbin srv sys tmp usr/bin usr/lib usr/sbin \
        usr/share usr/include usr/libexec var/cache var/lib \
        var/log var/mail var/opt var/run var/spool var/tmp; do
        install -d -m 755 $DESTDIR/$d
    done

    # Essential symlinks
    ln -s usr/bin $DESTDIR/bin
    ln -s usr/sbin $DESTDIR/sbin
    ln -s usr/lib $DESTDIR/lib
    ln -s usr/lib64 $DESTDIR/lib64

    # /etc files
    install -Dm644 files/hosts $DESTDIR/etc/hosts
    install -Dm644 files/fstab $DESTDIR/etc/fstab
    install -Dm644 files/passwd $DESTDIR/etc/passwd
    install -Dm644 files/group $DESTDIR/etc/group
    install -Dm644 files/shadow $DESTDIR/etc/shadow
    install -Dm644 files/profile $DESTDIR/etc/profile
    install -Dm644 files/shells $DESTDIR/etc/shells
    install -Dm644 files/issue $DESTDIR/etc/issue
}
```

### Build Styles

| Style | Description | Typical Use |
|-------|-------------|-------------|
| `gnu-configure` | `./configure && make && make install` | Autotools projects |
| `cmake` | `cmake -B build && cmake --build build` | CMake projects |
| `meson` | `meson setup build && meson compile -C build` | Meson projects |
| `cargo` | `cargo build --release` | Rust projects |
| `go` | `go build` | Go projects |
| `python` | `pip install` / `setup.py` | Python packages |
| `perl` | `Makefile.PL && make` | Perl modules |
| `ruby` | `gem build && gem install` | Ruby gems |
| `meta` | No build, only file installation | Metapackages, base-files |
| `binary` | Extract prebuilt binary | Proprietary, prebuilt |

### Build Commands

```bash
# Setup xbps-src (first time)
./xbps-src binary-bootstrap

# Build single package
./xbps-src pkg base-files

# Build with dependencies
./xbps-src -j$(nproc) pkg firefox

# Build and install to local repo
./xbps-src -j$(nproc) -I pkg firefox

# Clean build directory
./xbps-src clean firefox

# Clean all
./xbps-src clean

# Update template checksums
./xbps-src checksum firefox

# Show build dependencies
./xbps-src show-build-deps firefox

# Enter build chroot for debugging
./xbps-src chroot
```

### Common Template Variables

```bash
# Version
version=1.2.3
revision=1

# Source
distfiles="https://example.com/${pkgname}-${version}.tar.gz"
checksum="sha256:abcdef123456..."

# Dependencies
build_depends="pkg-config libxml2-devel openssl-devel"
run_depends="glibc libxml2 openssl"

# Conflicts/Replaces
conflicts="old-package<2.0"
replaces="old-package"
provides="virtual-package=1.0"

# Architecture
archs="x86_64 aarch64"  # Limit architectures

# Build options
configure_args="--disable-static --enable-shared"
cmake_args="-DBUILD_TESTS=OFF"
make_build_args="-j$(nproc)"
make_install_args="DESTDIR=$DESTDIR"

# Hooks
pre_install() { ... }
post_install() { ... }
pre_remove() { ... }
post_remove() { ... }
```

---

## Local Repository Management

### Create Local Repository

```bash
# 1. Create directory structure
mkdir -p /home/user/local-repo

# 2. Copy .xbps packages
cp *.xbps /home/user/local-repo/

# 3. Generate index
xbps-rindex -a /home/user/local-repo/*.xbps

# 4. Sign (optional but recommended)
xbps-rindex --sign --signkey /path/to/key.priv /home/user/local-repo/*.xbps

# 5. Add to xbps.d
echo "repository=file:///home/user/local-repo" > /etc/xbps.d/99-local.conf
xbps-install -S
```

### Repository Index Operations

```bash
# Add packages to index
xbps-rindex -a repo/*.xbps

# Remove obsolete entries
xbps-rindex -r repo/

# Clean index (remove packages not in dir)
xbps-rindex -c repo/

# Sign packages
xbps-rindex --sign --signkey key.priv repo/*.xbps

# Verify signatures
xbps-rindex --verify repo/*.xbps

# List index contents
xbps-rindex -l repo/
```

---

## Advanced Usage

### Chroot Operations

```bash
# Create minimal chroot
xbps-install -S -r /path/to/chroot base-system

# Enter chroot
xchroot /path/to/chroot

# Run command in chroot
xbps-uchroot /path/to/chroot xbps-install -S package

# Unshare namespace (for building)
xbps-uunshare /path/to/chroot
```

### Package Verification

```bash
# Verify installed package files
xbps-pkgdb -f

# Verify specific package
xbps-pkgdb -f package_name

# Check for modified config files
xbps-pkgdb -c

# List packages with missing files
xbps-pkgdb -m
```

### Dependency Graph

```bash
# Show dependency tree
xbps-dgraph -d package_name

# Show reverse dependencies
xbps-dgraph -r package_name

# Export to GraphViz
xbps-dgraph -g package_name > deps.dot
dot -Tpng deps.dot -o deps.png
```

---

## Troubleshooting

| Issue | Solution |
|-------|----------|
| **Signature verification failed** | `xbps-install -S` to refresh keys; check system time |
| **Transaction lock held** | `rm /var/db/xbps/lock` (only if no xbps running) |
| **Broken dependencies** | `xbps-pkgdb -d && xbps-install -f $(xbps-query -l | awk '{print $2}')` |
| **Repository metadata corrupted** | `rm -rf /var/db/xbps/repo-* && xbps-install -S` |
| **Package not found** | Check repository enabled; run `xbps-install -S` |
| **Conflicting packages** | `xbps-query -C` to see conflicts; remove conflicting package first |
| **Disk full during install** | Clean cache: `xbps-remove -Oo && rm -rf /var/cache/xbps/*` |

---

## Command Reference

### Primary Commands

| Command | Purpose |
|---------|---------|
| `xbps-install` | Install, update packages |
| `xbps-remove` | Remove packages |
| `xbps-query` | Query package database |
| `xbps-reconfigure` | Reconfigure installed packages |
| `xbps-rindex` | Repository index management |
| `xbps-uhelper` | User helper utilities |
| `xbps-pkgdb` | Package database maintenance |
| `xbps-alternatives` | Alternatives system |
| `xbps-checkvers` | Check upstream versions |
| `xbps-create` | Create .xbps packages |
| `xbps-dgraph` | Dependency graph |
| `xbps-digest` | Package digests |
| `xbps-fetch` | Fetch packages |
| `xbps-fbulk` | Bulk fetch |
| `xbps-uchroot` | Chroot helper |
| `xbps-uunshare` | Namespace unshare |

### Quick Reference Card

```bash
# === DAILY USE ===
xbps-install -S          # Sync repos
xbps-install -Su         # Full upgrade
xbps-install pkg         # Install
xbps-remove pkg          # Remove
xbps-query -Rs pkg       # Search remote
xbps-query -s pkg        # Search local
xbps-query -l            # List installed

# === MAINTENANCE ===
xbps-pkgdb -a            # Audit all
xbps-reconfigure -fa     # Reconfigure all
xbps-remove -o           # Remove orphans
xbps-remove -Oo          # Remove orphans + configs

# === REPO MGMT ===
xbps-rindex -a *.xbps    # Add to index
xbps-rindex --sign -k key.priv *.xbps  # Sign
xbps-rindex -c repo/     # Clean index
```

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*