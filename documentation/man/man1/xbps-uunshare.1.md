% XBPS-UUNSHARE(1) RUSTOS Manual | XBPS-UUNSHARE(1)
% RUSTOS Project
% December 2026

# NAME

xbps-uunshare - run command with unshared namespaces

# SYNOPSIS

**xbps-uunshare** [options] _command_ [_args_...]

# DESCRIPTION

**xbps-uunshare** runs a command with some Linux namespaces unshared. It provides a simpler interface than xbps-uchroot for namespace isolation without chroot.

**Note**: On Windows, this is a stub implementation that provides compatible interface but does not perform actual namespace operations.

# OPTIONS

## Namespace Flags

**-U**, **--user**
: Unshare user namespace (map current UID/GID to 0/0 inside).

**-P**, **--pid**
: Unshare PID namespace.

**-N**, **--net**
: Unshare network namespace.

**-M**, **--mount**
: Unshare mount namespace.

**-I**, **--ipc**
: Unshare IPC namespace.

**-C**, **--cgroup**
: Unshare cgroup namespace.

**-T**, **--time**
: Unshare time namespace (Linux 5.6+).

**-u**, **--uts**
: Unshare UTS namespace (hostname, domainname).

**-a**, **--all**
: Unshare all available namespaces.

**--map-root-user**
: Map current user to root inside user namespace (implies --user).

**--map-users**=_UID_=_INSIDE_UID_...
: Custom UID mapping (implies --user).

**--map-groups**=_GID_=_INSIDE_GID_...
: Custom GID mapping (implies --user).

## Mount Options

**-b**, **--bind**=_SRC_=_DST_
: Bind mount SRC to DST (requires --mount).

**-B**, **--bind-ro**=_SRC_=_DST_
: Read-only bind mount.

**-t**, **--tmpfs**=_DST_=_OPTS_
: Mount tmpfs at DST.

**-r**, **--readonly**
: Make root filesystem read-only.

**-w**, **--workdir**=_DIR_
: Working directory (default: current).

## Execution

**-e**, **--env**=_VAR_=_VAL_
: Set environment variable.

**-E**, **--preserve-env**
: Preserve environment (default).

**--no-preserve-env**
: Clear environment.

**--fork**
: Fork before exec (default: no fork).

**--keep-caps**
: Keep capabilities in user namespace.

## Options

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**--dry-run**
: Show namespaces that would be unshared.

# EXAMPLES

Run with user namespace:
```bash
xbps-uunshare -U --map-root-user /bin/bash
```

Run with PID and mount namespaces:
```bash
xbps-uunshare -P -M /bin/bash
```

Full isolation:
```bash
xbps-uunshare -a --map-root-user /bin/bash
```

With bind mounts:
```bash
xbps-uunshare -M -b /home/user:/home/user /bin/bash
```

Network isolation:
```bash
xbps-uunshare -N /bin/bash
```

Custom UID map:
```bash
xbps-uunshare --map-users 1000=0 1001=1 /bin/bash
```

# FILES

**/etc/xbps/uunshare.conf**
: Default namespace and mount settings.

# NOTES

- Requires Linux kernel with namespace support
- User namespace requires kernel 3.8+
- On Windows, this is a no-op stub for compatibility
- Use `xbps-uchroot` for chroot + namespaces combined

# EXIT STATUS

0
: Success

1
: General error

2
: Invalid arguments

3
: Namespace creation failed

4
: Mount failed

5
: Command not found

126
: Command invoked cannot execute

127
: Command not found

# SEE ALSO

xbps-uchroot(1), unshare(1), user_namespaces(7), pid_namespaces(7), mount_namespaces(7), network_namespaces(7)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024