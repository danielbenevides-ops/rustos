#!/bin/bash
# Step 13: CI Integration for Cross-Build
# Generates CI/CD pipeline configurations for GitHub Actions, GitLab CI, etc.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
CI_DIR="${ROOT_DIR}/.ci"
GITHUB_ACTIONS_DIR="${CI_DIR}/github"
GITLAB_CI_DIR="${CI_DIR}/gitlab"
WOODPECKER_DIR="${CI_DIR}/woodpecker"

log "Generating CI/CD pipeline configurations..."

# Create directory structure
mkdir -p "${GITHUB_ACTIONS_DIR}/workflows"
mkdir -p "${GITLAB_CI_DIR}"
mkdir -p "${WOODPECKER_DIR}"

# ============================================================
# GitHub Actions Workflows
# ============================================================

# Main cross-build workflow
cat > "${GITHUB_ACTIONS_DIR}/workflows/cross-build.yml" <<'EOF'
name: Cross-Build ARM64/RISC-V64

on:
  push:
    branches: [main, master]
    tags: ['v*']
  pull_request:
    branches: [main, master]
  schedule:
    - cron: '0 2 * * 0'  # Weekly on Sunday
  workflow_dispatch:
    inputs:
      target:
        description: 'Target architecture'
        required: false
        type: choice
        options:
          - all
          - aarch64-musl
          - aarch64-glibc
          - riscv64-musl
          - riscv64-glibc
      packages:
        description: 'Packages to build'
        required: false
        default: 'all'

env:
  MAKE_JOBS: 4
  TEST_TIMEOUT: 120

