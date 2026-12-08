# RUSTOS CI/CD Pipeline

This directory contains the complete CI/CD pipeline configuration for RUSTOS, a pure Rust operating system with XBPS package management.

## Structure

```
ci/
├── .github/
│   ├── workflows/
│   │   ├── build.yml           # Multi-platform build (Windows, Linux, macOS)
│   │   ├── test.yml            # Unit, integration, and smoke tests
│   │   ├── qemu-test.yml       # QEMU automation (UEFI, BIOS, headless)
│   │   ├── security.yml        # Security scans (audit, clippy, deny, secrets)
│   │   ├── benchmark.yml       # Performance benchmarks with baseline comparison
│   │   ├── release.yml         # Release automation (tag, changelog, artifacts)
│   │   ├── package-build.yml   # xbps-src package building
│   │   ├── iso-build.yml       # ISO build + checksum + sign
│   │   └── docs.yml            # Documentation deployment (GitHub Pages)
│   ├── dependabot.yml          # Dependabot configuration
│   └── renovate.json           # Renovate configuration (alternative to Dependabot)
├── deny.toml                   # Cargo deny configuration
├── .gitleaks.toml              # Gitleaks secrets scanning configuration
├── rust-toolchain.toml         # Rust toolchain specification
└── README.md                   # This file
```

## Workflows Overview

### 1. Build (`build.yml`)
- **Matrix**: Windows, Linux, macOS × x86_64, aarch64, riscv64
- **Features**: Cross-compilation, caching, artifact upload
- **Triggers**: Push to main/develop, PRs

### 2. Test (`test.yml`)
- **Unit Tests**: All architectures, all crates
- **Integration Tests**: Linux x86_64 only (requires QEMU/KVM)
- **Smoke Tests**: Quick binary verification on all platforms
- **Triggers**: Push, PR, manual dispatch

### 3. QEMU Test (`qemu-test.yml`)
- **UEFI Tests**: OVMF firmware, multiple scenarios
- **BIOS Tests**: Legacy BIOS boot (x86_64 only)
- **Headless Tests**: Quick kernel boot verification
- **Self-Hosted KVM**: Full integration with SSH access
- **Triggers**: Push, PR (paths filtered), manual dispatch with inputs

### 4. Security (`security.yml`)
- **Cargo Audit**: Vulnerability scanning (RustSec)
- **Cargo Clippy**: Strict linting with pedantic lints
- **Cargo Deny**: License, bans, sources, advisories
- **Cargo Outdated**: Dependency freshness check
- **Secrets Scan**: TruffleHog + Gitleaks
- **SBOM Generation**: CycloneDX + SPDX
- **Triggers**: Push, PR, weekly schedule, manual dispatch

### 5. Benchmarks (`benchmark.yml`)
- **Benchmarks**: Boot time, package ops, memory, disk I/O, network, syscalls, initramfs, ISO build
- **Baseline Comparison**: Statistical comparison with main branch
- **PR Comments**: Automatic benchmark results on PRs
- **Triggers**: Push, PR (paths filtered), weekly schedule, manual dispatch

### 6. Release (`release.yml`)
- **Validation**: SemVer validation, tag uniqueness
- **Multi-Arch Build**: All supported platforms
- **Changelog**: Auto-generated with git-cliff
- **Signing**: GPG signatures for all artifacts
- **GitHub Release**: Automated release creation
- **Container Images**: GHCR publishing
- **Notifications**: Discord webhook (optional)
- **Triggers**: Version tags (v*), manual dispatch

### 7. Package Build (`package-build.yml`)
- **xbps-src**: Build packages for x86_64, aarch64, riscv64
- **Template Linting**: Validate all package templates
- **Installation Tests**: Verify packages in test rootfs
- **Repository Publishing**: GitHub Pages deployment
- **Triggers**: Push, PR (paths filtered), daily schedule, manual dispatch

### 8. ISO Build (`iso-build.yml`)
- **Profiles**: base, desktop, dev
- **Architectures**: x86_64, aarch64, riscv64
- **Checksums**: SHA256, SHA512, MD5
- **Signing**: GPG signatures
- **Boot Testing**: UEFI + BIOS (x86_64)
- **Release Publishing**: GitHub Releases + GitHub Pages
- **Triggers**: Push, PR (paths filtered), manual dispatch

### 9. Documentation (`docs.yml`)
- **Formats**: HTML (mdBook), PDF, EPUB
- **Content**: Handbook, API reference, migrations, tutorials
- **Deployment**: GitHub Pages (main/develop), Netlify preview (PRs)
- **Triggers**: Push, PR (paths filtered), manual dispatch

### 10. Dependency Updates
- **Dependabot** (`.github/dependabot.yml`): Weekly grouped PRs
- **Renovate** (`renovate.json`): Advanced grouping, auto-merge, vulnerability alerts

## Configuration Files

### `deny.toml`
Cargo deny configuration for:
- Vulnerability advisories (RustSec)
- License compliance (allow/deny lists)
- Ban policies (yanked, deprecated, wildcard, multiple versions)
- Source restrictions (registries, git repos, paths)

