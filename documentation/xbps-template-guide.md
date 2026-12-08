# XBPS Template Writing Guide

## Overview

This guide covers writing **xbps-src templates** for building packages in the RUSTOS/Void Linux packaging system. Templates are shell script fragments that define package metadata, dependencies, and build instructions.

## Quick Start

```bash
# 1. Clone void-packages (once)
git clone https://github.com/void-linux/void-packages.git
cd void-packages

# 2. Bootstrap build environment
./xbps-src binary-bootstrap

# 3. Create template directory
mkdir -p srcpkgs/mypackage

# 4. Write template
cat > srcpkgs/mypackage/template << 'EOF'
pkgname=mypackage
version=1.0.0
revision=1
fetch=https://example.com/mypackage-1.0.0.tar.gz
checksum=sha256:abc123...
maintainer="Your Name <you@example.com>"
license="MIT"
short_desc="My awesome package"
depends="glibc"
build_style=gnu-configure
EOF

# 5. Build package
./xbps-src pkg mypackage

# 6. Install locally
xi mypackage
```

## Template Structure

```
srcpkgs/mypackage/
├── template              # Required: package metadata & build instructions
├── patches/              # Optional: patch files
│   ├── fix-build.patch
│   └── add-feature.patch
├── files/                # Optional: static files to install
│   ├── etc/mypackage.conf
│   └── usr/share/mypackage/data.txt
└── template.d/           # Optional: architecture-specific overrides
    ├── x86_64/
    │   └── template
    └── aarch64/
        └── template
```

## Required Variables

| Variable | Description | Example |
|----------|-------------|---------|
| `pkgname` | Package name (lowercase, alphanumeric, -, _, .) | `vim` |
| `version` | Upstream version | `9.0.123` |
| `revision` | Package revision (increment for packaging fixes) | `1` |
| `fetch` | Source URL(s) | `https://github.com/vim/vim/archive/v${version}.tar.gz` |
| `checksum` | SHA256 of source | `sha256:abc123...` |
| `maintainer` | Maintainer info | `"Name <email@domain.com>"` |
| `license` | SPDX license identifier | `GPL-2.0-or-later` |
| `short_desc` | One-line description | `Vi IMproved text editor` |

## Optional Variables

### Metadata
```bash
long_desc="Multi-line description
of the package functionality."

homepage="https://vim.org/"
architecture="x86_64 aarch64"  # or "all"
build_style=gnu-configure  # See BUILD STYLES
```

### Dependencies
```bash
# Runtime dependencies (required for package to work)
depends="glibc ncurses libacl"

# Build-time dependencies (required to build)
build_depends="autoconf automake libtool"

# Host build tools (run on build host, not target)
hostmakedepends="pkg-config perl"

# Test dependencies (for do_check)
checkdepends="procps"
```

### Build Control
```bash
# Build system arguments
configure_args="--enable-gui=gtk3 --with-x"
make_args="-j$(nproc)"
make_install_args="DESTDIR=$DESTDIR install"

# CMake
cmake_args="-DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON"

# Meson
meson_args="-Dgtk3=enabled -Ddocs=disabled"

# Cargo
cargo_args="--features clipboard"

# Go
go_args="-ldflags=-s -w"

# Source directory (if different from pkgname-version)
wrksrc="vim-${version}"

# Build directory (for out-of-tree builds)
builddir="build"

# Skip extraction of certain files
noextract="vim-${version}.tar.gz.sig"

# Additional files to download
distfiles="https://example.com/extra-data.tar.gz"
distfiles_checksums="sha256:def456..."

# Patches to apply
patches="fix-segfault.patch add-feature.patch"
```

### Package Relationships
```bash
# Virtual provides
provides="vim-runtime editor"

# Conflicts (cannot be installed together)
conflicts="vim-minimal vim-tiny"

# Replaces (obsoletes)
replaces="vim-old"

# Files to preserve on upgrade
preserves="/etc/vimrc /usr/share/vim/vimrc"

# Configuration files (auto-detected from /etc)
conf_files="/etc/vimrc"
```

### Subpackages
```bash
# Split package into multiple .xbps files
subpackages="
  vim-runtime:usr/share/vim
  vim-common:usr/bin/xxd usr/bin/vimdiff
  vim-gui:usr/bin/gvim usr/share/applications/gvim.desktop
  vim-doc:usr/share/doc/vim
"
```

Format: `subpkgname:path1 path2...` (paths relative to `/`)

## Build Styles

| Style | Description | Typical Use |
|-------|-------------|-------------|
| `gnu-configure` | `./configure && make && make install` | Autotools projects |
| `cmake` | `cmake -B build && cmake --build build && cmake --install build` | CMake projects |
| `meson` | `meson setup build && meson compile -C build && meson install -C build` | Meson projects |
| `cargo` | `cargo build --release && cargo install --path . --root $DESTDIR/usr` | Rust projects |
| `go` | `go build && install` | Go projects |
| `python` | `python setup.py build && python setup.py install --root=$DESTDIR --prefix=/usr` | Python (setuptools) |
| `python3` | Same as python with python3 | Python 3 projects |
| `perl` | `perl Makefile.PL && make && make install DESTDIR=$DESTDIR` | Perl modules |
| `ruby` | `gem build && gem install` | Ruby gems |
| `nodejs` | `npm install && npm pack && npm install -g` | Node.js packages |
| `make` | `make && make install DESTDIR=$DESTDIR` | Simple Makefiles |
| `none` | No default steps; implement do_build/do_install | Custom build |
| `meta` | Meta-package (only dependencies) | Package groups |
| `binary` | Repackage pre-built binaries | Proprietary software |