jobs:
  # Setup and cache
  setup:
    name: Setup Build Environment
    runs-on: ubuntu-latest
    outputs:
      cache-key: ${{ steps.cache.outputs.cache-primary-key }}
    steps:
      - name: Checkout repository
        uses: actions/checkout@v4
        with:
          submodules: recursive
      
      - name: Setup cache
        id: cache
        uses: actions/cache@v4
        with:
          path: |
            /opt/cross
            /opt/chroot
            ~/.cargo
            ~/.rustup
          key: rustos-cross-${{ runner.os }}-${{ hashFiles('scripts/bootstrap/**') }}
          restore-keys: |
            rustos-cross-${{ runner.os }}-
      
      - name: Install dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y \
            build-essential git wget curl \
            bc flex bison libssl-dev libelf-dev \
            pkg-config libgmp-dev libmpfr-dev libmpc-dev libisl-dev \
            zlib1g-dev libncurses-dev libarchive-dev \
            libfetch-dev libcurl4-openssl-dev \
            qemu-system-arm qemu-system-riscv64 \
            qemu-efi-aarch64 qemu-efi-riscv64 \
            xorriso grub-efi-arm64-bin grub-efi-riscv64-bin \
            u-boot-tools device-tree-compiler \
            dosfstools mtools parted gdisk \
            xbps createrepo_c gnupg2
      
      - name: Setup Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: |
            aarch64-unknown-linux-musl
            aarch64-unknown-linux-gnu
            riscv64gc-unknown-linux-musl
            riscv64gc-unknown-linux-gnu
      
      - name: Save cache key
        run: echo "cache-key=${{ steps.cache.outputs.cache-primary-key }}" >> $GITHUB_OUTPUT

  # Build musl cross toolchains
  build-musl-toolchains:
    name: Build musl Toolchains
    needs: setup
    runs-on: ubuntu-latest
    timeout-minutes: 120
    strategy:
      matrix:
        target: [aarch64, riscv64]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore cache
        uses: actions/cache@v4
        with:
          path: /opt/cross
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Build musl-cross-make for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./01-musl-cross-make.sh
        env:
          TARGETS: "${{ matrix.target }}-linux-musl"
      
      - name: Verify toolchain
        run: |
          /opt/cross/${{ matrix.target }}-linux-musl/bin/${{ matrix.target }}-linux-musl-gcc --version
      
      - name: Save toolchain cache
        uses: actions/cache@v4
        with:
          path: /opt/cross/${{ matrix.target }}-linux-musl
          key: rustos-toolchain-${{ matrix.target }}-musl-${{ hashFiles('scripts/bootstrap/01-musl-cross-make.sh') }}

  # Build glibc cross toolchains
  build-glibc-toolchains:
    name: Build glibc Toolchains
    needs: setup
    runs-on: ubuntu-latest
    timeout-minutes: 180
    strategy:
      matrix:
        target: [aarch64, riscv64]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore cache
        uses: actions/cache@v4
        with:
          path: /opt/cross
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Build GCC cross for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./02-gcc-cross.sh
        env:
          TARGETS: "${{ matrix.target }}-linux-gnu"
      
      - name: Verify toolchain
        run: |
          /opt/cross/${{ matrix.target }}-linux-gnu/bin/${{ matrix.target }}-linux-gnu-gcc --version
      
      - name: Save toolchain cache
        uses: actions/cache@v4
        with:
          path: /opt/cross/${{ matrix.target }}-linux-gnu
          key: rustos-toolchain-${{ matrix.target }}-glibc-${{ hashFiles('scripts/bootstrap/02-gcc-cross.sh') }}

  # Build kernels
  build-kernels:
    name: Build Kernels
    needs: [build-musl-toolchains, build-glibc-toolchains]
    runs-on: ubuntu-latest
    timeout-minutes: 120
    strategy:
      matrix:
        target: [aarch64, riscv64]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore toolchains
        uses: actions/cache@v4
        with:
          path: /opt/cross
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Build kernel for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./03-linux-kernel.sh
        env:
          TARGETS: "${{ matrix.target }}"

  # Build userspace
  build-userspace:
    name: Build Userspace (BusyBox, xbps)
    needs: [build-musl-toolchains, build-glibc-toolchains]
    runs-on: ubuntu-latest
    timeout-minutes: 90
    strategy:
      matrix:
        target: [aarch64-musl, aarch64-glibc, riscv64-musl, riscv64-glibc]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore toolchains
        uses: actions/cache@v4
        with:
          path: /opt/cross
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Build BusyBox for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./04-busybox.sh
        env:
          TARGETS: "${{ matrix.target }}"
      
      - name: Build xbps for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./05-xbps-cross.sh
        env:
          TARGETS: "${{ matrix.target }}"

  # Build QEMU user-mode
  build-qemu-user:
    name: Build QEMU User-Mode
    needs: setup
    runs-on: ubuntu-latest
    timeout-minutes: 60
    strategy:
      matrix:
        target: [aarch64, riscv64]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore cache
        uses: actions/cache@v4
        with:
          path: /opt/cross/qemu-user
          key: rustos-qemu-user-${{ matrix.target }}-${{ hashFiles('scripts/bootstrap/06-qemu-user.sh') }}
      
      - name: Build QEMU user for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./06-qemu-user.sh
        env:
          TARGETS: "${{ matrix.target }}"

  # Setup chroots
  setup-chroots:
    name: Setup Chroots
    needs: [build-userspace, build-qemu-user]
    runs-on: ubuntu-latest
    timeout-minutes: 60
    strategy:
      matrix:
        target: [aarch64-musl, aarch64-glibc, riscv64-musl, riscv64-glibc]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore cache
        uses: actions/cache@v4
        with:
          path: |
            /opt/cross
            /opt/chroot
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Setup chroot for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          sudo ./07-chroot-setup.sh
        env:
          TARGETS: "${{ matrix.target }}"
          CHROOT_BASE: /opt/chroot

  # Build ISOs
  build-isos:
    name: Build ISOs
    needs: [build-kernels, build-userspace, setup-chroots]
    runs-on: ubuntu-latest
    timeout-minutes: 90
    strategy:
      matrix:
        arch: [arm64, riscv64]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore cache
        uses: actions/cache@v4
        with:
          path: |
            /opt/cross
            /opt/chroot
            /opt/rustos/dist
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Build ISO for ${{ matrix.arch }}
        run: |
          cd scripts/bootstrap
          if [ "${{ matrix.arch }}" = "arm64" ]; then
            ./08-mkiso-arm64.sh
          else
            ./09-mkiso-riscv64.sh
          fi
      
      - name: Upload ISO artifacts
        uses: actions/upload-artifact@v4
        with:
          name: rustos-${{ matrix.arch }}-iso
          path: dist/iso/${{ matrix.arch }}/*.iso
          retention-days: 30

  # Test with QEMU
  test-qemu:
    name: Test with QEMU
    needs: build-isos
    runs-on: ubuntu-latest
    timeout-minutes: 30
    strategy:
      matrix:
        arch: [arm64, riscv64]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Download ISO artifacts
        uses: actions/download-artifact@v4
        with:
          name: rustos-${{ matrix.arch }}-iso
          path: dist/iso/${{ matrix.arch }}/
      
      - name: Test ${{ matrix.arch }} ISO
        run: |
          cd scripts/bootstrap
          ./10-qemu-test.sh
        env:
          TEST_ARCH: "${{ matrix.arch }}"
          TEST_TIMEOUT: 120

  # Build packages
  build-packages:
    name: Build Base Packages
    needs: [setup-chroots]
    runs-on: ubuntu-latest
    timeout-minutes: 240
    strategy:
      matrix:
        target: [aarch64-musl, aarch64-glibc, riscv64-musl, riscv64-glibc]
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      
      - name: Restore cache
        uses: actions/cache@v4
        with:
          path: |
            /opt/cross
            /opt/chroot
            /opt/rustos/dist
          key: ${{ needs.setup.outputs.cache-key }}
          restore-keys: rustos-cross-${{ runner.os }}-
      
      - name: Build packages for ${{ matrix.target }}
        run: |
          cd scripts/bootstrap
          ./12-cross-build-packages.sh
        env:
          TARGETS: "${{ matrix.target }}"
      
      - name: Upload packages
        uses: actions/upload-artifact@v4
        with:
          name: rustos-${{ matrix.target }}-packages
          path: dist/repo/${{ matrix.target }}/**/*.xbps
          retention-days: 30

  # Publish release
  publish-release:
    name: Publish Release
    needs: [test-qemu, build-packages]
    if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')
    runs-on: ubuntu-latest
    steps:
      - name: Download all artifacts
        uses: actions/download-artifact@v4
        with:
          path: artifacts
      
      - name: Create release
        uses: softprops/action-gh-release@v1
        with:
          files: |
            artifacts/**/*.iso
            artifacts/**/*.img.xz
            artifacts/**/*.xbps
          generate_release_notes: true
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}

  # Notify
  notify:
    name: Notify
    needs: [test-qemu, build-packages, publish-release]
    if: always()
    runs-on: ubuntu-latest
    steps:
      - name: Send notification
        run: |
          echo "Build completed with status: ${{ job.status }}"
          # Add Slack/Discord/Email notification here
