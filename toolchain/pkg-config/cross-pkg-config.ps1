<#
.SYNOPSIS
    Cross-compilation pkg-config wrapper
.DESCRIPTION
    This script provides a pkg-config wrapper that correctly handles cross-compilation
    by setting appropriate paths and environment variables for each target.
.NOTES
    Place this script in your PATH as 'pkg-config-<triple>' or use via symlinks.
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string]$Target = "",

    [Parameter(Mandatory=$false)]
    [string[]]$Args = @()
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

# Load configuration
function Load-Config {
    param([string]$Path)
    if (-not (Test-Path $Path)) {
        Write-Error "Config file not found: $Path"
        exit 1
    }
    $content = Get-Content $Path -Raw
    $config = @{}
    $currentSection = ""
    foreach ($line in $content -split "`n") {
        $line = $line.Trim()
        if ($line -match '^\[(.+)\]$') {
            $currentSection = $matches[1]
            $config[$currentSection] = @{}
        } elseif ($line -match '^(\w+)\s*=\s*(.+)$') {
            $key = $matches[1]
            $value = $matches[2].Trim(' "''')
            if ($currentSection) {
                $config[$currentSection][$key] = $value
            } else {
                $config[$key] = $value
            }
        }
    }
    return $config
}

$config = Load-Config $ConfigFile
$globalConfig = $config["global"]
$pkgConfigConfig = $config["pkg_config"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"

# Determine target from script name if not provided
if (-not $Target) {
    $scriptName = $MyInvocation.MyCommand.Name
    if ($scriptName -match 'pkg-config-(.+)') {
        $Target = $matches[1]
    } else {
        Write-Error "Target not specified and cannot be determined from script name"
        exit 1
    }
}

# Find target configuration
$targetConfig = $null
foreach ($section in $config.Keys) {
    if ($section -match '^target\.(.+)$') {
        $t = $matches[1]
        $tc = $config[$section]
        if ($tc["triple"] -eq $Target -or $t -eq $Target) {
            $targetConfig = $tc
            break
        }
    }
}

if (-not $targetConfig) {
    Write-Error "Unknown target: $Target"
    exit 1
}

$TRIPLE = $targetConfig["triple"]
$SYSROOT = "$PREFIX/sysroots/$TRIPLE"
$TOOLCHAIN_DIR = "$PREFIX/toolchains/$TRIPLE"
$LLVM_DIR = "$PREFIX/toolchains/llvm"

# Set up environment variables for cross-compilation
$env:PKG_CONFIG_SYSROOT_DIR = $SYSROOT
$env:PKG_CONFIG_LIBDIR = @(
    "$SYSROOT/usr/lib/pkgconfig",
    "$SYSROOT/usr/share/pkgconfig",
    "$SYSROOT/lib/pkgconfig"
) -join ";"

$env:PKG_CONFIG_PATH = @(
    "$SYSROOT/usr/lib/pkgconfig",
    "$SYSROOT/usr/share/pkgconfig",
    "$SYSROOT/lib/pkgconfig"
) -join ";"

# Prevent pkg-config from using system paths
$env:PKG_CONFIG_ALLOW_SYSTEM_CFLAGS = "1"
$env:PKG_CONFIG_ALLOW_SYSTEM_LIBS = "1"

# Set compiler and tools
$env:CC = "$TOOLCHAIN_DIR/bin/${TRIPLE}-gcc"
$env:CXX = "$TOOLCHAIN_DIR/bin/${TRIPLE}-g++"
$env:AR = "$TOOLCHAIN_DIR/bin/${TRIPLE}-ar"
$env:STRIP = "$TOOLCHAIN_DIR/bin/${TRIPLE}-strip"
$env:RANLIB = "$TOOLCHAIN_DIR/bin/${TRIPLE}-ranlib"

# If LLVM toolchain is preferred
if (Test-Path "$LLVM_DIR/bin/${TRIPLE}-clang") {
    $env:CC = "$LLVM_DIR/bin/${TRIPLE}-clang"
    $env:CXX = "$LLVM_DIR/bin/${TRIPLE}-clang++"
}

# Determine pkg-config binary
$pkgConfigBin = "pkg-config"
if (Test-Path "$TOOLCHAIN_DIR/bin/${TRIPLE}-pkg-config") {
    $pkgConfigBin = "$TOOLCHAIN_DIR/bin/${TRIPLE}-pkg-config"
} elseif (Test-Path "$LLVM_DIR/bin/llvm-pkg-config") {
    $pkgConfigBin = "$LLVM_DIR/bin/llvm-pkg-config"
}

# Execute pkg-config with cross-compilation environment
try {
    & $pkgConfigBin $Args
} catch {
    Write-Error "pkg-config failed: $($_.Exception.Message)"
    exit 1
}