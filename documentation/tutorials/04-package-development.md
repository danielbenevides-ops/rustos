# RUSTOS Package Development — Video Tutorial Script (15 min)

---

## Metadata
- **Title:** Building RUSTOS Packages with xbps-src — From Template to Repository
- **Duration:** 15 minutes
- **Target Audience:** Developers wanting to package software for RUSTOS
- **Prerequisites:** RUSTOS installed, basic shell knowledge, git
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–1:30 | Intro & xbps-src Bootstrap |
| 1:30–3:30 | Template Structure Deep Dive |
| 3:30–6:00 | Build Functions (do_build, do_install, etc.) |
| 6:00–8:00 | Subpackages & Split Packages |
| 8:00–10:30 | Cross-Compilation |
| 10:30–12:30 | Linting, Testing & CI |
| 12:30–14:00 | Publishing to Repository |
| 14:00–15:00 | Advanced Tips & Workflow |

---

## Segment 1: Introduction & xbps-src Bootstrap (0:00–1:30)

### Narration
> "xbps-src is the RUSTOS/Void Linux package builder. It compiles from source in isolated chroots, produces binary `.xbps` packages, and handles dependencies automatically. Unlike AUR or PPAs, every package builds reproducibly in a clean environment. Let's bootstrap the build system."

### Screen Recording Cues
- [ ] Clone xbps-src (RUSTOS fork)
- [ ] Run `./xbps-src bootstrap` — show download, compile toolchain
- [ ] Show `masterdir` structure after bootstrap
- [ ] Explain `hostdir`, `masterdir`, `ccache` directories

### Commands to Run
```bash
# Clone RUSTOS xbps-src (includes rustos templates)
git clone https://github.com/rustos/xbps-src-rust.git ~/xbps-src
cd ~/xbps-src

# Bootstrap (downloads/compiles toolchain — 5-15 min)
./xbps-src bootstrap

# Show structure
tree -L 2 ~/xbps-src
```

### Expected Output
```
# ./xbps-src bootstrap
[*] Bootstrapping xbps-src...
[*] Downloading bootstrap tarball...
[*] Extracting bootstrap...
[*] Installing base packages...
[*] Compiling toolchain (gcc, binutils, musl, clang, rust)...
[*] Bootstrap complete!
[*] Masterdir: /home/user/xbps-src/masterdir
[*] Hostdir: /home/user/xbps-src/hostdir

# tree -L 2 ~/xbps-src
/home/user/xbps-src
├── bootstrap-hooks
├── builddir
├── distfiles
├── etc
│   ├── conf
│   └── xbps.d
├── hostdir
│   ├── bin
│   ├── lib
│   └── ...
├── masterdir
│   ├── bin -> /hostdir/bin
│   ├── etc
│   ├── lib
│   ├── usr
│   └── var
├── templates
│   └── ... (package templates)
├── xbps-src
└── zzz.conf
```

### Troubleshooting Tips
- **Bootstrap fails:** Check disk space (need ~10GB), internet connection
- **Rust compilation slow:** Enable ccache: `export XBPS_CCACHE=yes` before bootstrap
- **Permission denied:** Don't run as root — xbps-src uses user namespaces
- **Old bootstrap:** `./xbps-src clean && ./xbps-src bootstrap` to refresh

---

## Segment 2: Template Structure Deep Dive (1:30–3:30)

### Narration
> "Every package is a `template` file — a shell script with metadata and build instructions. Templates live in `templates/<category>/<pkgname>/template`. Let's dissect a real template: `rustos-coreutils`."

### Screen Recording Cues
- [ ] Show template directory structure
- [ ] Open `template` file
- [ ] Explain each field: `pkgname`, `version`, `revision`, `archs`, `maintainer`, `license`, `short_desc`, `homepage`, `checksum`, `distfiles`, `build_deps`, `run_deps`, `provides`, `conflicts`
- [ ] Show `do_build()`, `do_install()`, `do_check()` functions

### Commands to Run
```bash
# View a template
cat ~/xbps-src/templates/rustos-coreutils/template

# Create new template skeleton
./xbps-src new rustos-hello 1.0.0
# Or manually:
mkdir -p ~/xbps-src/templates/rustos-hello
cat > ~/xbps-src/templates/rustos-hello/template << 'EOF'
# Template fields here...
EOF
```

