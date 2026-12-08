#!/usr/bin/env pwsh
# pkg-config cross-compilation wrapper for riscv64 (PowerShell)
# Usage: pkg-config-riscv64.ps1 [options] <package>...
#
# This wrapper sets up the correct environment for cross-compilation pkg-config usage.
# It ensures pkg-config only looks in the target sysroot, not the host system.

# Get the toolchain root directory
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ToolchainRoot = Split-Path -Parent $ScriptDir

# Target configuration
$Target = "riscv64"
$Sysroot = Join-Path $ToolchainRoot "install\sysroot\$Target"

# Verify sysroot exists
if (-not (Test-Path $Sysroot)) {
    Write-Error "Sysroot not found at $Sysroot"
    Write-Error "Run .\scripts\build-toolchain.ps1 -Target $Target -Stage sysroot first"
    exit 1
}

# Set pkg-config environment variables
$env:PKG_CONFIG_LIBDIR = "$Sysroot\usr\lib\pkgconfig;$Sysroot\usr\share\pkgconfig"
$env:PKG_CONFIG_SYSROOT_DIR = $Sysroot
$env:PKG_CONFIG_PATH = ""

# Find the real pkg-config binary
$RealPkgConfig = $env:PKG_CONFIG_REAL ?? "pkg-config"
if (-not (Get-Command $RealPkgConfig -ErrorAction SilentlyContinue)) {
    Write-Error "pkg-config not found in PATH"
    exit 1
}

# Execute pkg-config with the configured environment
& $RealPkgConfig @args