EOF

# GitHub Actions: Dependency update workflow
cat > "${GITHUB_ACTIONS_DIR}/workflows/dependencies.yml" <<'EOF'
name: Update Dependencies

on:
  schedule:
    - cron: '0 3 * * 1'  # Weekly on Monday
  workflow_dispatch:

jobs:
  update-deps:
    name: Check for Updates
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Check toolchain updates
        run: |
          # Check for new versions of gcc, binutils, glibc, musl, linux, busybox, etc.
          echo "Checking for updates..."
      
      - name: Create PR if updates found
        uses: peter-evans/create-pull-request@v5
        with:
          token: ${{ secrets.GITHUB_TOKEN }}
          branch: update/dependencies
          title: "chore: update cross-compilation dependencies"
          body: "Automated dependency update"
EOF

# ============================================================
# GitLab CI
# ============================================================

cat > "${GITLAB_CI_DIR}/.gitlab-ci.yml" <<'EOF'
# GitLab CI/CD for rustos cross-compilation

stages:
  - setup
  - toolchains
  - kernels
  - userspace
  - qemu
  - chroots
  - isos
  - test
  - packages
  - release

variables:
  MAKE_JOBS: "4"
  TEST_TIMEOUT: "120"
  CROSS_PREFIX: "/opt/cross"
  CHROOT_BASE: "/opt/chroot"

