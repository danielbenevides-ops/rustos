<#
.SYNOPSIS
    Setup environment for RustOS cross-compilation toolchain
.DESCRIPTION
    This script sets up the environment variables and PATH for using the cross-compilation toolchain.
    Source this script in your shell profile or run before building.
.NOTES
    Run with: . H:\rustos\toolchain\scripts\setup_env.ps1
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ToolchainRoot = "H:\rustos\toolchain",

    [Parameter(Mandatory=$false)]
    [switch]$Persistent
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ToolchainRoot)) {
    Write-Error "Toolchain root not found: $ToolchainRoot"
    return
}

# Toolchain paths
$CARGO_HOME = "$ToolchainRoot\cargo"
$RUSTUP_HOME = "$ToolchainRoot\rustup"
$TOOLCHAINS_DIR = "$ToolchainRoot\toolchains"
$SYSROOTS_DIR = "$ToolchainRoot\sysroots"
$CMAKE_DIR = "$ToolchainRoot\cmake"
$QEMU_DIR = "$ToolchainRoot\toolchains\qemu"
$PKG_CONFIG_SCRIPT = "$ToolchainRoot\pkg-config\cross-pkg-config.ps1"

# Add to PATH
$newPaths = @(
    "$CARGO_HOME\bin",
    "$RUSTUP_HOME\bin",
    "$QEMU_DIR\bin",
    "$QEMU_DIR\wrappers"
)

foreach ($path in $newPaths) {
    if (Test-Path $path -and ($env:PATH -notlike "*$path*")) {
        $env:PATH += ";$path"
        Write-Host "Added to PATH: $path"
    }
}

# Set environment variables
$env:RUSTUP_HOME = $RUSTUP_HOME
$env:CARGO_HOME = $CARGO_HOME
$env:RUSTOS_TOOLCHAIN_ROOT = $ToolchainRoot
$env:RUSTOS_TOOLCHAINS_DIR = $TOOLCHAINS_DIR
$env:RUSTOS_SYSROOTS_DIR = $SYSROOTS_DIR
$env:RUSTOS_CMAKE_DIR = $CMAKE_DIR
$env:RUSTOS_QEMU_DIR = $QEMU_DIR
$env:PKG_CONFIG_SYSROOT_DIR = ""  # Will be set per-target
$env:PKG_CONFIG_LIBDIR = ""

# Create helper functions
function Get-TargetTriple {
    param([Parameter(Mandatory=$true)][string]$Target)

    $map = @{
        "x86_64" = "x86_64-linux-musl"
        "aarch64" = "aarch64-linux-musl"
        "riscv64" = "riscv64-linux-musl"
        "ppc64le" = "powerpc64le-linux-musl"
        "s390x" = "s390x-linux-musl"
    }
    return $map[$Target] ?? $Target
}

function Get-RustTarget {
    param([Parameter(Mandatory=$true)][string]$Target)

    $map = @{
        "x86_64" = "x86_64-unknown-linux-musl"
        "aarch64" = "aarch64-unknown-linux-musl"
        "riscv64" = "riscv64gc-unknown-linux-musl"
        "ppc64le" = "powerpc64le-unknown-linux-musl"
        "s390x" = "s390x-unknown-linux-musl"
    }
    return $map[$Target] ?? $Target
}

function Get-QemuArch {
    param([Parameter(Mandatory=$true)][string]$Target)

    $map = @{
        "x86_64" = "x86_64"
        "aarch64" = "aarch64"
        "riscv64" = "riscv64"
        "ppc64le" = "ppc64le"
        "s390x" = "s390x"
    }
    return $map[$Target] ?? $Target
}

