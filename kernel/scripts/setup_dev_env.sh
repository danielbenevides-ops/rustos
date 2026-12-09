#!/bin/bash
# Development environment setup script
# Installs all dependencies for Rust kernel development

set -e

echo "Setting up Rust-for-Linux development environment..."
echo "=================================================="

# Detect OS
if [[ "$OSTYPE" == "linux-gnu"* ]]; then
    if command -v apt-get &> /dev/null; then
        PKG_MGR="apt-get"
    elif command -v dnf &> /dev/null; then
        PKG_MGR="dnf"
    elif command -v pacman &> /dev/null; then
        PKG_MGR="pacman"
    else
        echo "Unsupported package manager"
        exit 1
    fi
elif [[ "$OSTYPE" == "darwin"* ]]; then
    if command -v brew &> /dev/null; then
        PKG_MGR="brew"
    else
        echo "Homebrew not found. Please install Homebrew first."
        exit 1
    fi
else
    echo "Unsupported OS: $OSTYPE"
    exit 1
fi

# Install system dependencies
echo "Installing system dependencies..."
case $PKG_MGR in
    apt-get)
        sudo apt-get update
        sudo apt-get install -y \
            build-essential \
            libssl-dev \
            libelf-dev \
            bc \
            flex \
            bison \
            dwarves \
            pahole \
            clang \
            llvm \
            lld \
            qemu-system-x86 \
            qemu-system-arm \
            qemu-system-riscv64 \
            qemu-utils \
            gcc-aarch64-linux-gnu \
            gcc-riscv64-linux-gnu \
            libncurses-dev \
            libssl-dev \
            openssl \
            git \
            curl \
            wget
        ;;
    dnf)
        sudo dnf install -y \
            @development-tools \
            openssl-devel \
            elfutils-libelf-devel \
            bc \
            flex \
            bison \
            dwarves \
            pahole \
            clang \
            llvm \
            lld \
            qemu-system-x86 \
            qemu-system-aarch64 \
            qemu-system-riscv64 \
            gcc-aarch64-linux-gnu \
            gcc-riscv64-linux-gnu \
            ncurses-devel \
            git \
            curl \
            wget
        ;;
    pacman)
        sudo pacman -S --needed \
            base-devel \
            openssl \
            elfutils \
            bc \
            flex \
            bison \
            dwarves \
            pahole \
            clang \
            llvm \
            lld \
            qemu-system-x86 \
            qemu-system-arm \
            qemu-system-riscv64 \
            aarch64-linux-gnu-gcc \
            riscv64-linux-gnu-gcc \
            ncurses \
            git \
            curl \
            wget
        ;;
    brew)
        brew install \
            llvm \
            qemu \
            aarch64-elf-gcc \
            riscv64-elf-gcc \
            git \
            curl \
            wget
        ;;
esac

# Install Rust
echo "Installing Rust toolchain..."
if ! command -v rustup &> /dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
fi

rustup toolchain install nightly-2024-01-15
rustup component add rust-src rustfmt clippy --toolchain nightly-2024-01-15
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu --toolchain nightly-2024-01-15

# Install cargo tools
echo "Installing cargo tools..."
cargo install bindgen-cli --version 0.69
cargo install cargo-kbuild
cargo install cargo-audit
cargo install cargo-expand

# Setup kernel headers (if not present)
KDIR="/lib/modules/$(uname -r)/build"
if [ ! -d "$KDIR" ]; then
    echo "Kernel headers not found at $KDIR"
    echo "Installing kernel headers..."
    case $PKG_MGR in
        apt-get)
            sudo apt-get install -y linux-headers-$(uname -r)
            ;;
        dnf)
            sudo dnf install -y kernel-devel-$(uname -r)
            ;;
        pacman)
            sudo pacman -S linux-headers
            ;;
    esac
fi

# Verify kernel has Rust support
if [ -f "$KDIR/.config" ]; then
    if grep -q "CONFIG_RUST=y" "$KDIR/.config"; then
        echo "✓ Kernel has Rust support enabled"
    else
        echo "⚠ Kernel does not have CONFIG_RUST=y"
        echo "  You may need to rebuild your kernel with Rust support"
    fi
fi

echo "=================================================="
echo "Development environment setup complete!"
echo ""
echo "Next steps:"
echo "  cd rustos/kernel"
echo "  make setup-toolchain"
echo "  export KDIR=/lib/modules/$(uname -r)/build"
echo "  make bindgen"
echo "  make modules"
echo ""
echo "For cross-compilation:"
echo "  make cross-aarch64"
echo "  make cross-riscv64"