# Cache configuration
cache:
  key: "rustos-cross-${CI_COMMIT_REF_SLUG}"
  paths:
    - /opt/cross/
    - /opt/chroot/
    - .cargo/
    - .rustup/

# Setup stage
setup:
  stage: setup
  image: ubuntu:22.04
  before_script:
    - apt-get update && apt-get install -y build-essential git wget curl
  script:
    - echo "Setting up build environment"
    - rustup target add aarch64-unknown-linux-musl aarch64-unknown-linux-gnu riscv64gc-unknown-linux-musl riscv64gc-unknown-linux-gnu
  artifacts:
    expire_in: 1 week
    paths:
      - /opt/cross/
      - /opt/chroot/

# Build musl toolchains
build_musl_aarch64:
  stage: toolchains
  image: ubuntu:22.04
  needs: [setup]
  script:
    - cd scripts/bootstrap
    - ./01-musl-cross-make.sh
  variables:
    TARGETS: "aarch64-linux-musl"
  timeout: 2h

build_musl_riscv64:
  stage: toolchains
  image: ubuntu:22.04
  needs: [setup]
  script:
    - cd scripts/bootstrap
    - ./01-musl-cross-make.sh
  variables:
    TARGETS: "riscv64-linux-musl"
  timeout: 2h

# Build glibc toolchains
build_glibc_aarch64:
  stage: toolchains
  image: ubuntu:22.04
  needs: [setup]
  script:
    - cd scripts/bootstrap
    - ./02-gcc-cross.sh
  variables:
    TARGETS: "aarch64-linux-gnu"
  timeout: 3h

build_glibc_riscv64:
  stage: toolchains
  image: ubuntu:22.04
  needs: [setup]
  script:
    - cd scripts/bootstrap
    - ./02-gcc-cross.sh
  variables:
    TARGETS: "riscv64-linux-gnu"
  timeout: 3h

# Build kernels
build_kernel_aarch64:
  stage: kernels
  image: ubuntu:22.04
  needs: [build_musl_aarch64, build_glibc_aarch64]
  script:
    - cd scripts/bootstrap
    - ./03-linux-kernel.sh
  variables:
    TARGETS: "aarch64"
  timeout: 2h

build_kernel_riscv64:
  stage: kernels
  image: ubuntu:22.04
  needs: [build_musl_riscv64, build_glibc_riscv64]
  script:
    - cd scripts/bootstrap
    - ./03-linux-kernel.sh
  variables:
    TARGETS: "riscv64"
  timeout: 2h

# Build userspace
build_userspace:
  stage: userspace
  image: ubuntu:22.04
  needs: [build_musl_aarch64, build_musl_riscv64, build_glibc_aarch64, build_glibc_riscv64]
  parallel:
    matrix:
      - TARGET: "aarch64-musl"
      - TARGET: "aarch64-glibc"
      - TARGET: "riscv64-musl"
      - TARGET: "riscv64-glibc"
  script:
    - cd scripts/bootstrap
    - ./04-busybox.sh
    - ./05-xbps-cross.sh
  timeout: 1h30m

# Build QEMU user-mode
build_qemu:
  stage: qemu
  image: ubuntu:22.04
  needs: [setup]
  parallel:
    matrix:
      - TARGET: "aarch64"
      - TARGET: "riscv64"
  script:
    - cd scripts/bootstrap
    - ./06-qemu-user.sh
  timeout: 1h

# Setup chroots
setup_chroots:
  stage: chroots
  image: ubuntu:22.04
  needs: [build_userspace, build_qemu]
  parallel:
    matrix:
      - TARGET: "aarch64-musl"
      - TARGET: "aarch64-glibc"
      - TARGET: "riscv64-musl"
      - TARGET: "riscv64-glibc"
  script:
    - cd scripts/bootstrap
    - sudo ./07-chroot-setup.sh
  timeout: 1h