### Expected Output — Template Fields
```bash
# ~/xbps-src/templates/rustos-coreutils/template
pkgname=rustos-coreutils
version=0.1.0
revision=1
archs="x86_64 aarch64"
maintainer="RUSTOS Team <team@rustos.org>"
license="MIT OR Apache-2.0"
short_desc="Rust implementations of GNU coreutils"
homepage="https://github.com/rustos/coreutils"

# Source
distfiles="https://github.com/rustos/coreutils/archive/v${version}.tar.gz"
checksum="sha256:abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890"

# Dependencies
build_deps="rust cargo"
run_deps="musl"

# Build options
build_style="cargo"
# build_style="make" for Makefile projects
# build_style="meson" for Meson
# build_style="cmake" for CMake
# build_style="gnu-configure" for autotools

# Provides/conflicts
provides="coreutils"
conflicts="coreutils"

# Build functions (optional — build_style handles most)
# do_build() { ... }
# do_install() { ... }
# do_check() { cargo test }
```

### Expected Output — Template Categories
```
# ls ~/xbps-src/templates/
rustos-base
rustos-shell
rustos-network-tools
rustos-login-tools
rustos-libc
rustos-init
rustos-fs-tools
rustos-coreutils
rustos-compression
rustos-archive
base-files
...
```

### Troubleshooting Tips
- **Template not found:** Check category directory exists and template file is named `template` (no extension)
- **Checksum mismatch:** Run `./xbps-src checksum rustos-hello` to auto-generate
- **Architecture not supported:** Add `archs="x86_64 aarch64"` or `archs="*"` for noarch
- **Missing build_deps:** xbps-src installs them automatically in build chroot

---

## Segment 3: Build Functions (3:30–6:00)

### Narration
> "The `build_style` handles standard builds, but custom logic goes in `do_build()`, `do_install()`, `do_check()`, `pre_build()`, `post_install()`, etc. We'll cover each hook and show a complex example: packaging a Rust project with custom features."

### Screen Recording Cues
- [ ] Show build hooks in order: `pre_build` → `do_build` → `do_check` → `do_install` → `post_install`
- [ ] Demonstrate `build_style="cargo"` with custom `do_build()` for feature flags
- [ ] Show `do_install()` copying binaries, man pages, completions
- [ ] Show `post_install()` for systemd/runit services, user/group creation

### Commands to Run
```bash
# Build a package (shows all hooks)
./xbps-src pkg rustos-hello

# Build with verbose output
./xbps-src -v pkg rustos-hello

# Run specific phase
./xbps-src build rustos-hello      # pre_build + do_build
./xbps-src check rustos-hello      # do_check
./xbps-src install rustos-hello    # do_install (into masterdir)
```

### Expected Output — Build Hooks
```bash
# Hook execution order (from xbps-src source)
1. pre_pkg()           # Setup, verify distfiles
2. pre_build()         # Patch, autoreconf, etc.
3. do_build()          # Actual compilation
4. do_check()          # Run tests (optional)
5. do_install()        # Install to $DESTDIR
6. post_install()      # Triggers, services, users
7. post_pkg()          # Create .xbps package
8. pkg_post_install()  # After package installed on target
```

### Expected Output — Complex Template Example
```bash
# ~/xbps-src/templates/rustos-fancy/template
pkgname=rustos-fancy
version=2.1.0
revision=1
archs="x86_64 aarch64"
build_style="cargo"

# Cargo-specific variables
cargo_crate="fancy-tool"
cargo_features="cli tui network"
cargo_locked=true

# Custom build: enable extra features
do_build() {
    # build_style=cargo runs cargo build --release --locked by default
    # Override to add custom flags
    cargo build --release --locked --features "cli tui network dbus"
}

# Custom install: add completions, man pages
do_install() {
    # Default cargo install puts binary in $DESTDIR/usr/bin
    # Add extras:
    vbin target/release/fancy-tool

    # Shell completions
    mkdir -p ${DESTDIR}/usr/share/bash-completion/completions
    target/release/fancy-tool --generate-completion bash > \
        ${DESTDIR}/usr/share/bash-completion/completions/fancy-tool

    mkdir -p ${DESTDIR}/usr/share/fish/vendor_completions.d
    target/release/fancy-tool --generate-completion fish > \
        ${DESTDIR}/usr/share/fish/vendor_completions.d/fancy-tool.fish

    mkdir -p ${DESTDIR}/usr/share/zsh/site-functions
    target/release/fancy-tool --generate-completion zsh > \
        ${DESTDIR}/usr/share/zsh/site-functions/_fancy-tool

    # Man page
    mkdir -p ${DESTDIR}/usr/share/man/man1
    cp docs/fancy-tool.1 ${DESTDIR}/usr/share/man/man1/
}

# Post-install: register MIME types, update caches
post_install() {
    update-mime-database /usr/share/mime >/dev/null 2>&1 || true
    update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
}

# Post-remove: clean up
post_remove() {
    update-mime-database /usr/share/mime >/dev/null 2>&1 || true
    update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
}
```

