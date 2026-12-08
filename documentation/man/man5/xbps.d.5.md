% XBPS.D(5) RUSTOS Manual | XBPS.D(5)
% RUSTOS Project
% December 2026

# NAME

xbps.d - XBPS repository configuration files

# DESCRIPTION

XBPS repository configuration files define package repositories for **xbps-install(1)**, **xbps-query(1)**, and other XBPS tools. They are simple text files with `key=value` pairs, one per line.

# FILE LOCATIONS

**/usr/share/xbps.d/*.conf**
: System-provided repository configurations (read-only, managed by base-system package).

**/etc/xbps.d/*.conf**
: User/administrator repository configurations (read-write, take precedence).

Files are processed in lexicographic order. Later files override earlier ones.

# FILE FORMAT

Each line contains a directive:

```
directive=value
```

Empty lines and lines starting with `#` are ignored.

# DIRECTIVES

## repository=URL

Add a package repository. URL can be:

- `https://` - HTTPS repository (recommended)
- `http://` - HTTP repository
- `file://` - Local filesystem repository
- `ssh://` - SSH repository (requires ssh-agent)

Multiple `repository` directives can be specified.

Example:
```
repository=https://repo-default.voidlinux.org/current
repository=https://repo-default.voidlinux.org/current/nonfree
repository=https://pkg.rustos.org/current/main
repository=file:///home/user/local-repo
```

## signed-by=PATH

Specify public key file for repository signature verification. Path is relative to the configuration file directory or absolute.

Example:
```
repository=https://custom.repo.org/current
signed-by=keys/custom.pub
```

## ignorepkg=PKGNAME

Prevent package from being installed/upgraded from this repository. Supports glob patterns.

Example:
```
repository=https://repo.example.com/current
ignorepkg=linux*
ignorepkg=*debug*
```

## ignorepkg-repo=PKGNAME

Same as `ignorepkg` but only applies to this specific repository line.

## arch=ARCH

Restrict repository to specific architecture. Default: native architecture.

Example:
```
repository=https://repo.example.com/current
arch=x86_64
```

## branch=BRANCH

Repository branch/channel (for repositories supporting multiple branches).

Example:
```
repository=https://repo.example.com/current
branch=testing
```

# EXAMPLES

## Main Repository Configuration

**/usr/share/xbps.d/00-repository-main.conf**
```
repository=https://repo-default.voidlinux.org/current
```

## Nonfree Repository

**/usr/share/xbps.d/10-repository-nonfree.conf**
```
repository=https://repo-default.voidlinux.org/current/nonfree
```

## Multilib Repository

**/usr/share/xbps.d/20-repository-multilib.conf**
```
repository=https://repo-default.voidlinux.org/current/multilib
```

## RUSTOS Repositories

**/etc/xbps.d/rustos.conf**
```
repository=https://pkg.rustos.org/current/main
repository=https://pkg.rustos.org/current/extra
repository=https://pkg.rustos.org/current/rust
```

## Local Repository

**/etc/xbps.d/local.conf**
```
repository=file:///home/user/packages
```

## Signed Custom Repository

**/etc/xbps.d/custom.conf**
```
repository=https://custom.repo.org/current
signed-by=keys/custom.pub
```

## Hold Specific Packages

**/etc/xbps.d/hold.conf**
```
ignorepkg=linux
ignorepkg=rustos-kernel
```

# MIRROR SELECTION

Use **rustos-mirror(1)** to automatically select fastest mirror:

```bash
rustos-mirror fastest
```

This updates `/etc/xbps.d/*.conf` with the best mirror.

# PRIORITY

Configuration precedence (highest to lowest):

1. Command line `-R/--repository` options
2. `/etc/xbps.d/*.conf` (lexicographic order)
3. `/usr/share/xbps.d/*.conf` (lexicographic order)

# ENVIRONMENT

**XBPS_CONFDIR**
: Override configuration directory (default: /etc/xbps.d:/usr/share/xbps.d)

# SEE ALSO

xbps-install(1), xbps-query(1), xbps-rindex(1), rustos-mirror(1)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024