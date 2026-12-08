% XBPS-REMOVE(1) RUSTOS Manual | XBPS-REMOVE(1)
% RUSTOS Project
% December 2026

# NAME

xbps-remove - remove packages and clean package cache

# SYNOPSIS

**xbps-remove** [options] [pkgname...]

**xbps-remove** [options] **-O**

**xbps-remove** [options] **-OO**

**xbps-remove** [options] **-o**

**xbps-remove** [options] **-Oo**

# DESCRIPTION

**xbps-remove** removes installed packages and cleans the package cache. It handles dependency resolution for removal, can remove orphaned packages, and cleans cached package files.

# OPTIONS

## Package Removal

**pkgname...**
: Remove one or more installed packages.

**-R**, **--recursive**
: Remove packages and their unused dependencies. Removes packages that were installed as dependencies and are no longer required by any remaining package.

**-n**, **--dry-run**
: Simulate removal without making changes.

**-f**, **--force**
: Force removal even if package is marked as essential or has dependent packages (use with caution).

**-y**, **--yes**
: Assume yes to all prompts (non-interactive).

## Cache Cleaning

**-O**, **--clean-cache**
: Remove cached package files that are no longer in any configured repository (keeps current versions of installed packages).

**-OO**, **--clean-cache-all**
: Remove ALL cached package files.

**-o**, **--orphans**
: List orphaned packages (packages installed as dependencies that are no longer required).

**-Oo**, **--remove-orphans**
: Remove orphaned packages.

## Configuration

**-r**, **--rootdir**=_DIR_
: Use alternative root directory. Default: `/`.

**-c**, **--config**=_FILE_
: Use alternative configuration file.

**--ignore-conf-repos**
: Ignore repositories from configuration files.

## Output Control

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

# EXAMPLES

Remove package:
```bash
xbps-remove vim
```

Remove package with unused dependencies:
```bash
xbps-remove -R vim
```

Remove multiple packages:
```bash
xbps-remove vim emacs nano
```

Dry run:
```bash
xbps-remove -n vim
```

Clean old cached packages:
```bash
xbps-remove -O
```

Clean all cache:
```bash
xbps-remove -OO
```

List orphans:
```bash
xbps-remove -o
```

Remove orphans:
```bash
xbps-remove -Oo
```

Force remove (ignore dependencies):
```bash
xbps-remove -f vim
```

# FILES

**/var/cache/xbps/**
: Package cache directory.

**/var/db/xbps/**
: Package database.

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
: Dependency resolution failed

5
: Transaction failed

7
: Lock contention

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-pkgdb(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024