### Expected Output — Build Log
```
# ./xbps-src pkg rustos-fancy
[*] Building rustos-fancy-2.1.0_1...
[*] Using build style: cargo
[*] pre_build: applying patches...
[*] do_build: cargo build --release --locked --features "cli tui network dbus"
    Compiling fancy-tool v2.1.0
    Finished release [optimized] in 45.2s
[*] do_check: cargo test --locked
    running 12 tests
    test result: ok. 12 passed
[*] do_install: installing to /home/user/xbps-src/masterdir/destdir/rustos-fancy-2.1.0_1
[*] post_install: running triggers...
[*] Creating package rustos-fancy-2.1.0_1.xbps...
[*] Package created: /home/user/xbps-src/hostdir/binpkgs/rustos-fancy-2.1.0_1.xbps
```

### Troubleshooting Tips
- **Build fails in do_build:** Run `./xbps-src shell rustos-fancy` to enter build chroot and debug
- **Tests fail:** Set `do_check() { : }` to skip, or fix upstream
- **Files not in package:** Check `$DESTDIR` prefix in do_install — never use absolute paths
- **Cargo offline:** Set `cargo_locked=true` and ensure `Cargo.lock` in distfiles

---

## Segment 4: Subpackages & Split Packages (6:00–8:00)

### Narration
> "Large projects often need split packages: main, -devel, -doc, -common, -gui. xbps-src supports subpackages via `subpackages=` array. Each subpackage gets its own `do_install_<subpkg>()` function. Let's split a library + tools + docs."

### Screen Recording Cues
- [ ] Show template with `subpackages="rustos-lib-devel rustos-lib-docs rustos-tools"`
- [ ] Show `do_install_rustos_lib_devel()`, `do_install_rustos_lib_docs()`, `do_install_rustos_tools()`
- [ ] Build: `./xbps-src pkg rustos-lib`
- [ ] Show output: multiple `.xbps` files created
- [ ] Install subpackages: `sudo xbps-install rustos-lib-devel`

### Commands to Run
```bash
# Build package with subpackages
./xbps-src pkg rustos-lib

# List generated packages
ls ~/xbps-src/hostdir/binpkgs/rustos-lib*

# Install specific subpackage
sudo xbps-install rustos-lib-devel
```

### Expected Output — Subpackage Template
```bash
# ~/xbps-src/templates/rustos-lib/template
pkgname=rustos-lib
version=1.5.0
revision=1
archs="x86_64 aarch64"
build_style="cargo"
cargo_crate="rustos-lib"

# Subpackages
subpackages="
    rustos-lib-devel:devel
    rustos-lib-docs:doc
    rustos-tools:tools
"

# Main package: shared library only
do_install() {
    vlib librustos.so.*
    vman usr/share/man/man3/*.3
}

# Devel subpackage: headers, static libs, pkg-config
do_install_rustos_lib_devel() {
    vinclude usr/include/rustos
    vlib usr/lib/librustos.a
    vlib usr/lib/librustos.so
    vfile usr/lib/pkgconfig/rustos.pc
}

# Docs subpackage: HTML docs, examples
do_install_rustos_lib_docs() {
    vdoc usr/share/doc/rustos-lib
    vfile usr/share/doc/rustos-lib/examples/*
}

# Tools subpackage: CLI binaries
do_install_rustos_tools() {
    vbin usr/bin/rustos-cli
    vbin usr/bin/rustos-daemon
    vman usr/share/man/man1/rustos-*.1
}
```

### Expected Output — Build Result
```
# ./xbps-src pkg rustos-lib
[*] Building rustos-lib-1.5.0_1...
...
[*] Creating subpackage rustos-lib-devel-1.5.0_1...
[*] Creating subpackage rustos-lib-docs-1.5.0_1...
[*] Creating subpackage rustos-tools-1.5.0_1...
[*] Package created: /home/user/xbps-src/hostdir/binpkgs/rustos-lib-1.5.0_1.xbps
[*] Package created: /home/user/xbps-src/hostdir/binpkgs/rustos-lib-devel-1.5.0_1.xbps
[*] Package created: /home/user/xbps-src/hostdir/binpkgs/rustos-lib-docs-1.5.0_1.xbps
[*] Package created: /home/user/xbps-src/hostdir/binpkgs/rustos-tools-1.5.0_1.xbps

# ls ~/xbps-src/hostdir/binpkgs/rustos-lib*
rustos-lib-1.5.0_1.xbps
rustos-lib-devel-1.5.0_1.xbps
rustos-lib-docs-1.5.0_1.xbps
rustos-tools-1.5.0_1.xbps
```