function Set-TargetEnv {
    param([Parameter(Mandatory=$true)][string]$Target)

    $triple = Get-TargetTriple $Target
    $rustTarget = Get-RustTarget $Target
    $qemuArch = Get-QemuArch $Target
    $sysroot = "$SYSROOTS_DIR\$triple"
    $toolchain = "$TOOLCHAINS_DIR\$triple"

    if (-not (Test-Path $sysroot)) {
        Write-Warning "Sysroot not found: $sysroot"
    }
    if (-not (Test-Path $toolchain)) {
        Write-Warning "Toolchain not found: $toolchain"
    }

    $env:RUSTOS_TARGET = $Target
    $env:RUSTOS_TRIPLE = $triple
    $env:RUSTOS_RUST_TARGET = $rustTarget
    $env:RUSTOS_QEMU_ARCH = $qemuArch
    $env:RUSTOS_SYSROOT = $sysroot
    $env:RUSTOS_TOOLCHAIN = $toolchain
    $env:CC = "$toolchain\bin\${triple}-gcc"
    $env:CXX = "$toolchain\bin\${triple}-g++"
    $env:AR = "$toolchain\bin\${triple}-ar"
    $env:STRIP = "$toolchain\bin\${triple}-strip"
    $env:RANLIB = "$toolchain\bin\${triple}-ranlib"
    $env:PKG_CONFIG_SYSROOT_DIR = $sysroot
    $env:PKG_CONFIG_LIBDIR = "$sysroot\usr\lib\pkgconfig;$sysroot\usr\share\pkgconfig;$sysroot\lib\pkgconfig"

    Write-Host "Environment set for target: $Target ($triple)"
    Write-Host "  Sysroot: $sysroot"
    Write-Host "  Toolchain: $toolchain"
    Write-Host "  Rust target: $rustTarget"
    Write-Host "  QEMU arch: $qemuArch"
}

function Invoke-CrossCompile {
    param(
        [Parameter(Mandatory=$true)][string]$Target,
        [Parameter(Mandatory=$true)][scriptblock]$Command
    )

    Set-TargetEnv $Target
    & $Command
}

function Invoke-Cargo {
    param(
        [Parameter(Mandatory=$true)][string]$Target,
        [Parameter(Mandatory=$true)][string[]]$Args
    )

    $rustTarget = Get-RustTarget $Target
    $triple = Get-TargetTriple $Target
    $qemuArch = Get-QemuArch $Target
    $sysroot = "$SYSROOTS_DIR\$triple"
    $toolchain = "$TOOLCHAINS_DIR\$triple"
    $qemuWrapper = "$QEMU_DIR\wrappers\qemu-$qemuArch-user"

    $env:CARGO_TARGET_$(($rustTarget -replace '-', '_').ToUpper())_LINKER = "$toolchain\bin\${triple}-gcc"
    $env:CARGO_TARGET_$(($rustTarget -replace '-', '_').ToUpper())_RUNNER = $qemuWrapper
    $env:CARGO_TARGET_$(($rustTarget -replace '-', '_').ToUpper())_RUSTFLAGS = "-C target-feature=+crt-static -C link-arg=-static"

    & cargo $Args --target $rustTarget
}

function Invoke-CMake {
    param(
        [Parameter(Mandatory=$true)][string]$Target,
        [Parameter(Mandatory=$true)][string]$SourceDir,
        [Parameter(Mandatory=$false)][string]$BuildDir = "build_$Target",
        [Parameter(Mandatory=$false)][string]$BuildType = "Release",
        [Parameter(Mandatory=$false)][string[]]$ExtraArgs = @()
    )

    $triple = Get-TargetTriple $Target
    $toolchainFile = "$CMAKE_DIR\$triple.cmake"

    if (-not (Test-Path $toolchainFile)) {
        Write-Error "Toolchain file not found: $toolchainFile"
        return
    }

    $args = @(
        "-DCMAKE_TOOLCHAIN_FILE=$toolchainFile",
        "-DCMAKE_BUILD_TYPE=$BuildType",
        "-B", $BuildDir,
        $SourceDir
    ) + $ExtraArgs

    & cmake $args
}