### `.gitleaks.toml`
Secrets scanning rules for:
- API keys (AWS, GitHub, Docker, NPM, PyPI, Slack, Discord, etc.)
- Database URLs
- Private keys (SSH, GPG, PGP)
- JWT tokens
- Cloud provider credentials
- High entropy strings

### `rust-toolchain.toml`
Rust toolchain specification:
- Stable channel with monthly updates
- Components: rustfmt, clippy, rust-src, rust-analysis, llvm-tools-preview
- Cross-compilation targets for all supported architectures
- Profile configurations (dev, release, bench, test, ci)
- Target-specific linker and rustflags
- Cargo aliases for common commands

## Self-Hosted Runners

For QEMU/KVM tests requiring hardware acceleration:

```yaml
# Label your self-hosted runners with:
# - linux
# - kvm
# - x86_64 (or aarch64, riscv64)

runs-on: [self-hosted, linux, kvm]
```

Required on self-hosted runners:
- KVM enabled (`/dev/kvm` accessible)
- QEMU with KVM support
- OVMF/AAVMF firmware
- Sufficient RAM (4GB+ recommended)
- Nested virtualization if running in VM

## Secrets Required

Configure these in GitHub repository settings (Settings → Secrets → Actions):

| Secret | Description | Required For |
|--------|-------------|--------------|
| `GPG_PRIVATE_KEY` | GPG private key for signing | Release, ISO, Package signing |
| `GPG_PUBLIC_KEY` | GPG public key for verification | Release, ISO, Package signing |
| `DISCORD_WEBHOOK_URL` | Discord webhook for notifications | Release notifications |
| `NETLIFY_AUTH_TOKEN` | Netlify auth token | Documentation PR previews |
| `NETLIFY_SITE_ID` | Netlify site ID | Documentation PR previews |

## Usage

### Local Development

```bash
# Copy workflows to repository root
cp -r ci/.github .github/
cp ci/deny.toml .
cp ci/.gitleaks.toml .
cp ci/rust-toolchain.toml .
cp ci/renovate.json .
cp ci/.github/dependabot.yml .github/

# Or use the workflows directly from ci/
# (set workflow-dispatch inputs as needed)
```

### Manual Trigger

```bash
# Trigger ISO build for specific profile/arch
gh workflow run iso-build.yml -f profile=desktop -f arch=x86_64

# Trigger release (dry run)
gh workflow run release.yml -f version=v1.0.0 -f dry-run=true

# Trigger QEMU test
gh workflow run qemu-test.yml -f profile=base -f firmware=uefi -f arch=x86_64

# Trigger package build
gh workflow run package-build.yml -f packages=base-system,grub,linux -f arch=x86_64
```

### Monitor Workflows

```bash
# Watch workflow runs
gh run watch

# List recent runs
gh run list --workflow=build.yml --limit=10

# View logs
gh run view <run-id> --log
```

## Artifacts Retention

| Artifact Type | Retention |
|---------------|-----------|
| Build binaries | 7 days |
| Test results | 30 days |
| ISO images | 90 days |
| Release artifacts | 90 days |
| Benchmark results | 90 days |
| SBOM | 90 days |
| Documentation | 30 days |
| Packages | 30 days |

## Performance Optimization

- **Caching**: Cargo registry, git, and target directories cached per OS
- **Parallelism**: Matrix builds run concurrently (fail-fast: false)
- **Incremental**: Rust incremental compilation enabled
- **Linker**: mold/LLD for faster linking on Linux
- **Cross-compilation**: qemu-user-static for non-native targets

## Troubleshooting

### Common Issues

1. **Cross-compilation fails**: Ensure target is installed (`rustup target add <target>`)
2. **QEMU tests timeout**: Increase timeout or check kernel boot parameters
3. **GPG signing fails**: Verify GPG keys are properly imported
4. **Cargo deny false positives**: Add exceptions to `deny.toml` ignore lists
5. **Secrets scan false positives**: Add patterns to `.gitleaks.toml` allowlist

### Debug Commands

```bash
# Check workflow syntax
gh workflow validate .github/workflows/build.yml

# Run act locally (requires Docker)
act -W .github/workflows/build.yml

# Test cargo deny locally
cargo deny check advisories licenses bans sources

# Test clippy locally
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

## Migration from Other CI Systems

If migrating from GitLab CI, Azure Pipelines, or CircleCI:
1. Map jobs to GitHub Actions workflows
2. Convert scripts to composite actions where reusable
3. Update secret references
4. Adjust caching strategies
5. Test matrix configurations

## Contributing

1. Modify workflow files in `ci/.github/workflows/`
2. Update configuration files in `ci/`
3. Test with `act` or push to feature branch
4. Submit PR with description of changes
5. Ensure all workflows pass on PR

## License

This CI/CD configuration is part of RUSTOS and licensed under the same terms (BSD-2-Clause / MIT).