% XBPS-QUERY(1) RUSTOS Manual | XBPS-QUERY(1)
% RUSTOS Project
% December 2026

# NAME

xbps-query - query package database and repositories

# SYNOPSIS

**xbps-query** [options] [pkgname...]

**xbps-query** [options] **-l**

**xbps-query** [options] **-s** _pattern_

**xbps-query** [options] **-Rs** _pattern_

**xbps-query** [options] **-o** _file_

**xbps-query** [options] **-f** _pkgname_

**xbps-query** [options] **-x** _pkgname_

**xbps-query** [options] **--cat** _pkgname_ _file_

# DESCRIPTION

**xbps-query** queries the local package database and remote repositories for package information. It can list installed packages, search for packages, show package details, list package contents, and find which package owns a file.

# OPTIONS

## Database Selection

**-l**, **--list-pkgs**
: List all installed packages with version and short description.

**-L**, **--list-repos**
: List all configured repositories.

**-m**, **--list-manual**
: List manually installed packages (not installed as dependencies).

**-O**, **--list-orphans**
: List orphaned packages (installed as dependencies, no longer required).

**-H**, **--list-hold**
: List packages on hold (prevented from upgrading).

## Package Information

**-s**, **--search**=_PATTERN_
: Search installed packages by name/description (case-insensitive substring match).

**-Rs**, **--search-repo**=_PATTERN_
: Search remote repositories by name/description.

**-R**, **--repository**=_URL_
: Query specific repository URL.

**--repository-url**=_URL_
: Alias for **-R**.

**-p**, **--pkg**=_PKGVER_
: Show detailed information about installed package PKGVER.

**-R**, **--repo-pkg**=_PKGVER_
: Show detailed information about package in repository.

**-i**, **--info**
: Show full package information (combines -p/-R with all fields).

## Package Contents

**-f**, **--files**=_PKGNAME_
: List all files installed by package.

**-F**, **--files-repo**=_PKGNAME_
: List files in repository package (not installed).

**-x**, **--extract**=_PKGNAME_
: Extract package contents to current directory.

**--cat**=_PKGNAME_ _FILE_
: Output content of FILE from package to stdout.

**-o**, **--owns**=_FILE_
: Find which installed package owns FILE.

**-O**, **--owns-repo**=_FILE_
: Find which repository package owns FILE.

## Dependency Information

**-d**, **--deps**=_PKGNAME_
: Show runtime dependencies of package.

**-D**, **--build-deps**=_PKGNAME_
: Show build dependencies of package.

**-r**, **--revdeps**=_PKGNAME_
: Show reverse dependencies (packages that depend on PKGNAME).

**--fulldeptree**=_PKGNAME_
: Show full dependency tree (recursive).

**--fulldeptree-pkg**=_PKGNAME_
: Alias for **--fulldeptree**.

## Output Format

**-s**, **--short**
: Short output format (package name only).

**--regex**
: Treat search pattern as regular expression.

**--property**=_PROP_
: Show only specific property (pkgver, version, revision, arch, etc.)

**--format**=_FMT_
: Custom output format using field placeholders.

**--json**
: Output in JSON format.

## Configuration

**-r**, **--rootdir**=_DIR_
: Use alternative root directory. Default: `/`.

**-c**, **--config**=_FILE_
: Use alternative configuration file.

**--ignore-conf-repos**
: Ignore repositories from configuration files.

# EXAMPLES

List installed packages:
```bash
xbps-query -l
```

Search installed packages:
```bash
xbps-query -s vim
```

Search repositories:
```bash
xbps-query -Rs vim
```

Show package info (installed):
```bash
xbps-query -p vim
```

Show package info (repository):
```bash
xbps-query -R vim
```

List files in package:
```bash
xbps-query -f vim
```

Find package owning file:
```bash
xbps-query -o /usr/bin/vim
```

Show dependencies:
```bash
xbps-query -d vim
```

Show reverse dependencies:
```bash
xbps-query -r vim
```

Full dependency tree:
```bash
xbps-query --fulldeptree vim
```

List orphans:
```bash
xbps-query -O
```

List manual packages:
```bash
xbps-query -m
```

List held packages:
```bash
xbps-query -H
```

Extract package:
```bash
xbps-query -x vim
```

Extract specific file:
```bash
xbps-query --cat vim /usr/share/vim/vimrc
```

JSON output:
```bash
xbps-query -l --json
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

# SEE ALSO

xbps-install(1), xbps-remove(1), xbps-pkgdb(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024