#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Development environment setup for Rust kernel modules (Windows)

.DESCRIPTION
    Installs all dependencies for Rust kernel development on Windows.
    Supports both native Windows and WSL2 development.

.NOTES
    Author: Rust-for-Linux Team
    License: GPL-2.0-only
#>

param(
    [switch]$UseWsl,
    [switch]$InstallKernelHeaders
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Color([string]$Message, [ConsoleColor]$Color = [ConsoleColor]::Green) {
    Write-Host $Message -ForegroundColor $Color
}

Write-Color "Setting up Rust-for-Linux development environment (Windows)..."
Write-Color "=================================================="

# Check for admin rights
$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $IsAdmin) {
    Write-Color "Warning: Not running as Administrator. Some operations may fail." -Color Yellow
}

# Install Chocolatey if not present
if (-not (Get-Command choco -ErrorAction SilentlyContinue)) {
    Write-Color "Installing Chocolatey..." -Color Yellow
    Set-ExecutionPolicy Bypass -Scope Process -Force
    [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072
    iex ((New-Object System.Net.WebClient).DownloadString('https://community.chocolatey.org/install.ps1'))
    $env:PATH += ";$env:ChocolateyInstall\bin"
}

# Install system dependencies via Chocolatey
Write-Color "Installing system dependencies..."
choco install -y \
    llvm \
    clang \
    make \
    git \
    curl \
    wget \
    openssl \
    nasm \
    python3

# Install cross-compilers (via Scoop for better Windows support)
if (-not (Get-Command scoop -ErrorAction SilentlyContinue)) {
    Write-Color "Installing Scoop..." -Color Yellow
    Set-ExecutionPolicy RemoteSigned -Scope CurrentUser -Force
    iex (new-object net.webclient).downloadstring('https://get.scoop.sh')
}

scoop bucket add extras
scoop install -y \
    gcc-arm-none-eabi \
    qemu \
    rustup

# Install Rust
Write-Color "Installing Rust toolchain..."
rustup toolchain install nightly-2024-01-15
rustup component add rust-src rustfmt clippy --toolchain nightly-2024-01-15
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu --toolchain nightly-2024-01-15

# Install cargo tools
Write-Color "Installing cargo tools..."
cargo install bindgen-cli --version 0.69
cargo install cargo-kbuild
cargo install cargo-audit
cargo install cargo-expand

# WSL2 setup
if ($UseWsl) {
    Write-Color "Setting up WSL2..." -Color Yellow
    
    # Enable WSL
    dism.exe /online /enable-feature /featurename:Microsoft-Windows-Subsystem-Linux /all /norestart
    dism.exe /online /enable-feature /featurename:VirtualMachinePlatform /all /norestart
    
    # Install Ubuntu
    wsl --install -d Ubuntu
    
    # Setup in WSL
    wsl bash -c "
        sudo apt-get update
        sudo apt-get install -y build-essential libssl-dev libelf-dev bc flex bison dwarves pahole clang llvm lld qemu-system-x86 qemu-system-arm qemu-system-riscv64 gcc-aarch64-linux-gnu gcc-riscv64-linux-gnu
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        source \$HOME/.cargo/env
        rustup toolchain install nightly-2024-01-15
        rustup component add rust-src rustfmt clippy --toolchain nightly-2024-01-15
        rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu --toolchain nightly-2024-01-15
        cargo install bindgen-cli --version 0.69
        cargo install cargo-kbuild
        cargo install cargo-audit
    "
}

# Kernel headers (for WSL or VM)
if ($InstallKernelHeaders) {
    Write-Color "Kernel headers must be installed in your Linux environment (WSL/VM)" -Color Yellow
    Write-Color "Run: sudo apt-get install linux-headers-\$(uname -r)" -Color Yellow
}

Write-Color "=================================================="
Write-Color "Development environment setup complete!" -Color Green
Write-Color ""
Write-Color "Next steps:"
Write-Color "  cd rustos\kernel"
Write-Color "  make setup-toolchain"
Write-Color "  \$env:KDIR = \"C:\path\to\kernel\build\"  # or WSL path"
Write-Color "  make bindgen"
Write-Color "  make modules"
Write-Color ""
Write-Color "For cross-compilation:"
Write-Color "  make cross-aarch64"
Write-Color "  make cross-riscv64"
Write-Color ""
Write-Color "For WSL development:"
Write-Color "  wsl -d Ubuntu"
Write-Color "  cd /mnt/h/rustos/kernel"
Write-Color "  export KDIR=/lib/modules/\$(uname -r)/build"
Write-Color "  make modules"