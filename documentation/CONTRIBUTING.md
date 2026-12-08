# Contributing to RUSTOS

Thank you for your interest in contributing to RUSTOS! This guide covers how to contribute to the RUSTOS distribution, including packages, core tools, documentation, and infrastructure.

## Table of Contents

1. [Code of Conduct](#code-of-conduct)
2. [Getting Started](#getting-started)
3. [Contribution Types](#contribution-types)
4. [Package Contributions](#package-contributions)
5. [Core Tool Contributions](#core-tool-contributions)
6. [Documentation Contributions](#documentation-contributions)
7. [ISO Profile Contributions](#iso-profile-contributions)
8. [Development Workflow](#development-workflow)
9. [Testing](#testing)
10. [Pull Request Process](#pull-request-process)
11. [Release Process](#release-process)
12. [Communication Channels](#communication-channels)

---

## Code of Conduct

RUSTOS follows the [Contributor Covenant Code of Conduct](https://www.contributor-covenant.org/version/2/1/code_of_conduct/). By participating, you agree to uphold this code. Report violations to conduct@rustos.org.

---

## Getting Started

### Prerequisites

- **Git** and **GitHub account**
- **Rust toolchain** (stable + nightly for kernel)
- **Podman** or **Docker** for container testing
- **QEMU/KVM** for VM testing
- **Basic Linux administration knowledge**

### Setup Development Environment

```bash
# 1. Fork and clone RUSTOS repositories
gh repo fork rustos/rustos --clone
cd rustos

# 2. Install Rust toolchains
rustup update stable
rustup update nightly
rustup component add rust-src rust-analyzer clippy rustfmt

# 3. Install build dependencies (Arch/Manjaro)
sudo pacman -S base-devel pkg-config qemu-full podman

# Or (Void/RUSTOS)
sudo xbps-install -S base-devel pkg-config qemu podman

# 4. Setup xbps-src for package development
git clone https://github.com/rustos/void-packages
cd void-packages
./xbps-src binary-bootstrap
```

### Repository Overview

| Repository | Purpose |
|------------|---------|
| `rustos/rustos` | Main meta-repo, ISO builder, documentation |
| `rustos/void-packages` | Package templates (fork of void-linux/void-packages) |
| `rustos/xbps-rs` | Pure Rust XBPS library |
| `rustos/runit-rs` | Pure Rust runit implementation |
| `rustos/udev-rs` | Pure Rust udev implementation |
| `rustos/kernel` | Hardened kernel with Rust support |
| `rustos/mkiso-rust` | Rust ISO builder |
| `rustos/installer` | Graphical installer (Calamares modules) |

---

## Contribution Types

### 1. Package Updates & New Packages

**Where**: `rustos/void-packages` (srcpkgs/)

**Process**:
1. Check if package exists in void-packages upstream
2. Create/update template in `srcpkgs/<name>/template`
3. Test build locally
4. Submit PR to rustos/void-packages

### 2. Core Tool Improvements (xbps, runit, udev, etc.)

**Where**: `rustos/xbps-rs`, `rustos/runit-rs`, `rustos/udev-rs`

**Process**:
1. Write Rust code with tests
2. Ensure `cargo test` passes
3. Update API documentation
4. Submit PR to respective repo

### 3. Kernel Development

**Where**: `rustos/kernel`

**Process**:
1. Base on latest linux-hardened
2. Enable Rust-for-Linux configs
3. Test boot on multiple architectures
4. Submit PR with config changes

### 4. Documentation

**Where**: `rustos/rustos/documentation/`

**Process**:
1. Edit Markdown files in `documentation/handbook/`, `migrations/`, etc.
2. For API docs: update Rust doc comments
3. Build and verify locally
4. Submit PR

### 5. ISO Profiles

**Where**: `rustos/rustos/documentation/mkiso-profile-guide.md` + profiles in mkiso-rust

**Process**:
1. Create profile directory with `profile.toml`
2. Test ISO build in VM
3. Submit PR

### 6. Infrastructure/CI

**Where**: `.github/workflows/`, build scripts

**Process**:
1. Modify workflow files
2. Test in fork
3. Submit PR

---

## Package Contributions

### Template Standards

All templates must follow the [xbps Template Writing Guide](PACKAGE_DEVELOPMENT.md) and [template(5)](man/man5/template.5.md).

### Quick Checklist

- [ ] `pkgname` lowercase with hyphens
- [ ] `version` matches upstream exactly
- [ ] `revision` starts at 1, increments on packaging changes
- [ ] `short_desc` < 80 chars, no trailing period
- [ ] `license` uses SPDX identifier
- [ ] `checksum` is sha256, verified
- [ ] `build_depends` includes all build-time deps
- [ ] `run_depends` includes all runtime deps (verify with `ldd`)
- [ ] No bundled libraries (use system libraries)
- [ ] Strips debug symbols in release builds
- [ ] Removes `.a` and `.la` files
- [ ] Installs licenses to `/usr/share/licenses/<pkgname>/`
- [ ] Installs completions, man pages, desktop files
- [ ] Runs tests in `do_check()` if available
- [ ] Works with `-j$(nproc)` parallel builds
- [ ] Cross-compiles cleanly (if applicable)

### Creating a New Package

```bash
# 1. Use xnew helper (from xtools)
cd void-packages
xnew mypackage

# 2. Edit template
$EDITOR srcpkgs/mypackage/template

# 3. Add patches if needed
mkdir srcpkgs/mypackage/patches
# Add .patch files

# 4. Build and test
./xbps-src pkg mypackage
./xbps-src -I pkg mypackage  # install deps to local repo

# 5. Install and test
echo "repository=file://$(pwd)/hostdir/repo" > /etc/xbps.d/99-local.conf
xbps-install -S mypackage
mypackage --help  # verify it works

# 6. Lint template
xlint srcpkgs/mypackage/template
```

### Updating an Existing Package

```bash
# 1. Update version and checksum
# Edit template: version=, revision=1 (reset on version bump)

# 2. Regenerate checksum
./xbps-src checksum mypackage
# Or: xgensum -i mypackage

# 3. Check for build changes
./xbps-src pkg mypackage

# 4. Test runtime
./xbps-src -I pkg mypackage
xbps-install -S mypackage
```

### Submitting Package PR

1. **One package per PR** (including subpackages)
2. **Commit message format**:
   - New: `New package: mypackage-1.0.0`
   - Update: `mypackage: update to 1.2.3`
   - Fix: `mypackage: fix build with gcc 14`
3. **PR title**: Same as commit message
4. **PR body**: Include test results, architecture tested
5. **CI**: Will run automatically on GitHub Actions

### Common Issues

| Issue | Solution |
|-------|----------|
| Build fails in chroot | Check `build_depends`, run `./xbps-src chroot` to debug |
| Missing runtime deps | Run `ldd /usr/bin/binary` in chroot, add missing libs to `run_depends` |
| Checksum mismatch | Re-download source, verify URL, run `./xbps-src checksum` |
| Test failures | Check if tests need network/display, use `make_check=no` if unfixable |

---

## Core Tool Contributions

### xbps-rs (Pure Rust XBPS)

**Repository**: `rustos/xbps-rs`

#### Development Setup

```bash
cd xbps-rs

# Build
cargo build --release --all-features

# Test (requires --rootdir fixture)
cargo test --all-features

# Run with fixture
cargo run -- --rootdir ../analysis/fixture install vim
```

#### Code Standards

- **No `unsafe`** except FFI boundaries (document with `// SAFETY:`)
- **No external C deps** - pure Rust implementations
- **Error handling**: Use `thiserror`, `Result<T, XbpsError>`
- **Async**: Use `tokio` only where needed (I/O)
- **Documentation**: All public items must have doc comments

#### Testing

```bash
# Unit tests
cargo test --lib --all-features

# Integration tests (with fixture)
cargo test --test integration --all-features

# Fuzzing (if available)
cargo fuzz run target_name
```

### runit-rs / udev-rs

Similar workflow to xbps-rs. Key differences:

- **runit-rs**: Focus on service supervision, socket activation
- **udev-rs**: Focus on device enumeration, monitoring, rules

### Kernel Development

**Repository**: `rustos/kernel`

```bash
# 1. Clone and setup
git clone https://github.com/rustos/kernel
cd kernel

# 2. Configure
make rustos_defconfig
# Or: make menuconfig

# 3. Build (requires nightly)
rustup override set nightly
make -j$(nproc)

# 4. Test in QEMU
qemu-system-x86_64 -kernel arch/x86/boot/bzImage \
  -initrd /path/to/initramfs -append "root=/dev/vda console=ttyS0" \
  -nographic -m 2G
```

#### Kernel Config Requirements

- `CONFIG_RUST=y`
- `CONFIG_HARDENED_USERCOPY=y`
- `CONFIG_FORTIFY_SOURCE=y`
- `CONFIG_PAGE_TABLE_ISOLATION=y`
- `CONFIG_HARDENED_USERCOPY_FALLBACK=y`
- `CONFIG_SECURITY_LANDLOCK=y`

---

## Documentation Contributions

### Handbook Structure

```
documentation/
├── handbook/           # Main user handbook (mdBook)
│   ├── book.toml       # mdBook config
│   ├── SUMMARY.md      # Table of contents
│   ├── INTRODUCTION.md
│   ├── INSTALLATION.md
│   ├── PACKAGE_MANAGEMENT.md
│   └── ... (other chapters)
├── migrations/         # Migration guides
├── man/                # Man pages (md format)
├── tutorials/          # Video tutorial scripts
├── FAQ.md
├── API_REFERENCE.md
└── mkiso-profile-guide.md
```

### Writing Guidelines

1. **Audience**: Assume intermediate Linux knowledge
2. **Style**: Clear, concise, command-focused
3. **Formatting**:
   - Use `code blocks` for commands
   - Use **bold** for emphasis
   - Use tables for comparisons
   - Use mermaid for flowcharts
4. **Links**: Relative paths for internal, absolute for external

### Building Handbook Locally

```bash
cd documentation/handbook

# Install mdBook
cargo install mdbook mdbook-mermaid

# Build
mdbook build

# Serve with live reload
mdbook serve --open
```

### API Documentation

Update Rust doc comments in source code. See [API_DOC_GENERATION.md](API_DOC_GENERATION.md) for details.

### Man Pages

Edit `.md` files in `documentation/man/man1/`, `man5/`. They are converted to roff for installation.

---

## ISO Profile Contributions

### Creating a Profile

```bash
# 1. Create profile directory
mkdir -p ~/.config/mkiso/myprofile/{packages,overlays,scripts,branding}

# 2. Create profile.toml (see mkiso-profile-guide.md)
cat > ~/.config/mkiso/myprofile/profile.toml << 'EOF'
[profile]
name = "myprofile"
version = "1.0.0"
description = "My custom RUSTOS profile"
arch = "x86_64"

[packages]
lists = ["packages/base.pkgs", "packages/desktop.pkgs"]

[services]
enabled = ["NetworkManager", "dbus", "seatd"]
EOF

# 3. Add package lists
cat > ~/.config/mkiso/myprofile/packages/base.pkgs << 'EOF'
base-system
rustos-kernel
linux-firmware
# ...
EOF

# 4. Build and test
mkiso -p myprofile --test
```

### Submitting Profile

1. Add profile to `mkiso-rust/profiles/` or as package `rustos-profile-<name>`
2. Test on x86_64 and aarch64
3. Submit PR with screenshots of boot/install

---

## Development Workflow

### Branch Strategy

```
main (protected)
├── release/1.0      # Release branches
├── feature/xyz      # Feature branches
├── fix/abc          # Bug fix branches
└── docs/...         # Documentation branches
```

### Commit Guidelines

Follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Types**: `feat`, `fix`, `docs`, `style`, `refactor`, `test`, `chore`, `perf`, `ci`, `build`

**Examples**:
```
feat(xbps): add parallel download support

fix(kernel): resolve rust module panic on boot

docs(handbook): update installation guide for UEFI

chore(deps): update cargo dependencies
```

### Pre-Commit Checks

```bash
# Install pre-commit
pipx install pre-commit
pre-commit install

# Run manually
pre-commit run --all-files
```

**.pre-commit-config.yaml**:
```yaml
repos:
  - repo: https://github.com/rust-lang/rustfmt
    rev: stable
    hooks:
      - id: rustfmt
  - repo: https://github.com/rust-lang/clippy
    rev: stable
    hooks:
      - id: clippy
  - repo: https://github.com/igorshubovych/markdownlint-cli
    rev: v0.40.0
    hooks:
      - id: markdownlint
  - repo: local
    hooks:
      - id: cargo-check
        name: cargo check
        entry: cargo check --workspace --all-targets
        language: system
        types: [rust]
```

---

## Testing

### Package Testing

```bash
# 1. Build in clean chroot
./xbps-src pkg mypackage

# 2. Install to local repo
./xbps-src -I pkg mypackage

# 3. Test install
xbps-install -S mypackage

# 4. Run package
mypackage --version
mypackage --help

# 5. Verify files
xbps-query -f mypackage

# 6. Check deps
xbps-query -x mypackage
```

### ISO Testing

```bash
# Build ISO
mkiso -p desktop

# Test in QEMU (UEFI)
qemu-system-x86_64 \
  -machine q35,accel=kvm \
  -cpu host \
  -m 4G \
  -bios /usr/share/edk2/x64/OVMF_CODE.fd \
  -drive file=output/rustos-desktop-1.0-x86_64.iso,format=raw,if=virtio \
  -netdev user,id=net0 -device virtio-net-pci,netdev=net0

# Test in QEMU (BIOS)
qemu-system-x86_64 \
  -m 4G \
  -drive file=output/rustos-desktop-1.0-x86_64.iso,format=raw,if=virtio \
  -netdev user,id=net0 -device virtio-net-pci,netdev=net0
```

### Core Tool Testing

```bash
# xbps-rs
cargo test --workspace --all-features

# With fixture
cargo test --test integration -- --rootdir ../analysis/fixture

# runit-rs
cargo test --workspace

# udev-rs
cargo test --workspace
```

### Kernel Testing

```bash
# Boot test matrix
# - x86_64 BIOS
# - x86_64 UEFI
# - aarch64 (Pi 4/5)
# - riscv64 (QEMU virt)

# Each test:
# 1. Boot to multi-user.target
# 2. Verify runit services start
# 3. Test network (dhcpcd/NetworkManager)
# 4. Test package install (xbps-install -S vim)
# 5. Reboot, verify persistence
```

---

## Pull Request Process

### Before Submitting

- [ ] All tests pass locally
- [ ] Code follows style guidelines (`cargo fmt`, `cargo clippy`)
- [ ] Documentation updated (code comments, handbook, man pages)
- [ ] Changelog entry added (see [CHANGELOG_GENERATOR.md](CHANGELOG_GENERATOR.md))
- [ ] Commit messages follow conventional format
- [ ] PR description explains *what* and *why*

### PR Template

```markdown
## Description
Brief summary of changes.

## Type
- [ ] Bug fix
- [ ] New feature
- [ ] Documentation
- [ ] Package update
- [ ] Refactor
- [ ] CI/Build

## Testing
- [ ] Unit tests pass
- [ ] Integration tests pass
- [ ] Manual testing done (describe)
- [ ] Architectures tested: x86_64, aarch64, riscv64

## Checklist
- [ ] Code compiles without warnings
- [ ] Clippy clean
- [ ] Fmt clean
- [ ] Docs updated
- [ ] Changelog updated

## Related Issues
Fixes #123
```

### Review Process

1. **Automated checks** (CI) must pass
2. **Maintainer review** - at least 1 approval
3. **Address feedback** - push updates to same branch
4. **Merge** - squash and merge preferred

### Handling Feedback

```bash
# Make changes
git add .
git commit --amend  # or new commit

# Force push to PR branch
git push -f origin my-branch
```

---

## Release Process

### Versioning

RUSTOS uses **Calendar Versioning**: `YYYY.MM` (e.g., `2026.12`)

- **ISO releases**: Monthly
- **Package updates**: Continuous (rolling)
- **Kernel updates**: Weekly
- **Security patches**: Immediate

### Release Checklist

1. **Freeze**: Create `release/YYYY.MM` branch
2. **Test**: Full ISO build + test matrix
3. **Documentation**: Update version numbers, generate API docs
4. **Changelog**: Generate release notes
5. **Tag**: `git tag -s YYYY.MM -m "RUSTOS YYYY.MM"`
6. **Build**: Trigger release build pipeline
7. **Sign**: GPG sign ISOs and packages
8. **Publish**: Upload to pkg.rustos.org, GitHub Releases
9. **Announce**: Blog post, Matrix, Discord, Reddit

---

## Communication Channels

| Channel | Purpose |
|---------|---------|
| **Matrix**: `#rustos:matrix.org` | General chat, support |
| **Discord**: `discord.gg/rustos` | Voice, community |
| **GitHub Issues** | Bug reports, feature requests |
| **GitHub Discussions** | Design discussions, RFCs |
| **Mailing List**: `devel@lists.rustos.org` | Patch review, announcements |
| **IRC**: `#rustos` on Libera.Chat | Traditional chat |

### Getting Help

- **Packaging questions**: `#rustos-packaging:matrix.org`
- **Kernel development**: `#rustos-kernel:matrix.org`
- **Documentation**: `#rustos-docs:matrix.org`
- **Infrastructure**: `#rustos-infra:matrix.org`

---

## Recognition

Contributors are listed in:
- `AUTHORS.md` in each repository
- Release notes
- RUSTOS website contributors page

### Contribution Levels

| Level | Criteria |
|-------|----------|
| **Contributor** | 1+ merged PR |
| **Maintainer** | 10+ PRs, review rights |
| **Core Team** | Invitation, commit access |

---

## Resources

- [RUSTOS Handbook](https://docs.rustos.org)
- [Void Linux Handbook](https://docs.voidlinux.org/) (base reference)
- [xbps-src Manual](https://github.com/void-linux/xbps-src/blob/master/Manual.md)
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [Conventional Commits](https://www.conventionalcommits.org/)
- [Keep a Changelog](https://keepachangelog.com/)

---

*Last Updated: 2026-12-08*
*Version: 1.0*