% XBPS-ALTERNATIVES(1) RUSTOS Manual | XBPS-ALTERNATIVES(1)
% RUSTOS Project
% December 2026

# NAME

xbps-alternatives - manage alternative system links

# SYNOPSIS

**xbps-alternatives** [options] **--list** [_name_]

**xbps-alternatives** [options] **--set** _name_ _path_

**xbps-alternatives** [options] **--add** _name_ _path_ _priority_

**xbps-alternatives** [options] **--remove** _name_ _path_

**xbps-alternatives** [options] **--remove-all** _name_

**xbps-alternatives** [options] **--auto** _name_

**xbps-alternatives** [options] **--display** _name_

# DESCRIPTION

**xbps-alternatives** manages symbolic links for the alternatives system, allowing multiple packages to provide the same command/file with automatic selection based on priority.

# COMMANDS

**--list** [_NAME_]
: List all alternatives or specific alternative group.

**--set** _NAME_ _PATH_
: Manually set alternative NAME to PATH.

**--add** _NAME_ _PATH_ _PRIORITY_
: Register new alternative. Higher priority = preferred.

**--remove** _NAME_ _PATH_
: Remove specific alternative.

**--remove-all** _NAME_
: Remove all alternatives for NAME.

**--auto** _NAME_
: Switch to automatic mode (select highest priority).

**--display** _NAME_
: Show detailed information about alternative group.

## Options

**-r**, **--rootdir**=_DIR_
: Use alternative root directory. Default: `/`.

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**-f**, **--force**
: Force operation (override safety checks).

# EXAMPLES

List all alternatives:
```bash
xbps-alternatives --list
```

List specific alternative:
```bash
xbps-alternatives --list editor
```

Set editor to vim:
```bash
xbps-alternatives --set editor /usr/bin/vim
```

Add alternative:
```bash
xbps-alternatives --add editor /usr/bin/nano 50
```

Remove alternative:
```bash
xbps-alternatives --remove editor /usr/bin/nano
```

Auto mode:
```bash
xbps-alternatives --auto editor
```

Display details:
```bash
xbps-alternatives --display editor
```

# FILES

**/etc/xbps/alternatives/**
: Alternative configuration directory.

**/var/lib/xbps/alternatives/**
: Alternative state database.

# EXIT STATUS

0
: Success

1
: General error

2
: Invalid arguments

3
: Alternative not found

4
: Permission denied

# SEE ALSO

xbps-install(1), xbps-query(1), update-alternatives(1)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024