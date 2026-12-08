% XBPS-RINDEX(1) RUSTOS Manual | XBPS-RINDEX(1)
% RUSTOS Project
% December 2026

# NAME

xbps-rindex - manage local XBPS repository indexes

# SYNOPSIS

**xbps-rindex** [options] _pkgdir_...

**xbps-rindex** [options] **-a** _pkgfile_...

**xbps-rindex** [options] **-d** _pkgver_...

**xbps-rindex** [options] **-c** _pkgdir_

**xbps-rindex** [options] **-s** _privkey_ _pkgdir_

# DESCRIPTION

**xbps-rindex** creates and manages local XBPS repository indexes. It generates the repodata files (packages.plist, packages.plist.sig) needed for xbps-install to use a local directory as a package repository.

# OPTIONS

## Index Operations

**-a**, **--add**=_PKGFILE_...
: Add package file(s) to repository index. Creates/updates repodata.

**-d**, **--delete**=_PKGVER_...
: Remove package(s) from repository index by pkgver.

**-c**, **--clean**=_PKGDIR_
: Clean repository index - remove entries for packages that no longer exist in the directory.

**-r**, **--remove-obsolete**=_PKGDIR_ [_KEEP_]
: Remove obsolete package versions from index. Optional KEEP argument specifies how many recent versions to keep (default: 1).

**-s**, **--sign**=_PRIVKEY_ _PKGDIR_
: Sign repository index with private key. Generates packages.plist.sig.

**--sign-pkgs**=_PRIVKEY_ _PKGDIR_
: Sign individual package files in repository.

## Index Generation

**-f**, **--force**
: Force regeneration of index even if it appears up to date.

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

## Configuration

**--repository-name**=_NAME_
: Set repository name in index metadata.

**--repository-url**=_URL_
: Set repository URL in index metadata.

# EXAMPLES

Create repository index from directory:
```bash
xbps-rindex /path/to/local/repo
```

Add packages to existing index:
```bash
xbps-rindex -a /path/to/repo/*.xbps
```

Sign repository:
```bash
xbps-rindex -s /path/to/private.key /path/to/repo
```

Remove obsolete versions (keep 2):
```bash
xbps-rindex -r /path/to/repo 2
```

Clean index (remove missing packages):
```bash
xbps-rindex -c /path/to/repo
```

Delete specific package:
```bash
xbps-rindex -d vim-9.0.123_1
```

# USING LOCAL REPOSITORY

After creating index, add to xbps configuration:

```bash
echo "repository=file:///path/to/local/repo" > /etc/xbps.d/local.conf
xbps-install -S
```

# FILES

**packages.plist**
: Repository package index (property list format).

**packages.plist.sig**
: RSA/ECDSA signature of packages.plist.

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
: Signature error

5
: I/O error

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-create(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024