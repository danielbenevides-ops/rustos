<#
.SYNOPSIS
    Set up Rust cross-compilation toolchain with rustup targets
.DESCRIPTION
    This script installs rustup, adds cross-compilation targets for all supported architectures,
    and configures Cargo for cross-compilation with appropriate linkers and runners.
.NOTES
    Requires: Internet connection for downloading rustup and targets
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [string]$RustVersion = "stable",

    [Parameter(Mandatory=$false)]
    [switch]$SkipExisting,

    [Parameter(Mandatory=$false)]
    [switch]$Verbose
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
$rustConfig = $config["rust"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))
$SKIP_EXISTING = $SkipExisting -or ([bool]::TryParse($globalConfig["skip_existing"], [ref]$null))
$RUST_VERSION = $RustVersion
$CARGO_TARGET_DIR = $config["cargo"]["target_dir"] ?? "$PREFIX/cargo/targets"

# Create directories
$null = New-Item -ItemType Directory -Force -Path $LOG_DIR, $CARGO_TARGET_DIR

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/rust-cross.log" -Value $logMessage
}

function Invoke-CommandLogged {
    param([string]$Command, [string]$WorkingDir, [string]$LogFile)
    Write-Log "Executing: $Command" "DEBUG"
    $startTime = Get-Date
    try {
        $output = & $Command 2>&1 | Tee-Object -Variable cmdOutput
        $exitCode = $LASTEXITCODE
        $duration = (Get-Date) - $startTime
        if ($exitCode -ne 0) {
            Write-Log "Command failed with exit code $exitCode (took $($duration.TotalSeconds)s): $Command" "ERROR"
            $cmdOutput | ForEach-Object { Write-Log $_ "ERROR" }
            return $false
        } else {
            Write-Log "Command succeeded (took $($duration.TotalSeconds)s): $Command" "DEBUG"
            if ($VERBOSE) { $cmdOutput | ForEach-Object { Write-Log $_ "DEBUG" } }
            return $true
        }
    } catch {
        Write-Log "Exception: $($_.Exception.Message)" "ERROR"
        return $false
    }
}

function Get-TargetConfig {
    param([string]$Target)
    return $config["target.$Target"]
}

function Install-Rustup {
    $rustupHome = "$PREFIX/rustup"
    $cargoHome = "$PREFIX/cargo"
    $env:RUSTUP_HOME = $rustupHome
    $env:CARGO_HOME = $cargoHome

    $rustupExe = "$cargoHome/bin/rustup.exe"
    if (Test-Path $rustupExe) {
        Write-Log "rustup already installed at $rustupExe"
        return $true
    }

    Write-Log "Installing rustup..."
    $null = New-Item -ItemType Directory -Force -Path $rustupHome, $cargoHome

    # Download and install rustup-init
    $rustupInitUrl = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe"
    $rustupInitPath = "$CACHE_DIR/rustup-init.exe"
    $null = New-Item -ItemType Directory -Force -Path $globalConfig["cache_dir"]

    try {
        Write-Log "Downloading rustup-init.exe..."
        Invoke-WebRequest -Uri $rustupInitUrl -OutFile $rustupInitPath -UseBasicParsing
    } catch {
        Write-Log "Failed to download rustup-init.exe: $($_.Exception.Message)" "ERROR"
        return $false
    }

    $installArgs = "-y --default-toolchain $RUST_VERSION --profile $($rustConfig.profile) --no-modify-path"
    if (-not (Invoke-CommandLogged "& '$rustupInitPath' $installArgs" $CACHE_DIR "$LOG_DIR/rustup-install.log")) {
        return $false
    }

    # Add to PATH for this session
    $env:PATH += ";$cargoHome/bin"
    return $true
}

