% XBPS-RECONFIGURE(1) RUSTOS Manual | XBPS-RECONFIGURE(1)
% RUSTOS Project
% December 2026

# NAME

xbps-reconfigure - reconfigure installed packages

# SYNOPSIS

**xbps-reconfigure** [options] _pkgname_...

**xbps-reconfigure** [options] **-a**

**xbps-reconfigure** [options] **-f** _pkgname_...

**xbps-reconfigure** [options] **-x** _pkgname_...

**xbps-reconfigure** [options] **--fulldeptree** _pkgname_...

# DESCRIPTION

**xbps-reconfigure** re-runs package configuration scripts for installed packages. This is useful after updating configuration files, fixing broken installations, or when package scripts failed during initial installation.

# OPTIONS

## Package Selection

**pkgname...**
: Reconfigure specific package(s).

**-a**, **--all**
: Reconfigure all installed packages.

**-f**, **--force**
: Force reconfiguration even if package appears configured.

**-x**, **--exclude**=_PKGNAME_
: Exclude package from reconfiguration (use with **-a**).

**--fulldeptree**
: Reconfigure package and all its dependencies recursively.

**-i**, **--installed**
: Only reconfigure packages in "installed" state (skip "unpacked").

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

Reconfigure single package:
```bash
xbps-reconfigure vim
```

Reconfigure all packages:
```bash
xbps-reconfigure -a
```

Force reconfigure:
```bash
xbps-reconfigure -f vim
```

Reconfigure with dependencies:
```bash
xbps-reconfigure --fulldeptree vim
```

Reconfigure all except kernel:
```bash
xbps-reconfigure -a -x rustos-kernel
```

# FILES

**/var/db/xbps/**
: Package database.

**/etc/**
: Configuration files (packages may create .new files here).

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
: Configuration script failed

5
: Package not in installed state

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-pkgdb(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024