### Troubleshooting Tips
- **Subpackage not created:** Check `subpackages=` syntax — format is `name:type` where type is `devel`, `doc`, `tools`, `common`, or custom
- **Files in wrong subpackage:** Use `vbin`, `vlib`, `vinclude`, `vdoc`, `vfile` helpers — they move files from main to subpackage
- **Dependency between subpackages:** Declare in template: `run_deps_rustos_lib_devel="rustos-lib=${version}"`
- **Virtual packages:** Use `provides="rustos-lib-devel"` in another package for alternatives

---

## Segment 5: Cross-Compilation (8:00–10:30)

### Narration
> "xbps-src excels at cross-compilation. Build aarch64 packages on x86_64, or vice versa. We'll set up aarch64 target, install cross-toolchain, and build RUSTOS packages for Raspberry Pi."

### Screen Recording Cues
- [ ] Show `./xbps-src -a aarch64 bootstrap` (or use prebuilt bootstrap)
- [ ] Show `./xbps-src -a aarch64 pkg rustos-hello`
- [ ] Show cross-compiled binary: `file hostdir/binpkgs/rustos-hello-*.xbps`
- [ ] Demonstrate Rust cross-compilation with `cargo` build_style
- [ ] Show QEMU user-mode for running aarch64 tests on x86_64

### Commands to Run
```bash
# Bootstrap aarch64 (downloads prebuilt bootstrap if available)
./xbps-src -a aarch64 bootstrap

# Or install cross-toolchain manually
sudo xbps-install cross-aarch64-musl-linux-gnu

# Build for aarch64
./xbps-src -a aarch64 pkg rustos-hello

# Verify architecture
file ~/xbps-src/hostdir/binpkgs/rustos-hello-1.0.0_1.aarch64.xbps

# Run aarch64 binary via QEMU (in chroot)
./xbps-src -a aarch64 shell rustos-hello
# Inside chroot:
qemu-aarch64 /usr/bin/rustos-hello
```

### Expected Output
```
# ./xbps-src -a aarch64 bootstrap
[*] Bootstrapping for aarch64...
[*] Downloading aarch64 bootstrap...
[*] Bootstrap complete!

# ./xbps-src -a aarch64 pkg rustos-hello
[*] Building rustos-hello-1.0.0_1 for aarch64...
[*] Using build style: cargo
[*] do_build: cargo build --release --target aarch64-unknown-linux-musl
    Compiling rustos-hello v1.0.0
    Finished release [optimized] in 38.5s
[*] Package created: /home/user/xbps-src/hostdir/binpkgs/rustos-hello-1.0.0_1.aarch64.xbps

# file hostdir/binpkgs/rustos-hello-1.0.0_1.aarch64.xbps
hostdir/binpkgs/rustos-hello-1.0.0_1.aarch64.xbps: XBPS package, version 1, aarch64
```

### Expected Output — Cross-Compile Template Config
```bash
# For Rust projects — cross-compilation is automatic with build_style=cargo
# xbps-src sets CARGO_BUILD_TARGET based on -a flag

# For C/C++ — set cross-compile flags
build_style="meson"
meson_cross_file="aarch64-linux-musl"

# Or gnu-configure
build_style="gnu-configure"
configure_args="--host=aarch64-linux-musl --target=aarch64-linux-musl"
```

### Troubleshooting Tips
- **QEMU not found:** `sudo xbps-install qemu-user-static` and register: `./xbps-src -a aarch64 bootstrap`
- **Rust target missing:** `rustup target add aarch64-unknown-linux-musl` (in host, xbps-src handles in chroot)
- **Linker errors:** Ensure cross-binutils installed: `cross-aarch64-musl-linux-gnu`
- **Test failures:** Cross-tests need QEMU — disable with `do_check() { : }` if not critical
- **Bootstrap unavailable:** Build native first, then `./xbps-src -a aarch64 bootstrap-update`

---

## Segment 6: Linting, Testing & CI (10:30–12:30)