# Build ISOs
build_iso_arm64:
  stage: isos
  image: ubuntu:22.04
  needs: [build_kernel_aarch64, build_userspace, setup_chroots]
  script:
    - cd scripts/bootstrap
    - ./08-mkiso-arm64.sh
  artifacts:
    expire_in: 30d
    paths:
      - dist/iso/arm64/*.iso
      - dist/iso/arm64/*.img.xz
  timeout: 1h30m

build_iso_riscv64:
  stage: isos
  image: ubuntu:22.04
  needs: [build_kernel_riscv64, build_userspace, setup_chroots]
  script:
    - cd scripts/bootstrap
    - ./09-mkiso-riscv64.sh
  artifacts:
    expire_in: 30d
    paths:
      - dist/iso/riscv64/*.iso
      - dist/iso/riscv64/*.img.xz
  timeout: 1h30m

# Test with QEMU
test_qemu_arm64:
  stage: test
  image: ubuntu:22.04
  needs: [build_iso_arm64]
  script:
    - cd scripts/bootstrap
    - ./10-qemu-test.sh
  variables:
    TEST_ARCH: "arm64"
  timeout: 30m

test_qemu_riscv64:
  stage: test
  image: ubuntu:22.04
  needs: [build_iso_riscv64]
  script:
    - cd scripts/bootstrap
    - ./10-qemu-test.sh
  variables:
    TEST_ARCH: "riscv64"
  timeout: 30m

# Build packages
build_packages:
  stage: packages
  image: ubuntu:22.04
  needs: [setup_chroots]
  parallel:
    matrix:
      - TARGET: "aarch64-musl"
      - TARGET: "aarch64-glibc"
      - TARGET: "riscv64-musl"
      - TARGET: "riscv64-glibc"
  script:
    - cd scripts/bootstrap
    - ./12-cross-build-packages.sh
  artifacts:
    expire_in: 30d
    paths:
      - dist/repo/${TARGET}/**/*.xbps
  timeout: 4h

# Release
release:
  stage: release
  image: ubuntu:22.04
  needs: [test_qemu_arm64, test_qemu_riscv64, build_packages]
  if: $CI_COMMIT_TAG =~ /^v/
  script:
    - echo "Creating release for $CI_COMMIT_TAG"
    # Add release creation logic here
  when: manual
EOF

# ============================================================
# Woodpecker CI
# ============================================================

cat > "${WOODPECKER_DIR}/.woodpecker.yml" <<'EOF'
# Woodpecker CI for rustos cross-compilation