## Override Functions

Templates can override these functions:

```bash
# Custom fetch (e.g., git clone with submodules)
do_fetch() {
    git clone --recursive https://github.com/user/repo.git ${pkgname}-${version}
}

# Custom extraction
do_extract() {
    # Default handles tar, gz, xz, bz2, zip
    # Override for special cases
    unzip ${pkgname}-${version}.zip
}

# Custom patching
do_patch() {
    # Default applies patches from $patches variable
    # Override for complex patching
    patch -p1 < ${FILESDIR}/custom.patch
}

# Custom configure
do_configure() {
    ./configure --prefix=/usr --enable-feature
}

# Custom build
do_build() {
    make -j$(nproc) CFLAGS="$CFLAGS -O2"
}

# Custom tests (run after build)
do_check() {
    make check
    # Or run specific tests
    ./run-tests.sh
}

# Custom install
do_install() {
    make DESTDIR=$DESTDIR install
    # Install additional files
    install -Dm644 README.md $DESTDIR/usr/share/doc/${pkgname}/README.md
}

# Post-install (runs in chroot after package install)
post_install() {
    update-desktop-database -q
    gtk-update-icon-cache -q /usr/share/icons/hicolor
}

# Pre-remove (runs before package removal)
pre_remove() {
    # Clean up generated files
    rm -f /usr/lib/foo/plugin.cache
}

# Post-remove (runs after package removal)
post_remove() {
    update-desktop-database -q
}
```

## Common Patterns

### Git Repository Source

```bash
# GitHub release
fetch="https://github.com/user/repo/archive/v${version}.tar.gz"

# Git repository (specific commit/tag)
fetch="git+https://github.com/user/repo.git#tag=v${version}"

# Git with submodules
fetch="git+https://github.com/user/repo.git#tag=v${version}"
# In do_fetch():
# git submodule update --init --recursive
```

### Multiple Source Files

```bash
fetch="https://example.com/${pkgname}-${version}.tar.gz
       https://example.com/${pkgname}-data-${version}.tar.gz"

checksum="sha256:abc123...
          sha256:def456..."
```

### Version Substitution

```bash
# In fetch URL
fetch="https://github.com/user/repo/archive/${version}.tar.gz"

# In wrksrc
wrksrc="repo-${version}"

# In patches
patches="fix-${version}.patch"
```

### Architecture-Specific Overrides

```bash
# In template
case ${XBPS_TARGET_MACHINE} in
    x86_64-*)
        configure_args+=" --enable-avx2"
        ;;
    aarch64-*)
        configure_args+=" --enable-neon"
        ;;
esac
```

Or use `template.d/`:
```
srcpkgs/mypackage/
├── template
└── template.d/
    ├── x86_64/
    │   └── template  # Adds --enable-avx2
    └── aarch64/
        └── template  # Adds --enable-neon
```

### Conditional Dependencies

```bash
# Optional features
if [ -n "$BUILD_GUI" ]; then
    depends+=" gtk3 libadwaita"
    configure_args+=" --enable-gui"
else
    configure_args+=" --disable-gui"
fi
```

### Patching

```bash
# Create patch
cd void-packages
./xbps-src extract mypackage
cd builddir/mypackage-*
# Make changes
# Generate patch
git diff > ../../srcpkgs/mypackage/fix-bug.patch

# Add to template
patches="fix-bug.patch"
```

### Installing Files

```bash
do_install() {
    make DESTDIR=$DESTDIR install

    # Install config file
    install -Dm644 ${FILESDIR}/mypackage.conf \
        $DESTDIR/etc/mypackage.conf

    # Install systemd/runit service
    install -Dm755 ${FILESDIR}/mypackage.run \
        $DESTDIR/etc/sv/mypackage/run

    # Install desktop file
    install -Dm644 ${FILESDIR}/mypackage.desktop \
        $DESTDIR/usr/share/applications/mypackage.desktop

    # Install icon
    install -Dm644 ${FILESDIR}/mypackage.png \
        $DESTDIR/usr/share/icons/hicolor/128x128/apps/mypackage.png

    # Install man page
    install -Dm644 docs/mypackage.1 \
        $DESTDIR/usr/share/man/man1/mypackage.1

    # Install license
    install -Dm644 LICENSE \
        $DESTDIR/usr/share/licenses/${pkgname}/LICENSE
}
```

## Testing Templates

```bash
# Lint template
./xbps-src lint mypackage

# Show build plan
./xbps-src show-build-deps mypackage

# Build in clean chroot
./xbps-src pkg mypackage

# Build with verbose output
./xbps-src -v pkg mypackage

# Build for different architecture
./xbps-src -a aarch64 pkg mypackage

# Build and install locally
./xbps-src pkg mypackage && xi mypackage

# Clean build directory
./xbps-src clean mypackage

# Clean everything
./xbps-src clean-all
```