### Narration
> "Before submitting packages, run linting and tests. xbps-src has built-in `lint` command. We'll also set up GitHub Actions CI to build and test on every push."

### Screen Recording Cues
- [ ] Run `./xbps-src lint rustos-hello`
- [ ] Show lint output: missing license, checksum format, version format
- [ ] Run `./xbps-src check rustos-hello` (runs do_check)
- [ ] Show GitHub Actions workflow file
- [ ] Demonstrate CI run on GitHub

### Commands to Run
```bash
# Lint template
./xbps-src lint rustos-hello

# Run tests
./xbps-src check rustos-hello

# Full build + lint
./xbps-src -v pkg rustos-hello
```

### Expected Output — Lint
```
# ./xbps-src lint rustos-hello
[*] Linting rustos-hello-1.0.0_1...
[*] Checking template syntax...
[*] Checking pkgname format...
[*] Checking version format...
[*] Checking revision...
[*] Checking checksum...
[*] Checking license...
[!] Warning: license should be SPDX identifier (use "MIT" not "MIT License")
[*] Checking dependencies...
[*] Checking build_style...
[*] Checking for common issues...
[!] Warning: no do_check() defined — consider adding tests
[*] Lint complete: 0 errors, 2 warnings
```

### Expected Output — GitHub Actions CI
```yaml
# .github/workflows/xbps-src.yml
name: xbps-src CI

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  build:
    runs-on: ubuntu-latest
    strategy:
      matrix:
        arch: [x86_64, aarch64]
    steps:
      - uses: actions/checkout@v4

      - name: Setup xbps-src
        run: |
          git clone https://github.com/rustos/xbps-src-rust.git xbps-src
          cd xbps-src
          ./xbps-src bootstrap

      - name: Build package
        run: |
          cd xbps-src
          ./xbps-src -a ${{ matrix.arch }} pkg rustos-hello

      - name: Lint
        run: |
          cd xbps-src
          ./xbps-src lint rustos-hello

      - name: Upload artifacts
        uses: actions/upload-artifact@v4
        with:
          name: packages-${{ matrix.arch }}
          path: xbps-src/hostdir/binpkgs/*.xbps
```

### Troubleshooting Tips
- **Lint false positives:** Some warnings are style-only — fix if possible, document if intentional
- **CI timeout:** Bootstrap caches — use GitHub Actions cache for `~/xbps-src/hostdir` and `~/xbps-src/masterdir`
- **Cross-compile CI:** Use `runs-on: ubuntu-latest` with QEMU for aarch64, or self-hosted ARM runners
- **Secret tokens:** Never put repo keys in CI — use GitHub Environments with protected secrets

---

## Segment 7: Publishing to Repository (12:30–14:00)

### Narration
> "Built packages go to `hostdir/binpkgs/`. To make a repository, run `xbps-rindex` to create repodata. We'll create a local repo, sign packages, and configure RUSTOS to use it."

### Screen Recording Cues
- [ ] Show `hostdir/binpkgs/` contents
- [ ] Run `xbps-rindex -a hostdir/binpkgs/*.xbps`
- [ ] Show generated `repodata` file
- [ ] Sign packages: `xbps-sign -s -k key.pem hostdir/binpkgs/*.xbps`
- [ ] Configure local repo in `/etc/xbps.d/99-local.conf`
- [ ] Install from local repo: `sudo xbps-install -R file:///home/user/xbps-src/hostdir/binpkgs rustos-hello`

### Commands to Run
```bash
# Create repository index
xbps-rindex -a ~/xbps-src/hostdir/binpkgs/*.xbps

# Sign packages (generate key first: xbps-sign -g)
xbps-sign -g  # generates key.pem, key.pub
xbps-sign -s -k key.pem ~/xbps-src/hostdir/binpkgs/*.xbps

# Verify signature
xbps-sign -v -k key.pub ~/xbps-src/hostdir/binpkgs/*.xbps

# Configure local repo
echo "repository=file:///home/user/xbps-src/hostdir/binpkgs" | sudo tee /etc/xbps.d/99-local.conf

# Sync and install
sudo xbps-install -S
sudo xbps-install rustos-hello
```

