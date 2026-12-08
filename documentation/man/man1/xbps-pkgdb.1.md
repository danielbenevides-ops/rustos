% XBPS-PKGDB(1) RUSTOS Manual | XBPS-PKGDB(1)
% RUSTOS Project
% December 2026

# NAME

xbps-pkgdb - package database administration and verification

# SYNOPSIS

**xbps-pkgdb** [options] **-a**

**xbps-pkgdb** [options] **-d**

**xbps-pkgdb** [options] **-f** _pkgname_...

**xbps-pkgdb** [options] **-m** _mode_ _pkgname_...

**xbps-pkgdb** [options] **--rebuild**

# DESCRIPTION

**xbps-pkgdb** performs package database maintenance, verification, and repair operations. It checks package integrity, fixes broken dependencies, and manages package hold/auto modes.

# OPTIONS

## Verification

**-a**, **--audit**
: Verify integrity of all installed packages. Checks file checksums, permissions, ownership, and metadata.

**-f**, **--files**=_PKGNAME_...
: Verify integrity of specific package(s).

**--verify**=_PKGNAME_
: Alias for **-f**.

## Repair

**-d**, **--deps**
: Fix broken dependencies. Reinstalls packages with missing dependencies.

**--rebuild**
: Rebuild package database from installed package metadata.

**--fix-missing**
: Install missing dependencies for broken packages.

**--fix-config**
: Fix configuration file conflicts (reinstall .new files).

## Package Modes

**-m**, **--mode**=_MODE_ _PKGNAME_...
: Set package mode. MODE can be:
  - **hold**: Prevent package upgrades
  - **unhold**: Allow package upgrades
  - **auto**: Mark as automatically installed (dependency)
  - **manual**: Mark as manually installed
  - **repolock**: Lock to current repository
  - **repounlock**: Allow repository changes

**--auto**=_PKGNAME_...
: Mark package(s) as automatically installed.

**--manual**=_PKGNAME_...
: Mark package(s) as manually installed.

**--hold**=_PKGNAME_...
: Hold package(s) at current version.

**--unhold**=_PKGNAME_...
: Remove hold from package(s).

## Configuration

**-r**, **--rootdir**=_DIR_
: Use alternative root directory. Default: `/`.

**-c**, **--config**=_FILE_
: Use alternative configuration file.

## Output Control

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

# EXAMPLES

Audit all packages:
```bash
xbps-pkgdb -a
```

Audit specific package:
```bash
xbps-pkgdb -f vim
```

Fix broken dependencies:
```bash
xbps-pkgdb -d
```

Rebuild database:
```bash
xbps-pkgdb --rebuild
```

Hold kernel:
```bash
xbps-pkgdb -m hold rustos-kernel
```

Unhold package:
```bash
xbps-pkgdb -m unhold vim
```

Mark as manual:
```bash
xbps-pkgdb -m manual vim
```

Mark as auto:
```bash
xbps-pkgdb -m auto vim
```

# FILES

**/var/db/xbps/**
: Package database (SQLite).

**/var/db/xbps/lock**
: Database lock file.

**/var/log/xbps.log**
: Transaction log.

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
: Database corruption detected

5
: Repair failed

7
: Lock contention

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-remove(1), xbps-reconfigure(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024