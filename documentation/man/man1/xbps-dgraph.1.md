% XBPS-DGRAPH(1) RUSTOS Manual | XBPS-DGRAPH(1)
% RUSTOS Project
% December 2026

# NAME

xbps-dgraph - dependency graph analysis for XBPS packages

# SYNOPSIS

**xbps-dgraph** [options] _command_ [args...]

# DESCRIPTION

**xbps-dgraph** analyzes package dependency graphs. It can show dependencies, reverse dependencies, installation order, check for conflicts, and generate Graphviz DOT output for visualization.

# COMMANDS

## Graph Operations

**list** [_PKGNAME_...]
: List all packages in dependency graph. With package names, show their position in graph.

**show** _PKGNAME_
: Show dependency graph for package (direct dependencies).

**show-rev** _PKGNAME_
: Show reverse dependency graph (packages that depend on PKGNAME).

**install-order** _PKGNAME_...
: Show topological installation order for packages (dependencies first).

**remove-order** _PKGNAME_...
: Show topological removal order (dependents first).

**check-conflicts** _PKGNAME_...
: Check for conflicts in package set.

**dot** [_PKGNAME_...]
: Output Graphviz DOT format for visualization.

**dot-rev** [_PKGNAME_...]
: Output reverse dependency graph in DOT format.

**transitive** _PKGNAME_
: Show transitive closure of dependencies.

**cycles**
: Detect dependency cycles in repository.

## Options

**-R**, **--repository**=_URL_
: Use specific repository for graph data.

**-r**, **--rootdir**=_DIR_
: Use alternative root directory (for installed packages). Default: `/`.

**--installed**
: Use installed package database instead of repository.

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

**--format**=_FMT_
: Output format: text (default), json, dot.

**--max-depth**=_N_
: Maximum dependency depth to traverse (default: unlimited).

**--no-indirect**
: Show only direct dependencies.

# EXAMPLES

Show dependencies:
```bash
xbps-dgraph show vim
```

Show reverse dependencies:
```bash
xbps-dgraph show-rev glibc
```

Installation order:
```bash
xbps-dgraph install-order vim emacs nano
```

Check conflicts:
```bash
xbps-dgraph check-conflicts vim emacs
```

Generate DOT graph:
```bash
xbps-dgraph dot vim > vim.dot
dot -Tpng vim.dot -o vim.png
```

Full repository graph:
```bash
xbps-dgraph dot > full.dot
```

Detect cycles:
```bash
xbps-dgraph cycles
```

Use installed database:
```bash
xbps-dgraph --installed show vim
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

4
: Cycle detected

# SEE ALSO

xbps-query(1), xbps-install(1), xbps.d(5), dot(1)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024