### Expected Output
```
# xbps-rindex -a hostdir/binpkgs/*.xbps
[*] Adding 4 packages to repository...
[*] Repository index created: hostdir/binpkgs/repodata

# xbps-sign -g
[*] Generating RSA key pair...
[*] Private key: key.pem
[*] Public key: key.pub

# xbps-sign -s -k key.pem hostdir/binpkgs/*.xbps
[*] Signing 4 packages...
[*] Done.

# sudo xbps-install -S
[*] Updating `file:///home/user/xbps-src/hostdir/binpkgs/repodata' ...
[*] Updated `file:///home/user/xbps-src/hostdir/binpkgs/repodata' (4 packages)

# sudo xbps-install rustos-hello
[*] Installing rustos-hello-1.0.0_1 ...
[*] rustos-hello-1.0.0_1: extracting files...
[*] rustos-hello-1.0.0_1: registering package...
```

### Troubleshooting Tips
- **Repo not found:** Ensure `repodata` file exists in repo directory
- **Signature verification failed:** Distribute `key.pub` to target machines: `sudo cp key.pub /etc/xbps/keys/local.pub`
- **Dependency resolution:** Local repo must contain all deps — use `xbps-rindex -a` with all packages
- **Version conflicts:** Local repo priority — rename `99-local.conf` to `00-local.conf` for highest priority

---

## Segment 8: Advanced Tips & Workflow (14:00–15:00)

### Narration
> "Let's wrap up with pro workflows: incremental builds, dirty builds for debugging, bulk builds, and contributing upstream."

### Screen Recording Cues
- [ ] Show `./xbps-src -b` (keep build dir) for debugging
- [ ] Show `./xbps-src -c` (clean) vs `./xbps-src -C` (clean all)
- [ ] Show bulk build: `./xbps-src bulk rustos-*`
- [ ] Show `./xbps-src update-check rustos-hello` for upstream version check
- [ ] Show contributing to RUSTOS templates repo

### Commands to Run
```bash
# Keep build directory after failure (for debugging)
./xbps-src -b pkg rustos-hello
# Then: ./xbps-src shell rustos-hello  # enters build chroot

# Clean specific package
./xbps-src clean rustos-hello

# Clean all (nuclear)
./xbps-src clean

# Bulk build multiple packages
./xbps-src bulk rustos-coreutils rustos-shell rustos-init

# Check for upstream updates
./xbps-src update-check rustos-hello

# Show build dependencies graph
./xbps-src show-build-deps rustos-hello
./xbps-src show-run-deps rustos-hello
```

### Expected Output
```
# ./xbps-src update-check rustos-hello
[*] Checking for updates to rustos-hello...
[*] Current version: 1.0.0
[*] Latest upstream: 1.1.0
[*] Update available!

# ./xbps-src show-build-deps rustos-hello
rust
cargo
```

### Troubleshooting Tips
- **Incremental builds:** `-b` keeps `builddir/` — re-run `do_build` only with `./xbps-src build rustos-hello`
- **Dirty chroot:** `./xbps-src shell` gives interactive shell in build env — inspect, modify, re-build
- **Bulk build failures:** Use `./xbps-src bulk -f` to continue on failure
- **Contributing:** Fork `rustos/xbps-src-rust`, add template, run `./xbps-src pkg`, submit PR

---

## Post-Video Resources

### Links to Show in Description
- xbps-src Manual: https://github.com/void-linux/xbps-src/blob/master/Manual.md
- RUSTOS Templates Repo: https://github.com/rustos/xbps-src-rust
- Template Style Guide: https://docs.rustos.org/package-style-guide
- xbps Package Spec: https://github.com/void-linux/xbps/blob/master/docs/xbps-pkg-format.txt
- Cross-compilation Guide: https://docs.rustos.org/cross-compilation
- CI/CD Examples: https://github.com/rustos/xbps-src-rust/tree/main/.github/workflows

### Common Issues FAQ
1. **"Template not found"** — Check `templates/<category>/<pkgname>/template` exists and category dir is in `xbps-src`
2. **"Checksum mismatch"** — Run `./xbps-src checksum <pkg>` to regenerate
3. **"Build fails in chroot"** — Use `./xbps-src -b shell <pkg>` to debug interactively
4. **"Cross-compile linker errors"** — Ensure `cross-<target>` package installed on host
5. **"Subpackage empty"** — Use `vbin`, `vlib`, `vinclude`, `vdoc`, `vfile` helpers in `do_install_<subpkg>()`

---

## Production Notes
- **B-roll:** Terminal recording of full build process (sped up)
- **Graphics:** Diagram of xbps-src directory layout (masterdir, hostdir, builddir)
- **Callouts:** "🔑 Sign your packages!" on signing segment
- **Chapters:** YouTube timestamps per build phase
- **Thumbnail:** "Build RUSTOS Packages" + terminal + package box + Rust logo