function Add-RustTargets {
    param([string[]]$Targets)

    $rustupExe = "$PREFIX/cargo/bin/rustup.exe"
    if (-not (Test-Path $rustupExe)) {
        Write-Log "rustup not found at $rustupExe" "ERROR"
        return $false
    }

    $env:RUSTUP_HOME = "$PREFIX/rustup"
    $env:CARGO_HOME = "$PREFIX/cargo"
    $env:PATH += ";$env:CARGO_HOME/bin"

    $installedTargets = & $rustupExe target list --installed | ForEach-Object { $_.Trim() }

    foreach ($target in $Targets) {
        $targetConfig = Get-TargetConfig $target
        $rustTarget = $targetConfig["rust_target"]

        if ($rustTarget -in $installedTargets) {
            if ($SKIP_EXISTING) {
                Write-Log "Target $rustTarget already installed, skipping"
                continue
            }
        }

        Write-Log "Adding Rust target: $rustTarget"
        if (-not (Invoke-CommandLogged "& '$rustupExe' target add $rustTarget" "$PREFIX" "$LOG_DIR/rust-target-$rustTarget.log")) {
            Write-Log "Failed to add target: $rustTarget" "ERROR"
            return $false
        }
    }

    # Install additional components
    $components = $rustConfig.components -split ","
    foreach ($component in $components) {
        $component = $component.Trim()
        Write-Log "Installing component: $component"
        if (-not (Invoke-CommandLogged "& '$rustupExe' component add $component" "$PREFIX" "$LOG_DIR/rust-component-$component.log")) {
            Write-Log "Failed to install component: $component" "WARN"
        }
    }

    return $true
}

function Generate-CargoConfig {
    param([string[]]$Targets)

    $cargoConfigDir = "$PREFIX/cargo"
    $cargoConfigFile = "$cargoConfigDir/config.toml"

    Write-Log "Generating Cargo config at $cargoConfigFile"

    $configContent = @"
# Cargo cross-compilation configuration
# Generated by setup_rust_cross.ps1

[build]
# Default target (can be overridden with --target)
# target = "x86_64-unknown-linux-musl"
jobs = 0
incremental = true

# Target-specific configuration
"@

    foreach ($target in $Targets) {
        $targetConfig = Get-TargetConfig $target
        $rustTarget = $targetConfig["rust_target"]
        $triple = $targetConfig["triple"]
        $toolchainDir = "$PREFIX/toolchains/$triple"
        $llvmDir = "$PREFIX/toolchains/llvm"

        # Determine linker
        $linker = if (Test-Path "$toolchainDir/bin/${triple}-gcc") {
            "$toolchainDir/bin/${triple}-gcc"
        } elseif (Test-Path "$llvmDir/bin/${triple}-clang") {
            "$llvmDir/bin/${triple}-clang"
        } else {
            "$toolchainDir/bin/${triple}-gcc"  # default fallback
        }

        # Determine runner (QEMU user-mode)
        $qemuArch = $targetConfig["qemu_arch"]
        $runner = "qemu-$qemuArch -L $PREFIX/sysroots/$triple"

        $configContent += @"
[target.$rustTarget]
linker = "$linker"
runner = "$runner"
ar = "$toolchainDir/bin/${triple}-ar"
objcopy = "$toolchainDir/bin/${triple}-objcopy"
objdump = "$toolchainDir/bin/${triple}-objdump"
readobj = "$toolchainDir/bin/${triple}-readobj"
strip = "$toolchainDir/bin/${triple}-strip"

# Use musl libc
rustflags = [
    "-C", "target-feature=+crt-static",
    "-C", "link-arg=-static",
    "-L", "$PREFIX/sysroots/$triple/lib",
    "-L", "$PREFIX/sysroots/$triple/usr/lib",
]

"@
    }

    # Add global settings
    $configContent += @"
# Global settings
[target.x86_64-unknown-linux-musl]
# Native target (if building on Linux)

[net]
git-fetch-with-cli = true

[profile.release]
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true

[profile.release-with-debuginfo]
inherits = "release"
debug = true
split-debuginfo = "unpacked"

# Registry configuration
[registries.crates-io]
index = "https://github.com/rust-lang/crates.io-index"

# Source replacement for faster downloads in China (optional)
# [source.crates-io]
# replace-with = "ustc"
# [source.ustc]
# registry = "https://mirrors.ustc.edu.cn/crates.io-index"
"@

    Set-Content -Path $cargoConfigFile -Value $configContent -Encoding UTF8
    Write-Log "Cargo config generated successfully"
    return $true
}

