% XBPS-INSTALL(1) RUSTOS Manual | XBPS-INSTALL(1)
% RUSTOS Project
% December 2026

# NAME

xbps-install - install, update, and remove packages

# SYNOPSIS

**xbps-install** [options] [pkgname...]

**xbps-install** [options] **-f** [pkgname...]

**xbps-install** [options] **-u**

**xbps-install** [options] **-S**

**xbps-install** [options] **-Su**

# DESCRIPTION

**xbps-install** is the primary package management tool for installing, updating, and removing software packages in RUSTOS. It operates on the XBPS package format (.xbps files) and handles dependency resolution, signature verification, and transaction management.

# OPTIONS

## Repository Operations

**-S**, **--sync**
: Synchronize repository metadata (download package indexes from configured repositories). Must be run before installing or upgrading packages.

**-u**, **--update**
: Upgrade all installed packages to their latest versions. Requires **-S** to refresh repository data first.

**-Su**
: Combined shorthand for **-S -u**. Synchronizes repositories and upgrades all packages in one command.

## Package Installation

**pkgname...**
: Install one or more packages from the repository. Dependencies are resolved and installed automatically.

**-f**, **--force**
: Force reinstallation of already installed packages. Useful for repairing corrupted installations.

**-n**, **--dry-run**
: Simulate installation without making changes. Shows what would be installed, upgraded, or removed.

**-R**, **--repository**=_URL_
: Use a specific repository URL for this operation. Can be specified multiple times.

**--repository-dir**=_DIR_
: Use packages from a local directory (file:// repository).

## Package Removal

**-r**, **--remove**
: Remove the specified packages. Dependencies that are no longer needed are not removed by default.

**-R**, **--recursive**
: Remove packages and their unused dependencies (similar to `apt autoremove` or `pacman -Rns`).

**-O**, **--clean-cache**
: Remove cached package files that are no longer in the repository (keeps current versions).

**-OO**, **--clean-cache-all**
: Remove all cached package files.

**-o**, **--orphans**
: List orphaned packages (installed as dependencies but no longer required by any package).

**-Oo**, **--remove-orphans**
: Remove orphaned packages.

## Configuration

**-c**, **--config**=_FILE_
: Use alternative configuration file instead of default `/etc/xbps.d/*.conf`.

**-r**, **--rootdir**=_DIR_
: Use an alternative root directory (for chroot operations). Default: `/`.

**--ignore-conf-repos**
: Ignore repositories configured in `/etc/xbps.d/*.conf`.

## Output Control

**-v**, **--verbose**
: Verbose output. Can be specified multiple times for increased verbosity.

**-q**, **--quiet**
: Suppress non-error output.

**--progress**
: Show progress bar during downloads (default when connected to TTY).

**--no-progress**
: Disable progress bar.

## Verification

**--verify**
: Verify package signatures before installation (default: enabled).

**--no-verify**
: Skip signature verification (not recommended).

**--signedby**=_KEY_
: Require packages to be signed by specific key.

## Advanced

**--download-only**
: Download packages only, do not install.

**--unpack-only**
: Unpack packages only, do not run install scripts.

**--configure-only**
: Run configure scripts only (for already unpacked packages).

**--auto-install**
: Automatically install missing dependencies (default: enabled).

**--no-auto-install**
: Do not automatically install dependencies.

**--hold-pkg**=_PKG_
: Hold package at current version (prevent upgrades).

**--unhold-pkg**=_PKG_
: Remove hold on package.

**--ignore-hold**
: Ignore held packages and upgrade anyway.

# ENVIRONMENT VARIABLES

**XBPS_ROOTDIR**
: Default root directory (overridden by **-r**).

**XBPS_CONFDIR**
: Configuration directory (default: `/etc/xbps.d`).

**XBPS_CACHEDIR**
: Package cache directory (default: `/var/cache/xbps`).

**XBPS_FETCH_CONCURRENCY**
: Number of parallel downloads (default: 4).

**XBPS_DEBUG**
: Enable debug output.

**http_proxy**, **https_proxy**
: Proxy for HTTP/HTTPS downloads.

# FILES

**/etc/xbps.d/*.conf**
: Repository configuration files. Each file contains `repository=URL` lines.

**/usr/share/xbps.d/*.conf**
: System-provided repository configurations (read-only).

**/var/db/xbps/**
: Package database (SQLite).

**/var/cache/xbps/**
: Downloaded package cache.

**/var/log/xbps.log**
: Transaction log.

# EXAMPLES

Update system:
```bash
xbps-install -Su
```

Install package:
```bash
xbps-install -S vim
```

Install local package:
```bash
xbps-install ./custom-package-1.0_1.xbps
```

Remove package with dependencies:
```bash
xbps-remove -R vim
```

Clean cache:
```bash
xbps-remove -O
```

Dry run upgrade:
```bash
xbps-install -Sun
```

Install from specific repo:
```bash
xbps-install -R https://pkg.rustos.org/current/main -S rust
```

Hold kernel package:
```bash
echo "rustos-kernel" >> /etc/xbps.d/hold.conf
```

# EXIT STATUS

0
: Success

1
: General error

2
: Invalid arguments

3
: Package not found

4
: Dependency resolution failed

5
: Transaction failed

6
: Signature verification failed

7
: Lock contention

8
: Disk full

# SEE ALSO

xbps-query(1), xbps-remove(1), xbps-rindex(1), xbps-pkgdb(1), xbps.d(5), xbps.conf(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024