## Submitting to void-packages

1. Fork void-packages on GitHub
2. Create branch: `git checkout -b mypackage`
3. Add template to `srcpkgs/mypackage/`
4. Test build: `./xbps-src pkg mypackage`
5. Run lint: `./xbps-src lint mypackage`
6. Commit: `git add srcpkgs/mypackage && git commit -m "mypackage: new package 1.0.0"`
7. Push and create PR

## Template Checklist

- [ ] `pkgname` follows naming conventions (lowercase, no special chars except -_.)
- [ ] `version` matches upstream exactly
- [ ] `revision` starts at 1
- [ ] `fetch` URL is accessible and stable
- [ ] `checksum` is correct SHA256
- [ ] `license` uses valid SPDX identifier
- [ ] `depends` only includes runtime requirements
- [ ] `build_depends` only includes build-time requirements
- [ ] `hostmakedepends` only includes host tools
- [ ] `build_style` matches project build system
- [ ] `do_install` installs to `$DESTDIR` correctly
- [ ] No files installed outside `$DESTDIR`
- [ ] License file installed to `/usr/share/licenses/$pkgname/`
- [ ] Man pages in `/usr/share/man/`
- [ ] Desktop files in `/usr/share/applications/`
- [ ] Icons in `/usr/share/icons/hicolor/`
- [ ] Services in `/etc/sv/` with proper run script
- [ ] Configuration files in `/etc/` marked with `preserves` or `conf_files`
- [ ] `./xbps-src lint` passes
- [ ] `./xbps-src pkg` builds successfully
- [ ] Package installs and works correctly

## Advanced Topics

### Cross-Compilation

```bash
# Template handles cross-compilation via environment
configure_args+=" --host=${XBPS_TRIPLET} --build=${MACHTYPE}"
make_args+=" CC=${CC} CXX=${CXX} AR=${AR} RANLIB=${RANLIB} STRIP=${STRIP}"
```

### Bootstrapping

For packages needed to build the build system:

```bash
# In void-packages/srcpkgs/pkgname/template
bootstrap=stage1  # or stage2, stage3
```

### Restricted Packages

For non-free/proprietary packages:

```bash
# In template
license="custom:proprietary"
# Or specific license
license="custom:EULA"

# Place in nonfree repository
# void-packages/srcpkgs/nonfree/mypackage/
```

### Debug Packages

Automatic debug symbol packages:

```bash
# Enable in template
debug_packages=yes

# Or globally in xbps-src.conf
DEBUG_PACKAGES=yes
```

### Python Packages

```bash
# For Python packages using pip/pyproject.toml
build_style=python3
# Or for newer pyproject.toml based
do_build() {
    python -m build --wheel --no-isolation
}
do_install() {
    pip install --root=$DESTDIR --prefix=/usr dist/*.whl
}
```

### Node.js Packages

```bash
build_style=nodejs
# Or manual
do_build() {
    npm ci --production=false
    npm run build
}
do_install() {
    npm pack
    npm install -g --prefix $DESTDIR/usr *.tgz
}
```

### Go Packages

```bash
build_style=go
# Module path
go_import_path=github.com/user/repo
# Or manual
do_build() {
    go build -ldflags="-s -w" -o ${pkgname} ./cmd/${pkgname}
}
do_install() {
    install -Dm755 ${pkgname} $DESTDIR/usr/bin/${pkgname}
}
```

## Troubleshooting

### Fetch Fails
```bash
# Check URL
curl -I $fetch

# Update checksum
./xbps-src fetch mypackage
# Copies new checksum to clipboard/template
```

### Build Fails
```bash
# Check build log
cat builddir/mypackage-*/build.log

# Enter chroot for debugging
./xbps-src chroot mypackage
# Inside chroot:
cd /builddir/mypackage-*
# Run commands manually
```

### Missing Dependencies
```bash
# Check what's missing
./xbps-src show-build-deps mypackage

# Add to build_depends or hostmakedepends
```

### Test Failures
```bash
# Disable tests temporarily
do_check() { :; }

# Or skip check phase
./xbps-src -I pkg mypackage  # -I = ignore check
```

### Package Too Large
```bash
# Split into subpackages
subpackages="
  mypackage-libs:usr/lib/libfoo.so.*
  mypackage-devel:usr/include usr/lib/pkgconfig
  mypackage-data:usr/share/mypackage
"
```

## Resources

- [void-packages CONTRIBUTING.md](https://github.com/void-linux/void-packages/blob/master/CONTRIBUTING.md)
- [xbps-src manual](https://man.voidlinux.org/xbps-src.1.html)
- [template(5) manual](https://man.voidlinux.org/template.5.html)
- [RUSTOS Package Development](../tutorials/04-package-development.md)
- [Void Linux Package Template Guidelines](https://docs.voidlinux.org/contributing/package-guidelines.html)

---

*Last Updated: 2026-12-08*
*Version: 1.0*