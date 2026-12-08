% TEMPLATE(5) RUSTOS Manual | TEMPLATE(5)
% RUSTOS Project
% December 2026

# NAME

template - xbps-src package template format

# DESCRIPTION

An xbps-src template is a shell script fragment that defines how to build a package. It is sourced by xbps-src during the build process. Templates are located in `srcpkgs/<pkgname>/template` within the void-packages repository.

# FILE LOCATION

**void-packages/srcpkgs/<pkgname>/template**
: Package template file.

**void-packages/srcpkgs/<pkgname>/**
: Package directory (may contain patches, files/, etc.)

# VARIABLES

## Required

**pkgname**
: Package name (lowercase, alphanumeric, hyphen, underscore, period).

**version**
: Upstream version string.

**revision**
: Package revision (integer, default: 1). Increment for packaging changes.

**fetch**
: URL to download source tarball. Supports:
  - `https://`, `http://`, `ftp://`
  - `git+https://`, `git+ssh://` (for git repos)
  - `hg+https://` (for mercurial)
  - `cvs+...` (for CVS)

**checksum**
: SHA256 checksum of fetched source. Format: `sha256:hexdigest`. For multiple files, use array format (see below).

## Optional - Metadata

**maintainer**
: Maintainer name and email: `"Name <email@domain.com>"`

**license**
: SPDX license identifier(s). Multiple: `license="MIT AND GPL-2.0"`

**short_desc**
: One-line description (max 80 chars).

**long_desc**
: Multi-line description (here-doc or quoted).

**homepage**
: Upstream project URL.

**architecture**
: Target architectures: `all`, `x86_64`, `aarch64`, `riscv64`, or space-separated list.

**build_style**
: Build system template (see BUILD STYLES below).

## Optional - Dependencies

**depends**
: Runtime dependencies (space-separated pkgname list).

**build_depends**
: Build-time dependencies (space-separated).

**hostmakedepends**
: Build tools needed on host (space-separated). E.g., `pkg-config`, `autoconf`, `cmake`.

**rundepts**
: Alias for depends.

**builddeps**
: Alias for build_depends.

## Optional - Build Control

**configure_args**
: Extra arguments for configure script.

**make_args**
: Extra arguments for make.

**make_install_args**
: Extra arguments for make install.

**cmake_args**
: Extra arguments for cmake.

**meson_args**
: Extra arguments for meson.

**cargo_args**
: Extra arguments for cargo.

**go_args**
: Extra arguments for go build.

**python_args**
: Extra arguments for python setup.py/pip.

**noextract**
: Space-separated list of files not to extract from fetch.

**noverify**
: Skip checksum verification (not recommended).

**distfiles**
: Additional files to download (space-separated URLs).

**distfiles_checksums**
: Checksums for distfiles (same format as checksum).

**patches**
: Patch files to apply (relative to template dir, space-separated).

**wrksrc**
: Source subdirectory after extraction (default: `${pkgname}-${version}`).

**builddir**
: Build directory (default: same as wrksrc).

**skip_pkg**
: Set to non-empty to skip building this package.

**broken**
: Set to reason if package is known broken.

## Optional - Files

**preserves**
: Files to preserve on upgrade (space-separated paths, relative to /).

**conf_files**
: Configuration files (auto-detected from /etc, but can be explicit).

**provides**
: Virtual provides (space-separated).

**conflicts**
: Conflicting packages (space-separated).

**replaces**
: Packages replaced by this (space-separated).

**subpackages**
: Subpackage definitions (see SUBPACKAGES below).

# BUILD STYLES

**gnu-configure**
: `./configure && make && make install` (default for autotools)

**cmake**
: `cmake -B build && cmake --build build && cmake --install build`

**meson**
: `meson setup build && meson compile -C build && meson install -C build`

**cargo**
: `cargo build --release && cargo install --path . --root $DESTDIR/usr`

**go**
: `go build -o $pkgname && install -D $pkgname $DESTDIR/usr/bin/$pkgname`

**python**
: `python setup.py build && python setup.py install --root=$DESTDIR --prefix=/usr`

**python3**
: Same as python but with python3.

**perl**
: `perl Makefile.PL && make && make install DESTDIR=$DESTDIR`

**ruby**
: `gem build *.gemspec && gem install --install-dir $DESTDIR/usr/lib/ruby/gems/* *.gem`

**nodejs**
: `npm install && npm pack && npm install -g --prefix $DESTDIR/usr *.tgz`

**rust**
: Alias for cargo.

**make**
: `make && make install DESTDIR=$DESTDIR`

**none**
: No default build steps. Implement do_build() and do_install().

**meta**
: Meta-package (no build, only dependencies).

**binary**
: Pre-compiled binary package (extract and repackage).

# FUNCTIONS

Templates can override these functions:

**do_fetch()**
: Custom fetch logic (default: download fetch URL).

**do_extract()**
: Custom extraction (default: tar/xz/gzip/bzip2).

**do_patch()**
: Custom patching (default: apply patches from patches variable).

**do_configure()**
: Custom configure step.

**do_build()**
: Custom build step.

**do_check()**
: Custom test step (run after build).

**do_install()**
: Custom install step (default: make install).

**post_install()**
: Run after package installation (in chroot).

**pre_remove()**
: Run before package removal.

**post_remove()**
: Run after package removal.

# SUBPACKAGES

**subpackages** variable defines split packages:

```bash
subpackages="
  pkgname-libs:usr/lib/libfoo.so.*
  pkgname-devel:usr/include usr/lib/pkgconfig usr/lib/libfoo.so
  pkgname-doc:usr/share/doc/foo
  pkgname-common:usr/share/foo
"
```

Format: `subpkgname:path1 path2...`

Each subpackage gets its own .xbps file. The main package is `pkgname`.

# EXAMPLE

## Simple GNU Package

```bash
# void-packages/srcpkgs/hello/template
pkgname=hello
version=2.12.1
revision=1
fetch=https://ftp.gnu.org/gnu/hello/hello-${version}.tar.gz
checksum=sha256:cf04af8627c6c2a461a1a7f0e0d5a3b3
maintainer="John Doe <john@example.com>"
license="GPL-3.0-or-later"
short_desc="GNU Hello program"
long_desc="The classic 'Hello, World!' program from GNU."
homepage="https://www.gnu.org/software/hello/"
depends="glibc"
build_style=gnu-configure
```

## CMake Package

```bash
# void-packages/srcpkgs/myapp/template
pkgname=myapp
version=1.0.0
revision=1
fetch=https://github.com/user/myapp/archive/v${version}.tar.gz
checksum=sha256:abc123...
maintainer="Jane Smith <jane@example.com>"
license="MIT"
short_desc="My C++ application"
homepage="https://github.com/user/myapp"
depends="glibc gcc-libs"
build_depends="cmake"
build_style=cmake
cmake_args="-DBUILD_TESTS=OFF"
```

## Cargo (Rust) Package

```bash
# void-packages/srcpkgs/ripgrep/template
pkgname=ripgrep
version=14.1.0
revision=1
fetch=https://github.com/BurntSushi/ripgrep/archive/${version}.tar.gz
checksum=sha256:...
maintainer="Rust Maintainer <rust@example.com>"
license="MIT AND Unlicense"
short_desc="Fast line-oriented search tool"
homepage="https://github.com/BurntSushi/ripgrep"
depends="gcc-libs"
build_depends="cargo"
build_style=cargo
```

## Meta Package

```bash
# void-packages/srcpkgs/base-devel/template
pkgname=base-devel
version=1.0
revision=1
maintainer="Void Linux <void@example.com>"
license="MIT"
short_desc="Base development tools"
depends="binutils clang coreutils diffutils findutils gcc gzip make patch sed"
build_style=meta
```

# ENVIRONMENT VARIABLES (in build)

**XBPS_CROSS_BASE**
: Cross-compilation sysroot.

**XBPS_TARGET_MACHINE**
: Target machine triplet.

**XBPS_TRIPLET**
: Target triplet (e.g., x86_64-unknown-linux-musl).

**CC**, **CXX**, **LD**, **AR**, **NM**, **RANLIB**, **STRIP**
: Cross-compilation toolchain.

**CFLAGS**, **CXXFLAGS**, **LDFLAGS**, **CPPFLAGS**
: Compilation flags.

**MAKEFLAGS**
: Parallel make flags.

**DESTDIR**
: Installation root (staging directory).

**PKGDIR**
: Package build directory.

**SRCDIR**
: Source directory.

**WRKSRC**
: Working source directory.

# SEE ALSO

xbps-src(1), xbps-create(1), xbps-rindex(1), xbps.d(5)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024