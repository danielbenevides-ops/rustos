% XBPS-CHECKVERS(1) RUSTOS Manual | XBPS-CHECKVERS(1)
% RUSTOS Project
% December 2026

# NAME

xbps-checkvers - check for upstream package version updates

# SYNOPSIS

**xbps-checkvers** [options] [_pkgname_...]

**xbps-checkvers** [options] **-i**

**xbps-checkvers** [options] **-I**

# DESCRIPTION

**xbps-checkvers** checks for newer upstream versions of packages by querying upstream project websites, APIs, and version control systems. It compares upstream versions against repository versions.

# OPTIONS

## Package Selection

**pkgname...**
: Check specific packages (default: all in repository).

**-i**, **--ignore-conf-repos**
: Check only packages in configured repositories (ignore local).

**-I**, **--installed**
: Check only installed packages.

**-a**, **--all**
: Check all packages in repository (default).

## Filtering

**-n**, **--newer-only**
: Show only packages with newer upstream versions.

**-u**, **--upstream-only**
: Show only upstream version (no comparison).

**--virtual**=_PKG_
: Check virtual package.

**--pkgpattern**=_PATTERN_
: Filter packages by glob pattern.

## Sources

**-f**, **--fetch**
: Fetch remote version info (default: enabled).

**--no-fetch**
: Use cached version info only.

**--source**=_TYPE_
: Source type: github, gitlab, pypi, npm, cargo, cpan, hackage, custom.

**--url**=_URL_
: Custom URL for version checking.

**--regex**=_REGEX_
: Regex to extract version from webpage/API.

**--api**=_URL_
: API endpoint for version data.

## Output

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**--json**
: Output in JSON format.

**--csv**
: Output in CSV format.

**--format**=_FMT_
: Custom format string.

## Configuration

**-r**, **--rootdir**=_DIR_
: Alternative root directory. Default: `/`.

**-c**, **--config**=_FILE_
: Alternative configuration file.

**-C**, **--cache-dir**=_DIR_
: Cache directory for version data.

# EXAMPLES

Check all packages:
```bash
xbps-checkvers
```

Check installed packages:
```bash
xbps-checkvers -I
```

Check specific package:
```bash
xbps-checkvers vim
```

Show only newer:
```bash
xbps-checkvers -n
```

JSON output:
```bash
xbps-checkvers --json
```

Custom source:
```bash
xbps-checkvers --source github --url https://github.com/user/repo
```

With regex:
```bash
xbps-checkvers --regex 'v([0-9.]+)' https://example.com/releases
```

# FILES

**/var/cache/xbps/checkvers/**
: Cached version data.

**/etc/xbps.d/checkvers.conf**
: Per-package version check configuration.

# EXIT STATUS

0
: Success (no newer versions or check complete)

1
: General error

2
: Invalid arguments

3
: Network error

4
: Parse error

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-src(1)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024