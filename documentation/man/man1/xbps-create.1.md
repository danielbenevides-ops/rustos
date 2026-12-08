% XBPS-CREATE(1) RUSTOS Manual | XBPS-CREATE(1)
% RUSTOS Project
% December 2026

# NAME

xbps-create - create XBPS binary packages

# SYNOPSIS

**xbps-create** [options] **-A** _pkgname_ _version_ _revision_ _arch_ _destdir_

**xbps-create** [options] **-i** _template_ _destdir_

# DESCRIPTION

**xbps-create** creates XBPS binary packages (.xbps files) from a staged directory or from an xbps-src template. It packages files, metadata, and optionally signs the package.

# OPTIONS

## Package Metadata

**-A**, **--auto**=_PKGNAME_ _VERSION_ _REVISION_ _ARCH_ _DESTDIR_
: Create package from staged directory DESTDIR with automatic metadata.

**-i**, **--template**=_TEMPLATE_ _DESTDIR_
: Create package using xbps-src template file.

**-n**, **--pkgname**=_NAME_
: Package name (with -A).

**-v**, **--version**=_VERSION_
: Package version (with -A).

**-r**, **--revision**=_REVISION_
: Package revision (default: 1).

**-a**, **--arch**=_ARCH_
: Target architecture (default: native).

**-m**, **--maintainer**=_EMAIL_
: Package maintainer email.

**-l**, **--license**=_LICENSE_
: Package license (SPDX identifier).

**-s**, **--short-desc**=_DESC_
: Short description (one line).

**-L**, **--long-desc**=_DESC_
: Long description (multi-line).

**-H**, **--homepage**=_URL_
: Package homepage URL.

**-d**, **--depends**=_DEP_...
: Runtime dependencies (repeatable).

**-D**, **--build-depends**=_DEP_...
: Build dependencies (repeatable).

**-p**, **--provides**=_PROV_...
: Virtual provides (repeatable).

**-c**, **--conflicts**=_CONF_...
: Conflicting packages (repeatable).

**-R**, **--replaces**=_REPL_...
: Packages replaced by this (repeatable).

**-P**, **--preserves**=_FILE_...
: Files to preserve on upgrade (repeatable).

## Build Options

**-j**, **--jobs**=_N_
: Number of parallel compression jobs (default: CPU count).

**-C**, **--compression**=_TYPE_
: Compression algorithm: zstd (default), gzip, bzip2, xz, none.

**-z**, **--zstd-level**=_N_
: Zstd compression level (1-22, default: 3).

**-Z**, **--zstd-threads**=_N_
: Zstd compression threads (default: 0 = auto).

## Signing

**-S**, **--sign**=_PRIVKEY_
: Sign package with RSA/ECDSA private key.

**--sign-keyid**=_KEYID_
: Key ID for signing (when using keyring).

## Output

**-o**, **--output**=_FILE_
: Output package file (default: pkgname-version_rev.arch.xbps).

**-O**, **--output-dir**=_DIR_
: Output directory (default: current).

## Utility

**-f**, **--force**
: Overwrite existing output file.

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**--dry-run**
: Show what would be created without writing.

# EXAMPLES

Create from staged directory:
```bash
xbps-create -A myapp 1.0 1 x86_64 /path/to/stage \
  -m "me@example.com" -l "MIT" \
  -s "My application" \
  -d "glibc" -d "openssl"
```

Create from template:
```bash
xbps-create -i /path/to/template /path/to/stage
```

Sign package:
```bash
xbps-create -A myapp 1.0 1 x86_64 /path/to/stage \
  -S /path/to/private.key
```

Custom compression:
```bash
xbps-create -A myapp 1.0 1 x86_64 /path/to/stage \
  -C xz -j 4
```

# TEMPLATE FORMAT

When using **-i**, the template file contains shell variables:

```bash
pkgname=myapp
version=1.0
revision=1
arch=x86_64
maintainer="Me <me@example.com>"
license="MIT"
short_desc="My application"
long_desc="Long description..."
homepage="https://example.com"
depends="glibc openssl"
build_depends="gcc make"
provides="myapp-api"
conflicts="old-myapp"
replaces="old-myapp"
preserves="/etc/myapp.conf"
```

# FILES

**/etc/xbps.d/*.conf**
: Repository configuration (for fetching dependencies).

# EXIT STATUS

0
: Success

1
: General error

2
: Invalid arguments

3
: Missing metadata

4
: Staging directory not found

5
: Compression failed

6
: Signing failed

# SEE ALSO

xbps-rindex(1), xbps-query(1), xbps-src(1), template(5), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024