function Generate-TargetSpecs {
    param([string[]]$Targets)

    $targetSpecDir = "$CARGO_TARGET_DIR"
    $null = New-Item -ItemType Directory -Force -Path $targetSpecDir

    Write-Log "Generating target specification JSON files in $targetSpecDir"

    foreach ($target in $Targets) {
        $targetConfig = Get-TargetConfig $target
        $rustTarget = $targetConfig["rust_target"]
        $triple = $targetConfig["triple"]
        $cpu = $targetConfig["cpu"]
        $abi = $targetConfig["abi"]
        $endian = $targetConfig["endian"]

        $spec = @{
            llvm-target = $triple
            target-endian = $endian
            target-pointer-width = "64"
            target-c-integer-width = "64"
            data-layout = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-f80:128-n8:16:32:64-S128"
            arch = $targetConfig["arch"]
            target-env = "musl"
            target-vendor = "unknown"
            os = "linux"
            linker = "$PREFIX/toolchains/$triple/bin/${triple}-gcc"
            linker-flavor = "gcc"
            llvm-abiname = $abi
            cpu = $cpu
            features = "+crt-static"
            dynamic-linking = $false
            executables = $true
            relocation-model = "static"
            code-model = "kernel"
            disable-redzone = $true
            frame-pointer = "always"
            function-sections = $true
            eh-frame-header = $false
            emit-debug-gdb-scripts = $false
            llvm-args = @()
            link-args = @(
                "-Wl,-O1",
                "-Wl,--as-needed",
                "-Wl,-z,now",
                "-Wl,-z,relro",
                "-static",
                "-L$PREFIX/sysroots/$triple/lib",
                "-L$PREFIX/sysroots/$triple/usr/lib"
            )
            link-env = @()
            pre-link-args = @{
                gcc = @(
                    "-Wl,-O1",
                    "-Wl,--as-needed",
                    "-Wl,-z,now",
                    "-Wl,-z,relro"
                )
            }
            post-link-args = @{
                gcc = @("-static")
            }
            crt-static-allows-dylibs = $false
            crt-static-default = $true
            crt-static-respected = $true
            stack-probes = @{ kind = "inline-asm" }
            target-family = @("unix")
            is-like-linux = $true
            is-like-wasi = $false
            default-dwarf-version = 4
            allow-dwarf5 = $true
            eh-frame-header = $false
            requires-uwtable = $true
            supported-sanitizers = @()
            default-codegen-units = 1
            default-codegen-backend = "llvm"
        }

        $specJson = $spec | ConvertTo-Json -Depth 10 -Compress
        $specPath = "$targetSpecDir/$rustTarget.json"
        Set-Content -Path $specPath -Value $specJson -Encoding UTF8
        Write-Log "Generated target spec: $specPath"
    }
}

# Main execution
Write-Log "=== Rust cross-compilation setup started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "Targets: $($Targets -join ', ')"
Write-Log "Rust Version: $RUST_VERSION"

if (-not (Install-Rustup)) {
    Write-Log "Failed to install rustup" "ERROR"
    exit 1
}

$rustTargets = @()
foreach ($target in $Targets) {
    $targetConfig = Get-TargetConfig $target
    $rustTargets += $targetConfig["rust_target"]
}

if (-not (Add-RustTargets $rustTargets)) {
    Write-Log "Failed to add Rust targets" "ERROR"
    exit 1
}

if (-not (Generate-CargoConfig $Targets)) {
    Write-Log "Failed to generate Cargo config" "ERROR"
    exit 1
}

if (-not (Generate-TargetSpecs $Targets)) {
    Write-Log "Failed to generate target specs" "ERROR"
    exit 1
}

Write-Log "=== Rust cross-compilation setup completed successfully ==="
Write-Log "Cargo config: $PREFIX/cargo/config.toml"
Write-Log "Target specs: $CARGO_TARGET_DIR"
Write-Log "Rustup home: $PREFIX/rustup"
Write-Log "Cargo home: $PREFIX/cargo"
exit 0