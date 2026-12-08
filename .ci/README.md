# CI/CD Pipeline Configurations

This directory contains CI/CD pipeline configurations for multiple platforms:

## Supported Platforms

- **GitHub Actions** (`.ci/github/workflows/`) - Primary CI
- **GitLab CI** (`.ci/gitlab/.gitlab-ci.yml`) - Alternative CI
- **Woodpecker CI** (`.ci/woodpecker/.woodpecker.yml`) - Self-hosted CI

## Pipeline Stages

1. **Setup** - Install dependencies, setup Rust toolchain
2. **Toolchains** - Build musl and glibc cross-compilers
3. **Kernels** - Cross-compile Linux kernels
4. **Userspace** - Build BusyBox, xbps, and core packages
5. **QEMU** - Build qemu-user-static binaries
6. **Chroots** - Setup chroot environments
7. **ISOs** - Create bootable ISO images
8. **Test** - Test boot with QEMU
9. **Packages** - Cross-build all 17 base packages
10. **Release** - Publish artifacts on tag push

## Running Locally

```bash
# Run all steps sequentially
./scripts/bootstrap/bootstrap.sh

# Run with act (GitHub Actions locally)
act -W .ci/github/workflows/cross-build.yml

# Run with GitLab Runner
gitlab-runner exec docker build-musl-aarch64

# Run with Woodpecker CLI
woodpecker-cli pipeline exec
```

## Caching

All pipelines use aggressive caching for:
- Cross-compilation toolchains (`/opt/cross`)
- Chroot environments (`/opt/chroot`)
- Rust toolchain (`~/.cargo`, `~/.rustup`)
- Downloaded sources

## Artifacts

Built artifacts are uploaded as pipeline artifacts:
- ISO images (`.iso`, `.img.xz`)
- Package files (`.xbps`)
- Kernel images and initramfs
- Bootloader binaries

## Secrets Required

For publishing releases:
- `GITHUB_TOKEN` - GitHub Actions token
- `GPG_PRIVATE_KEY` - Repository signing key
- `PACKAGE_REPO_SSH_KEY` - SSH key for package repository sync

## Matrix Builds

Pipelines use matrix builds for parallel execution across:
- Architectures: `aarch64`, `riscv64`
- Libc: `musl`, `glibc`
- Total combinations: 4

## Timeouts

- Toolchain builds: 2-3 hours
- Kernel builds: 2 hours
- Userspace: 1.5 hours
- ISO builds: 1.5 hours
- QEMU tests: 30 minutes
- Package builds: 4 hours
