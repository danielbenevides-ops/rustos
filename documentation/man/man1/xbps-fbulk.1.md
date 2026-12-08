% XBPS-FBULK(1) RUSTOS Manual | XBPS-FBULK(1)
% RUSTOS Project
% December 2026

# NAME

xbps-fbulk - bulk package building utility

# SYNOPSIS

**xbps-fbulk** [options] _command_ [args...]

# DESCRIPTION

**xbps-fbulk** manages bulk package builds from xbps-src templates. It can build multiple packages in dependency order, manage build queues, and generate repository indexes.

**Note**: This is a stub implementation for Windows compatibility. Full functionality available on Linux.

# COMMANDS

**build** _PKGNAME_...
: Build packages in dependency order.

**queue** _PKGNAME_...
: Add packages to build queue.

**list-queue**
: Show current build queue.

**clear-queue**
: Clear build queue.

**status**
: Show build status.

**clean** [_PKGNAME_...]
: Clean build artifacts.

**repo-index**
: Generate repository index for built packages.

**sign-repo** _PRIVKEY_
: Sign repository index.

# OPTIONS

## Build Options

**-j**, **--jobs**=_N_
: Number of parallel builds (default: CPU count).

**-a**, **--arch**=_ARCH_
: Target architecture (default: native).

**-r**, **--repository**=_URL_
: Repository to fetch dependencies from.

**--ignore-broken**
: Continue building even if some packages fail.

**--keep-going**
: Alias for --ignore-broken.

**--no-deps**
: Do not build dependencies (assume available).

**--force-rebuild**
: Rebuild even if package exists.

## Configuration

**-c**, **--config**=_FILE_
: Configuration file (default: /etc/xbps/fbulk.conf).

**-C**, **--chroot-dir**=_DIR_
: Chroot directory for builds.

**-H**, **--host-dir**=_DIR_
: Host directory for output packages.

**-M**, **--master-dir**=_DIR_
: Master directory (void-packages root).

## Output

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**--log-dir**=_DIR_
: Directory for build logs.

**--json**
: Output in JSON format.

# EXAMPLES

Build packages:
```bash
xbps-fbulk build vim emacs nano
```

Build with custom jobs:
```bash
xbps-fbulk -j 8 build vim emacs
```

Queue packages:
```bash
xbps-fbulk queue vim emacs nano
```

Show queue:
```bash
xbps-fbulk list-queue
```

Generate repo index:
```bash
xbps-fbulk repo-index
```

Sign repository:
```bash
xbps-fbulk sign-repo /path/to/private.key
```

# CONFIGURATION FILE

```ini
# /etc/xbps/fbulk.conf
MASTERDIR=/path/to/void-packages
HOSTDIR=/path/to/hostdir
CHROOTDIR=/path/to/chroot
REPOSITORY=https://repo.example.com/current
JOBS=4
ARCH=x86_64
```

# FILES

**/etc/xbps/fbulk.conf**
: Configuration file.

**/var/log/xbps/fbulk/**
: Build logs.

# EXIT STATUS

0
: Success

1
: General error

2
: Invalid arguments

3
: Build failed

4
: Dependency resolution failed

# SEE ALSO

xbps-src(1), xbps-create(1), xbps-rindex(1), template(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024