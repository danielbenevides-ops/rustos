#!/usr/bin/env pwsh
# RustOS Cross-Compilation Toolchain Environment Setup (PowerShell)
# Source this file to set up the cross-compilation environment
# Usage: . scripts/setup-env.ps1 [-Target <target>]

param(
    [Parameter(Position=0)]
    [ValidateSet('x86_64', 'aarch64', 'riscv64', 'ppc64le', 's390x')]
    [string]$Target
)

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ToolchainRoot = Split-Path -Parent $ScriptDir

# Target configurations
$Targets = @{
    x86_64 = @{
        Triple = 'x86_64-unknown-linux-musl'
        GccTriple = 'x86_64-linux-musl'
        LlvmTriple = 'x86_64-pc-linux-gnu'
        QemuArch = 'x86_64'
        Cpu = 'x86-64'
        Endian = 'little'
    }
    aarch64 = @{
        Triple = 'aarch64-unknown-linux-musl'
        GccTriple = 'aarch64-linux-musl'
        LlvmTriple = 'aarch64-linux-gnu'
        QemuArch = 'aarch64'
        Cpu = 'cortex-a57'
        Endian = 'little'
    }
    riscv64 = @{
        Triple = 'riscv64gc-unknown-linux-musl'
        GccTriple = 'riscv64-linux-musl'
        LlvmTriple = 'riscv64-linux-gnu'
        QemuArch = 'riscv64'
        Cpu = 'generic-rv64'
        Endian = 'little'
    }
    ppc64le = @{
        Triple = 'powerpc64le-unknown-linux-musl'
        GccTriple = 'powerpc64le-linux-musl'
        LlvmTriple = 'powerpc64le-linux-gnu'
        QemuArch = 'ppc64le'
        Cpu = 'power9'
        Endian = 'little'
    }
    s390x = @{
        Triple = 's390x-unknown-linux-musl'
        GccTriple = 's390x-linux-musl'
        LlvmTriple = 's390x-linux-gnu'
        QemuArch = 's390x'
        Cpu = 'z13'
        Endian = 'big'
    }
}

function Log-Info { param([string]$Msg) Write-Host "[INFO] $Msg" -ForegroundColor Cyan }
function Log-Success { param([string]$Msg) Write-Host "[SUCCESS] $Msg" -ForegroundColor Green }
function Log-Warning { param([string]$Msg) Write-Host "[WARNING] $Msg" -ForegroundColor Yellow }
function Log-Error { param([string]$Msg) Write-Host "[ERROR] $Msg" -ForegroundColor Red }

function Setup-Target {
    param([string]$TargetName)

    if (-not $Targets.ContainsKey($TargetName)) {
        Log-Error "Unknown target: $TargetName"
        return 1
    }

    $cfg = $Targets[$TargetName]

    $global:RUSTOS_TARGET = $TargetName
    $global:RUSTOS_TRIPLE = $cfg.Triple
    $global:RUSTOS_GCC_TRIPLE = $cfg.GccTriple
    $global:RUSTOS_LLVM_TRIPLE = $cfg.LlvmTriple
    $global:RUSTOS_QEMU_ARCH = $cfg.QemuArch
    $global:RUSTOS_CPU = $cfg.Cpu
    $global:RUSTOS_ENDIAN = $cfg.Endian

    $global:TOOLCHAIN_ROOT = $ToolchainRoot
    $global:BUILD_DIR = Join-Path $ToolchainRoot 'build'
    $global:INSTALL_DIR = Join-Path $ToolchainRoot 'install'
    $global:SOURCE_DIR = Join-Path $ToolchainRoot 'src'
    $global:SYSROOT_DIR = Join-Path $global:INSTALL_DIR "sysroot\$TargetName"

    $env:PATH = "$global:INSTALL_DIR\bin;$global:INSTALL_DIR\gcc-$TargetName\bin;$global:INSTALL_DIR\llvm-$TargetName\bin;$env:PATH"
    $env:PKG_CONFIG_PATH = "$global:SYSROOT_DIR\usr\lib\pkgconfig;$global:SYSROOT_DIR\usr\share\pkgconfig"
    $env:PKG_CONFIG_LIBDIR = "$global:SYSROOT_DIR\usr\lib\pkgconfig;$global:SYSROOT_DIR\usr\share\pkgconfig"
    $env:PKG_CONFIG_SYSROOT_DIR = $global:SYSROOT_DIR

    $env:CC = "$($cfg.GccTriple)-gcc"
    $env:CXX = "$($cfg.GccTriple)-g++"
    $env:AR = "$($cfg.GccTriple)-ar"
    $env:RANLIB = "$($cfg.GccTriple)-ranlib"
    $env:STRIP = "$($cfg.GccTriple)-strip"
    $env:OBJCOPY = "$($cfg.GccTriple)-objcopy"
    $env:OBJDUMP = "$($cfg.GccTriple)-objdump"
    $env:AS = "$($cfg.GccTriple)-as"
    $env:LD = "$($cfg.GccTriple)-ld"
    $env:NM = "$($cfg.GccTriple)-nm"

    $env:CFLAGS = "--sysroot=$global:SYSROOT_DIR -pipe"
    $env:CXXFLAGS = "--sysroot=$global:SYSROOT_DIR -pipe"
    $env:LDFLAGS = "--sysroot=$global:SYSROOT_DIR"
    $env:CPPFLAGS = "--sysroot=$global:SYSROOT_DIR"

    $env:CARGO_TARGET_DIR = Join-Path $ToolchainRoot "target\$TargetName"
    $env:CARGO_CONFIG = Join-Path $ToolchainRoot "cargo\config.toml"

    $env:PKG_CONFIG = "pkg-config"
    $env:PKG_CONFIG_ALLOW_CROSS = "1"

    Log-Success "Environment configured for $TargetName ($($cfg.Triple))"
    Log-Info "SYSROOT: $global:SYSROOT_DIR"
    Log-Info "CC: $env:CC"
    Log-Info "CXX: $env:CXX"
    Log-Info "PKG_CONFIG_PATH: $env:PKG_CONFIG_PATH"
}

# Main
if ($Target) {
    Setup-Target $Target
} else {
    Log-Info "RustOS Cross-Compilation Toolchain Environment"
    Log-Info "Usage: . scripts/setup-env.ps1 -Target <target>"
    Log-Info ""
    Log-Info "Available targets:"
    foreach ($name in $Targets.Keys) {
        $cfg = $Targets[$name]
        Log-Info "  $name  ->  $($cfg.Triple)"
    }
    Log-Info ""
    Log-Info "To use a target, run:"
    Log-Info "  . scripts/setup-env.ps1 -Target x86_64"
    Log-Info "  . scripts/setup-env.ps1 -Target aarch64"
    Log-Info "  etc."
}