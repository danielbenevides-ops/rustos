% XBPS-FETCH(1) RUSTOS Manual | XBPS-FETCH(1)
% RUSTOS Project
% December 2026

# NAME

xbps-fetch - download packages from XBPS repositories

# SYNOPSIS

**xbps-fetch** [options] _pkgname_...

**xbps-fetch** [options] **-f** _file_

# DESCRIPTION

**xbps-fetch** downloads package files from configured XBPS repositories. It supports HTTP/HTTPS and file:// URLs, with resume capability, parallel downloads, and checksum verification.

# OPTIONS

## Repository

**-R**, **--repository**=_URL_
: Repository URL to fetch from. Can be specified multiple times.

**-r**, **--rootdir**=_DIR_
: Use alternative root directory for repository configuration. Default: `/`.

**-c**, **--config**=_FILE_
: Use alternative configuration file.

## Download Control

**-f**, **--file**=_FILE_
: Read package names from file (one per line).

**-o**, **--output**=_DIR_
: Output directory (default: current directory).

**-O**, **--output-file**=_FILE_
: Output filename (for single package).

**-j**, **--jobs**=_N_
: Number of parallel downloads (default: 4).

**-c**, **--continue**
: Resume partial downloads (default: enabled).

**--no-continue**
: Do not resume, restart download.

**--timeout**=_SECS_
: Connection timeout in seconds (default: 30).

**--retry**=_N_
: Number of retries on failure (default: 3).

**--retry-delay**=_SECS_
: Delay between retries (default: 5).

## Verification

**--verify**
: Verify SHA256 checksum after download (default: enabled).

**--no-verify**
: Skip checksum verification.

**--signedby**=_KEY_
: Require package to be signed by key.

## Output

**-v**, **--verbose**
: Verbose output (show progress).

**-q**, **--quiet**
: Suppress non-error output.

**--progress**
: Show progress bar (default on TTY).

**--no-progress**
: Disable progress bar.

# EXAMPLES

Download package:
```bash
xbps-fetch vim
```

Download multiple packages:
```bash
xbps-fetch vim emacs nano
```

Download from specific repo:
```bash
xbps-fetch -R https://pkg.rustos.org/current/main rust
```

Download to directory:
```bash
xbps-fetch -o /tmp/packages vim
```

Parallel downloads:
```bash
xbps-fetch -j 8 vim emacs nano git
```

From file:
```bash
echo -e "vim\nemacs\nnano" > pkgs.txt
xbps-fetch -f pkgs.txt
```

Resume download:
```bash
xbps-fetch -c vim
```

Skip verification:
```bash
xbps-fetch --no-verify vim
```

# ENVIRONMENT

**XBPS_FETCH_CONCURRENCY**
: Default parallel downloads (overridden by -j).

**http_proxy**, **https_proxy**
: Proxy for downloads.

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
: Download failed

5
: Checksum mismatch

6
: Signature verification failed

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-rindex(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024