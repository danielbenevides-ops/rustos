% XBPS-UCHROOT(1) RUSTOS Manual | XBPS-UCHROOT(1)
% RUSTOS Project
% December 2026

# NAME

xbps-uchroot - unprivileged chroot using user namespaces

# SYNOPSIS

**xbps-uchroot** [options] _newroot_ [_command_ [_args_...]]

# DESCRIPTION

**xbps-uchroot** creates an unprivileged chroot environment using Linux user namespaces. It allows running commands in a chroot without root privileges by mapping UIDs/GIDs.

**Note**: On Windows, this is a stub implementation that provides compatible interface but does not perform actual chroot operations.

# OPTIONS

## Namespace Options

**-u**, **--uid**=_UID_
: UID to map inside namespace (default: current user).

**-g**, **--gid**=_GID_
: GID to map inside namespace (default: current group).

**-U**, **--user-namespace**
: Create new user namespace (default: enabled).

**--no-user-namespace**
: Do not create user namespace.

**-P**, **--pid-namespace**
: Create new PID namespace.

**-N**, **--net-namespace**
: Create new network namespace.

**-M**, **--mount-namespace**
: Create new mount namespace.

**-I**, **--ipc-namespace**
: Create new IPC namespace.

**-C**, **--cgroup-namespace**
: Create new cgroup namespace.

## Mount Options

**-b**, **--bind**=_SRC_=_DST_
: Bind mount SRC to DST inside chroot. Repeatable.

**-B**, **--bind-ro**=_SRC_=_DST_
: Read-only bind mount.

**-t**, **--tmpfs**=_DST_=_OPTS_
: Mount tmpfs at DST with options.

**-d**, **--dev**
: Mount /dev (bind or tmpfs).

**-p**, **--proc**
: Mount /proc.

**-s**, **--sys**
: Mount /sys.

**-r**, **--root**=_DIR_
: Set root directory (alias for positional argument).

## Execution

**-w**, **--workdir**=_DIR_
: Working directory inside chroot (default: /).

**-e**, **--env**=_VAR_=_VAL_
: Set environment variable. Repeatable.

**-E**, **--preserve-env**
: Preserve current environment (default: enabled).

**--no-preserve-env**
: Clear environment, only keep TERM, PATH.

**-l**, **--login**
: Run as login shell (set LOGNAME, HOME, SHELL).

**-S**, **--shell**=_SHELL_
: Shell to execute (default: /bin/sh).

## Options

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**--dry-run**
: Show what would be done without executing.

# EXAMPLES

Basic chroot:
```bash
xbps-uchroot /path/to/rootfs /bin/bash
```

With bind mounts:
```bash
xbps-uchroot -b /home/user:/home/user -b /tmp:/tmp /path/to/rootfs
```

With namespaces:
```bash
xbps-uchroot -P -N -M /path/to/rootfs /bin/bash
```

Custom UID/GID mapping:
```bash
xbps-uchroot -u 1000 -g 1000 /path/to/rootfs
```

Run command:
```bash
xbps-uchroot /path/to/rootfs /usr/bin/make -j4
```

Preserve environment:
```bash
xbps-uchroot -E /path/to/rootfs /bin/bash
```

# FILES

**/etc/xbps/uchroot.conf**
: Default bind mounts and namespace settings.

# NOTES

- Requires Linux kernel 3.8+ for user namespaces
- Requires unprivileged user namespace clone enabled: `echo 1 > /proc/sys/kernel/unprivileged_userns_clone`
- On Windows, this is a no-op stub for compatibility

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

xbps-uunshare(1), unshare(1), chroot(1), user_namespaces(7)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024