function Invoke-QEMU {
    param(
        [Parameter(Mandatory=$true)][string]$Target,
        [Parameter(Mandatory=$true)][string]$Binary,
        [Parameter(Mandatory=$false)][string[]]$Args = @()
    )

    $qemuArch = Get-QemuArch $Target
    $qemuWrapper = "$QEMU_DIR\wrappers\qemu-$qemuArch-user"

    if (-not (Test-Path $qemuWrapper)) {
        Write-Error "QEMU wrapper not found: $qemuWrapper"
        return
    }

    & $qemuWrapper $Binary $Args
}

function Show-ToolchainInfo {
    Write-Host "=== RustOS Cross-Compilation Toolchain ===" -ForegroundColor Cyan
    Write-Host "Root: $ToolchainRoot"
    Write-Host ""
    Write-Host "Available targets:"
    foreach ($target in @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x")) {
        $triple = Get-TargetTriple $target
        $rustTarget = Get-RustTarget $target
        $sysroot = "$SYSROOTS_DIR\$triple"
        $toolchain = "$TOOLCHAINS_DIR\$triple"

        $status = "✓"
        if (-not (Test-Path $sysroot) -or -not (Test-Path $toolchain)) {
            $status = "✗"
        }
        Write-Host "  $status $target -> $triple ($rustTarget)"
    }
    Write-Host ""
    Write-Host "Available functions:"
    Write-Host "  Set-TargetEnv <target>           - Set environment for target"
    Write-Host "  Invoke-CrossCompile <target> <cmd> - Run command with target env"
    Write-Host "  Invoke-Cargo <target> <args>     - Run cargo for target"
    Write-Host "  Invoke-CMake <target> <src> [build] [type] [args] - Run cmake for target"
    Write-Host "  Invoke-QEMU <target> <binary> [args] - Run binary with QEMU"
    Write-Host ""
    Write-Host "Example usage:"
    Write-Host "  Set-TargetEnv aarch64"
    Write-Host "  Invoke-Cargo aarch64 build --release"
    Write-Host "  Invoke-CMake aarch64 .. build_aarch64 Release"
    Write-Host "  Invoke-QEMU aarch64 ./target/aarch64-unknown-linux-musl/release/myapp"
}

# Export functions
Set-Item -Path "function:Get-TargetTriple" -Value $function:Get-TargetTriple -Force
Set-Item -Path "function:Get-RustTarget" -Value $function:Get-RustTarget -Force
Set-Item -Path "function:Get-QemuArch" -Value $function:Get-QemuArch -Force
Set-Item -Path "function:Set-TargetEnv" -Value $function:Set-TargetEnv -Force
Set-Item -Path "function:Invoke-CrossCompile" -Value $function:Invoke-CrossCompile -Force
Set-Item -Path "function:Invoke-Cargo" -Value $function:Invoke-Cargo -Force
Set-Item -Path "function:Invoke-CMake" -Value $function:Invoke-CMake -Force
Set-Item -Path "function:Invoke-QEMU" -Value $function:Invoke-QEMU -Force
Set-Item -Path "function:Show-ToolchainInfo" -Value $function:Show-ToolchainInfo -Force

# Show info
Show-ToolchainInfo

# Persistent setup (add to profile)
if ($Persistent) {
    $profilePath = $PROFILE.CurrentUserAllHosts
    $setupLine = ". '$PSScriptRoot\setup_env.ps1' -ToolchainRoot '$ToolchainRoot'"
    if (Test-Path $profilePath) {
        $content = Get-Content $profilePath -Raw
        if ($content -notlike "*$setupLine*") {
            Add-Content -Path $profilePath -Value "`n$setupLine"
            Write-Host "Added to PowerShell profile: $profilePath"
        }
    } else {
        Set-Content -Path $profilePath -Value $setupLine
        Write-Host "Created PowerShell profile: $profilePath"
    }
}