pipeline:
  setup:
    image: ubuntu:22.04
    commands:
      - apt-get update && apt-get install -y build-essential git wget curl
      - rustup target add aarch64-unknown-linux-musl aarch64-unknown-linux-gnu riscv64gc-unknown-linux-musl riscv64gc-unknown-linux-gnu
    volumes:
      - /opt/cross:/opt/cross
      - /opt/chroot:/opt/chroot
      - ~/.cargo:/root/.cargo
      - ~/.rustup:/root/.rustup

  build-musl-aarch64:
    image: ubuntu:22.04
    depends_on: [setup]
    commands:
      - cd scripts/bootstrap && ./01-musl-cross-make.sh
    environment:
      TARGETS: aarch64-linux-musl
    volumes:
      - /opt/cross:/opt/cross

  build-musl-riscv64:
    image: ubuntu:22.04
    depends_on: [setup]
    commands:
      - cd scripts/bootstrap && ./01-musl-cross-make.sh
    environment:
      TARGETS: riscv64-linux-musl
    volumes:
      - /opt/cross:/opt/cross

  build-glibc-aarch64:
    image: ubuntu:22.04
    depends_on: [setup]
    commands:
      - cd scripts/bootstrap && ./02-gcc-cross.sh
    environment:
      TARGETS: aarch64-linux-gnu
    volumes:
      - /opt/cross:/opt/cross

  build-glibc-riscv64:
    image: ubuntu:22.04
    depends_on: [setup]
    commands:
      - cd scripts/bootstrap && ./02-gcc-cross.sh
    environment:
      TARGETS: riscv64-linux-gnu
    volumes:
      - /opt/cross:/opt/cross

  build-kernel-aarch64:
    image: ubuntu:22.04
    depends_on: [build-musl-aarch64, build-glibc-aarch64]
    commands:
      - cd scripts/bootstrap && ./03-linux-kernel.sh
    environment:
      TARGETS: aarch64
    volumes:
      - /opt/cross:/opt/cross
      - /opt/rustos/dist:/opt/rustos/dist

  build-kernel-riscv64:
    image: ubuntu:22.04
    depends_on: [build-musl-riscv64, build-glibc-riscv64]
    commands:
      - cd scripts/bootstrap && ./03-linux-kernel.sh
    environment:
      TARGETS: riscv64
    volumes:
      - /opt/cross:/opt/cross
      - /opt/rustos/dist:/opt/rustos/dist

  build-userspace:
    image: ubuntu:22.04
    depends_on: [build-musl-aarch64, build-musl-riscv64, build-glibc-aarch64, build-glibc-riscv64]
    commands:
      - cd scripts/bootstrap && ./04-busybox.sh && ./05-xbps-cross.sh
    environment:
      TARGETS: aarch64-musl aarch64-glibc riscv64-musl riscv64-glibc
    volumes:
      - /opt/cross:/opt/cross
      - /opt/rustos/dist:/opt/rustos/dist

  build-qemu:
    image: ubuntu:22.04
    depends_on: [setup]
    commands:
      - cd scripts/bootstrap && ./06-qemu-user.sh
    environment:
      TARGETS: aarch64 riscv64
    volumes:
      - /opt/cross:/opt/cross

  setup-chroots:
    image: ubuntu:22.04
    privileged: true
    depends_on: [build-userspace, build-qemu]
    commands:
      - cd scripts/bootstrap && sudo ./07-chroot-setup.sh
    environment:
      TARGETS: aarch64-musl aarch64-glibc riscv64-musl riscv64-glibc
    volumes:
      - /opt/cross:/opt/cross
      - /opt/chroot:/opt/chroot
      - /opt/rustos/dist:/opt/rustos/dist

  build-iso-arm64:
    image: ubuntu:22.04
    depends_on: [build-kernel-aarch64, build-userspace, setup-chroots]
    commands:
      - cd scripts/bootstrap && ./08-mkiso-arm64.sh
    volumes:
      - /opt/cross:/opt/cross
      - /opt/chroot:/opt/chroot
      - /opt/rustos/dist:/opt/rustos/dist

  build-iso-riscv64:
    image: ubuntu:22.04
    depends_on: [build-kernel-riscv64, build-userspace, setup-chroots]
    commands:
      - cd scripts/bootstrap && ./09-mkiso-riscv64.sh
    volumes:
      - /opt/cross:/opt/cross
      - /opt/chroot:/opt/chroot
      - /opt/rustos/dist:/opt/rustos/dist

  test-qemu-arm64:
    image: ubuntu:22.04
    depends_on: [build-iso-arm64]
    commands:
      - cd scripts/bootstrap && ./10-qemu-test.sh
    environment:
      TEST_ARCH: arm64
    volumes:
      - /opt/rustos/dist:/opt/rustos/dist

  test-qemu-riscv64:
    image: ubuntu:22.04
    depends_on: [build-iso-riscv64]
    commands:
      - cd scripts/bootstrap && ./10-qemu-test.sh
    environment:
      TEST_ARCH: riscv64
    volumes:
      - /opt/rustos/dist:/opt/rustos/dist

  build-packages:
    image: ubuntu:22.04
    privileged: true
    depends_on: [setup-chroots]
    commands:
      - cd scripts/bootstrap && ./12-cross-build-packages.sh
    environment:
      TARGETS: aarch64-musl aarch64-glibc riscv64-musl riscv64-glibc
    volumes:
      - /opt/cross:/opt/cross
      - /opt/chroot:/opt/chroot
      - /opt/rustos/dist:/opt/rustos/dist
EOF

# ============================================================
# Helper scripts
# ============================================================

# Local CI runner script
cat > "${CI_DIR}/run-local.sh" <<'EOF'
#!/bin/bash
# Run CI pipeline locally using act or docker

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$(dirname "${SCRIPT_DIR}")")"

