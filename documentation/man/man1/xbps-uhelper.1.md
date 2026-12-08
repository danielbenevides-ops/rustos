% XBPS-UHELPER(1) RUSTOS Manual | XBPS-UHELPER(1)
% RUSTOS Project
% December 2026

# NAME

xbps-uhelper - helper utilities for xbps package management

# SYNOPSIS

**xbps-uhelper** _command_ [options] [args...]

# DESCRIPTION

**xbps-uhelper** provides helper utilities for package management tasks that don't require root privileges or database locks. These are utility functions for package manipulation, version comparison, and repository operations.

# COMMANDS

## Package Version Operations

**pkgver2pkgname** _PKGVER_
: Extract package name from pkgver (e.g., "vim-9.0.123_1" → "vim").

**pkgver2version** _PKGVER_
: Extract version from pkgver (e.g., "vim-9.0.123_1" → "9.0.123").

**pkgver2revision** _PKGVER_
: Extract revision from pkgver (e.g., "vim-9.0.123_1" → "1").

**pkgver2arch** _PKGVER_
: Extract architecture from pkgver (e.g., "vim-9.0.123_1.x86_64" → "x86_64").

**versioncmp** _VER1_ _VER2_
: Compare two version strings. Returns -1, 0, or 1.

**pkgcmp** _PKGVER1_ _PKGVER2_
: Compare two pkgvers. Returns -1, 0, or 1.

**pkgmatch** _PATTERN_ _PKGVER_
: Check if pkgver matches pattern (supports wildcards).

## Dependency Operations

**pkgdeps** _PKGVER_
: Show runtime dependencies for pkgver.

**pkgprovides** _PKGVER_
: Show virtual provides for pkgver.

**pkgconflicts** _PKGVER_
: Show conflicts for pkgver.

**pkgreplaces** _PKGVER_
: Show replaces for pkgver.

## Archive Operations

**extract** _PKGFILE_ [_DESTDIR_]
: Extract .xbps package to directory (default: current).

**list** _PKGFILE_
: List contents of .xbps package.

**verify** _PKGFILE_ [_PUBKEY_]
: Verify package signature. If PUBKEY provided, verify against it.

**hash** _PKGFILE_
: Show SHA256 hash of package payload.

## Repository Operations

**fetch** _REPOURL_ _PKGVER_ [_DESTDIR_]
: Fetch package from repository. Supports file:// and http:// URLs.

**repodir** _REPOURL_
: List package files in repository directory.

## Utility Operations

**arch**
: Print native architecture.

**endian**
: Print endianness (little/big).

**sizeof** _TYPE_
: Print size of C type (int, long, pointer, etc.).

**cc** [_ARGS..._]
: Invoke C compiler with xbps flags.

**ld** [_ARGS..._]
: Invoke linker with xbps flags.

**pkg-config** [_ARGS..._]
: Invoke pkg-config with xbps paths.

# EXAMPLES

Parse package version:
```bash
xbps-uhelper pkgver2pkgname vim-9.0.123_1
# Output: vim

xbps-uhelper pkgver2version vim-9.0.123_1
# Output: 9.0.123
```

Compare versions:
```bash
xbps-uhelper versioncmp 1.2.3 1.2.4
# Output: -1

xbps-uhelper pkgcmp vim-9.0.123_1 vim-9.0.124_1
# Output: -1
```

Extract package:
```bash
xbps-uhelper extract vim-9.0.123_1.xbps /tmp/vim
```

List package contents:
```bash
xbps-uhelper list vim-9.0.123_1.xbps
```

Verify package:
```bash
xbps-uhelper verify vim-9.0.123_1.xbps /etc/xbps.d/keys/repo.pub
```

Fetch from repository:
```bash
xbps-uhelper fetch https://repo.example.com/current vim-9.0.123_1
```

Get architecture:
```bash
xbps-uhelper arch
# Output: x86_64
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
: Verification failed

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-create(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024