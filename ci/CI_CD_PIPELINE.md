# RUSTOS CI/CD Pipeline Documentation

## Overview

This document describes the complete CI/CD pipeline for RUSTOS, a pure Rust operating system with XBPS package management.

## Pipeline Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                        GitHub Events                                 │
│  push/PR (main, develop) │ schedule │ workflow_dispatch │ tags     │
└─────────────────────────────────────────────────────────────────────┘
                                    │
                                    ▼
┌─────────────────────────────────────────────────────────────────────┐
│                      Workflow Trigger Matrix                         │
├──────────────────┬──────────────┬──────────────┬────────────────────┤
│ Workflow         │ Push/PR      │ Schedule     │ Manual             │
├──────────────────┼──────────────┼──────────────┼────────────────────┤
│ build.yml        │ ✓            │              │ ✓                  │
│ test.yml         │ ✓            │              │ ✓                  │
│ package-build.yml│ ✓ (paths)    │ daily 3 AM   │ ✓                  │
│ iso-build.yml    │ ✓ (paths)    │              │ ✓                  │
│ security.yml     │ ✓            │ weekly Mon   │ ✓                  │
│ benchmark.yml    │ ✓ (paths)    │ weekly Sun   │ ✓                  │
│ docs.yml         │ ✓ (paths)    │              │ ✓                  │
│ release.yml      │ tags v*      │              │ ✓                  │
│ qemu-test.yml    │ ✓ (paths)    │              │ ✓                  │
│ dependabot.yml   │              │ weekly Mon   │                    │
└──────────────────┴──────────────┴──────────────┴────────────────────┘
```

## Workflows

### 1. Build (`build.yml`)

**Purpose**: Multi-platform compilation verification

**Matrix**:
- Linux: x86_64, aarch64, riscv64
- Windows: x86_64
- macOS: x86_64, aarch64

**Steps**:
1. Checkout with submodules
2. Install Rust toolchain (stable + targets)
3. Cache cargo registry
4. Install system dependencies (QEMU, build tools, cross-compilers)
5. Configure cross-compilation
6. Build all workspace crates:
   - kernel
   - initramfs-rust
   - xbps-src
   - mkiso-rust
   - repo/server
   - benchmarks
7. Verify binaries exist
8. Upload artifacts (7-day retention)

**Artifacts**: Compiled binaries per platform/arch

### 2. Test (`test.yml`)

**Purpose**: Comprehensive test suite

**Jobs**:
- **unit-tests**: All crates, all targets (same matrix as build)
- **integration-tests**: Linux x86_64 only (xbps, initramfs, mkiso)
- **smoke-tests**: Quick binary verification (Linux, Windows, macOS)

**Features**:
- KVM-accelerated QEMU for integration tests
- Parallel execution with fail-fast: false
- Draft PR exclusion for integration tests

### 3. Package Build (`package-build.yml`)

**Purpose**: XBPS package compilation and repository generation

**Triggers**:
- Push/PR to xbps-src/ paths
- Daily at 3 AM UTC
- Manual dispatch with package/arch selection

**Matrix**: x86_64, aarch64, riscv64

**Jobs**:
- **build-packages**: Bootstrap + build all or selected packages
- **lint-templates**: Validate all template files
- **test-package-install**: Verify package integrity
- **publish-repo**: Deploy to GitHub Pages (main branch only)

**Artifacts**: `.xbps` packages, repository indexes (30-day retention)

### 4. ISO Build (`iso-build.yml`)

**Purpose**: Bootable ISO image generation

**Matrix**:
- Profiles: base, desktop, dev
- Architectures: x86_64, aarch64, riscv64
- Valid combinations only (desktop/dev only on x86_64)

**Jobs**:
- **build-iso**: Build ISO, generate checksums (SHA256, SHA512, MD5), sign with GPG
- **test-iso-boot**: QEMU boot test (x86_64 only, UEFI + BIOS)
- **publish-iso**: GitHub Releases (tags) + GitHub Pages (main)

**Artifacts**: ISO images, checksums, signatures, build reports (90-day retention)

### 5. Security Scan (`security.yml`)

**Purpose**: Comprehensive security auditing

**Jobs**:
- **cargo-audit**: Vulnerability scanning (all targets)
- **cargo-clippy**: Strict linting (pedantic + complexity)
- **cargo-deny**: License, bans, sources, advisories
- **cargo-outdated**: Dependency freshness report
- **secrets-scan**: TruffleHog + GitLeaks
- **sbom-generation**: CycloneDX + SPDX SBOMs

**Schedule**: Weekly Monday 6 AM UTC

**Artifacts**: Outdated report, SBOMs (90-day retention)

### 6. Performance Benchmarks (`benchmark.yml`)

**Purpose**: Performance regression detection

**Benchmarks**:
- boot-time
- package-operations
- memory-usage
- disk-io
- network-throughput
- kernel-syscalls
- initramfs-generation
- iso-build-time

**Jobs**:
- **build-benchmarks**: Compile benchmark binary
- **run-benchmarks**: Execute each benchmark (10 runs default)
- **compare-baseline**: Statistical comparison vs baseline
- **benchmark-ci-comment**: Post results to PR

**Schedule**: Weekly Sunday 2 AM UTC

**Artifacts**: Results JSON, comparison reports (90-day retention)

### 7. Documentation (`docs.yml`)

**Purpose**: Multi-format documentation generation

**Outputs**:
- HTML (mdBook)
- PDF (pandoc + XeLaTeX)
- EPUB (pandoc)
- Migration guides (HTML)
- Tutorials (HTML)
- API Reference (cargo doc)

**Deployment**:
- GitHub Pages (main/develop)
- Netlify Preview (PRs)

**Artifacts**: Complete documentation site (30-day retention)

### 8. Release Automation (`release.yml`)

**Purpose**: Full release pipeline

**Triggers**: Git tags (v*), manual dispatch

**Jobs**:
- **validate-version**: SemVer validation
- **build-release**: Multi-platform artifacts (Linux, Windows, macOS)
- **generate-changelog**: git-cliff generated changelog
- **sign-artifacts**: GPG signing
- **create-github-release**: GitHub Release with artifacts
- **publish-container-images**: GHCR (repo-server, xbps-src, mkiso-rust)
- **notify-release**: Discord/Slack notifications

**Artifacts**: Signed archives, checksums, container images

### 9. QEMU Test Automation (`qemu-test.yml`)

**Purpose**: Automated VM boot testing

**Matrix**:
- Profiles: base, desktop, dev
- Firmware: UEFI, BIOS, both
- Architectures: x86_64, aarch64, riscv64

**Test Scenarios**:
- Boot to login prompt
- Boot to shell (init=/bin/sh)
- Kernel parameter passing
- Headless quick boot
- Self-hosted KVM (full integration)

**Self-Hosted Runner**: Requires `self-hosted`, `linux`, `kvm` labels

### 10. Dependabot (`dependabot.yml`)

**Purpose**: Automated dependency updates

**Ecosystems**:
- Cargo (workspace + per-crate)
- GitHub Actions
- Docker
- Rust toolchain (monthly)

**Schedule**: Weekly Monday, staggered times

**Auto-merge**: Patch + minor (grouped), major requires review

## Matrix Strategy

### Build Matrix
| OS | Arch | Target | Cross-compile |
|----|------|--------|---------------|
| ubuntu-latest | x86_64 | x86_64-unknown-linux-gnu | No |
| ubuntu-latest | aarch64 | aarch64-unknown-linux-gnu | Yes |
| ubuntu-latest | riscv64 | riscv64gc-unknown-linux-gnu | Yes |
| windows-latest | x86_64 | x86_64-pc-windows-msvc | No |
| macos-latest | x86_64 | x86_64-apple-darwin | No |
| macos-latest | aarch64 | aarch64-apple-darwin | No |

### ISO Matrix
| Profile | Arch | Valid |
|---------|------|-------|
| base | x86_64 | ✓ |
| desktop | x86_64 | ✓ |
| dev | x86_64 | ✓ |
| base | aarch64 | ✓ |
| base | riscv64 | ✓ |

## Artifact Management

| Workflow | Artifacts | Retention |
|----------|-----------|-----------|
| build | Binaries (.so, .a, executables) | 7 days |
| test | None (test results in logs) | - |
| package-build | .xbps packages, repo indexes | 30 days |
| iso-build | ISOs, checksums, signatures, reports | 90 days |
| security | Outdated report, SBOMs | 90 days |
| benchmark | Results JSON, comparison reports | 90 days |
| docs | Documentation site | 30 days |
| release | Signed archives, container images | 90 days |
| qemu-test | ISO (temporary) | 30 days |

## Notifications

### Channels
1. **Discord**: Webhook URL in `DISCORD_WEBHOOK_URL` secret
2. **Slack**: Webhook URL in `SLACK_WEBHOOK_URL` secret
3. **Email**: SMTP configuration in secrets

### Events Notified
- Build failures
- Test failures
- Security scan failures
- ISO build failures
- Package build failures
- Benchmark failures
- Documentation deployment failures
- Release failures

### Secret Configuration
```bash
# GitHub Repository Settings > Secrets > Actions
DISCORD_WEBHOOK_URL=https://discord.com/api/webhooks/...
SLACK_WEBHOOK_URL=https://hooks.slack.com/services/...
EMAIL_SMTP_HOST=smtp.example.com
EMAIL_SMTP_PORT=587
EMAIL_SMTP_USER=ci@rustos.org
EMAIL_SMTP_PASS=***
EMAIL_FROM=ci@rustos.org
EMAIL_TO=team@rustos.org
GPG_PRIVATE_KEY=-----BEGIN PGP PRIVATE KEY BLOCK-----
GPG_PUBLIC_KEY=-----BEGIN PGP PUBLIC KEY BLOCK-----
```

## Self-Hosted Runner

### Requirements
- Linux with KVM support
- QEMU 8.0+ with all architectures
- OVMF/AAVMF/OpenSBI firmware
- Docker for container jobs
- 8+ GB RAM, 50+ GB storage

### Labels
```
self-hosted, linux, kvm, x86_64, aarch64, riscv64
```

### Setup
See `self-hosted-runner-setup.md` for detailed instructions.

## Security

### Supply Chain
- SBOM generation (CycloneDX + SPDX)
- GPG signing of all releases
- Cargo deny for license/bans/sources
- Vulnerability scanning (cargo-audit + OSV)
- Secrets scanning (TruffleHog + GitLeaks)

### Runner Security
- Dedicated runner user
- Minimal sudo privileges
- Firewall restrictions
- Regular updates

## Performance Optimization

### Caching
- Cargo registry (~/.cargo/registry, ~/.cargo/git)
- Build targets (target/)
- Docker layer cache (GHCR)
- QEMU firmware images

### Parallelization
- Matrix jobs with `fail-fast: false`
- Independent workflows
- Artifact sharing between jobs

### Resource Limits
- Build: 120 min timeout
- ISO build: 90 min timeout
- QEMU tests: 30-45 min timeout
- Benchmarks: 60 min timeout

## Troubleshooting

### Common Issues

**Build fails on cross-compilation**
```bash
# Install cross-compilers
sudo apt-get install gcc-aarch64-linux-gnu gcc-riscv64-linux-gnu
rustup target add aarch64-unknown-linux-gnu
```

**QEMU KVM not available**
```bash
# Check KVM
kvm-ok
# Ensure user in kvm group
sudo usermod -aG kvm $USER
```

**GPG signing fails**
```bash
# Import keys
echo "$GPG_PRIVATE_KEY" | gpg --import --batch --yes
# Check key
gpg --list-secret-keys
```

**Artifact upload fails**
- Check retention limits
- Verify file paths exist
- Check disk space on runner

### Debugging
1. Enable debug logging: `ACTIONS_STEP_DEBUG=true`
2. Check workflow logs for failed steps
3. Use `act` for local testing
4. SSH into self-hosted runner for inspection

## Maintenance

### Weekly
- Review Dependabot PRs
- Check security scan results
- Verify benchmark trends

### Monthly
- Update runner images
- Review artifact storage usage
- Rotate secrets

### Quarterly
- Review and update workflow versions
- Audit runner security
- Performance baseline updates

## Migration Guide

### From Other CI Systems
1. Export secrets to GitHub
2. Map build scripts to workflow steps
3. Configure matrix strategies
4. Set up self-hosted runners if needed
5. Test with draft PRs
6. Enable branch protection

### Version Updates
- GitHub Actions: Renovate handles automatically
- Rust toolchain: Monthly via Dependabot
- QEMU: Update in workflow files
- Firmware: Update package versions

## References

- [GitHub Actions Documentation](https://docs.github.com/en/actions)
- [Rust Cross-Compilation](https://github.com/rust-lang/rustup/blob/master/docs/book/guide.md#cross-compilation)
- [QEMU Documentation](https://www.qemu.org/docs/master/)
- [XBPS Source Packages](https://github.com/void-linux/void-packages)
- [mdBook Documentation](https://rust-lang.github.io/mdBook/)
- [git-cliff Changelog](https://git-cliff.org/)