usage() {
    cat <<EOU
Usage: $0 [options] <pipeline>

Pipelines:
  github       Run GitHub Actions workflow locally (requires act)
  gitlab       Run GitLab CI pipeline locally (requires gitlab-runner)
  woodpecker   Run Woodpecker pipeline locally (requires woodpecker-cli)
  all          Run all steps sequentially (no CI tool required)

Options:
  --target     Target architecture (default: all)
  --step       Specific step to run (default: all)
  --help       Show this help
EOU
    exit 1
}

PIPELINE=""
TARGET="all"
STEP="all"

while [[ $# -gt 0 ]]; do
    case $1 in
        --target)
            TARGET="$2"
            shift 2
            ;;
        --step)
            STEP="$2"
            shift 2
            ;;
        --help)
            usage
            ;;
        *)
            PIPELINE="$1"
            shift
            ;;
    esac
done

if [[ -z "${PIPELINE}" ]]; then
    usage
fi

case "${PIPELINE}" in
    github)
        if ! command -v act &>/dev/null; then
            echo "act not installed. Install from https://github.com/nektos/act"
            exit 1
        fi
        act -W "${SCRIPT_DIR}/github/workflows/cross-build.yml" --container-architecture linux/amd64
        ;;
    gitlab)
        if ! command -v gitlab-runner &>/dev/null; then
            echo "gitlab-runner not installed"
            exit 1
        fi
        gitlab-runner exec docker --docker-volumes "/opt/cross:/opt/cross:/opt/chroot:/opt/chroot" build-musl-aarch64
        ;;
    woodpecker)
        if ! command -v woodpecker-cli &>/dev/null; then
            echo "woodpecker-cli not installed"
            exit 1
        fi
        woodpecker-cli pipeline exec --repo . --pipeline cross-build
        ;;
    all)
        # Run all bootstrap steps sequentially
        cd "${ROOT_DIR}/scripts/bootstrap"
        ./bootstrap.sh
        ;;
    *)
        echo "Unknown pipeline: ${PIPELINE}"
        usage
        ;;
esac
EOF
chmod +x "${CI_DIR}/run-local.sh"

# CI status badge generator
cat > "${CI_DIR}/generate-badges.sh" <<'EOF'
#!/bin/bash
# Generate CI status badges for README

set -euo pipefail

cat <<'BADGES'
# CI Status Badges

## GitHub Actions
[![Cross-Build](https://github.com/rustos/rustos/actions/workflows/cross-build.yml/badge.svg)](https://github.com/rustos/rustos/actions/workflows/cross-build.yml)
[![Dependencies](https://github.com/rustos/rustos/actions/workflows/dependencies.yml/badge.svg)](https://github.com/rustos/rustos/actions/workflows/dependencies.yml)

## GitLab CI
[![GitLab CI](https://gitlab.com/rustos/rustos/badges/main/pipeline.svg)](https://gitlab.com/rustos/rustos/-/pipelines)

## Woodpecker
[![Woodpecker](https://ci.rustos.org/api/badges/rustos/rustos/status.svg)](https://ci.rustos.org/repos/rustos/rustos)

## Package Repository
[![Packages](https://img.shields.io/badge/packages-available-brightgreen.svg)](https://packages.rustos.org)

## Architectures
[![ARM64](https://img.shields.io/badge/ARM64-supported-blue.svg)](#)
[![RISC-V64](https://img.shields.io/badge/RISC--V64-supported-orange.svg)](#)

## License
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
BADGES
EOF
chmod +x "${CI_DIR}/generate-badges.sh"

# ============================================================
# Documentation
# ============================================================

cat > "${CI_DIR}/README.md" <<'EOF'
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
EOF

success "CI/CD pipeline configurations generated!"
log "GitHub Actions: ${GITHUB_ACTIONS_DIR}"
log "GitLab CI: ${GITLAB_CI_DIR}"
log "Woodpecker: ${WOODPECKER_DIR}"
log "Helper scripts: ${CI_DIR}"