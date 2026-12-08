<#
.SYNOPSIS
    Generate Rust target specification JSON files
.DESCRIPTION
    Creates target specification JSON files for all supported targets in the cargo/targets directory.
    These specs define the target architecture, ABI, linker, and other properties for cross-compilation.
.NOTES
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [string]$OutputDir = "H:\rustos\toolchain\cargo\targets"
)

$ErrorActionPreference = "Stop"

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
$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"

$null = New-Item -ItemType Directory -Force -Path $OutputDir

function Get-TargetConfig {
    param([string]$Target)
    return $config["target.$Target"]
}

function Generate-TargetSpec {
    param([string]$Target)

    $targetConfig = Get-TargetConfig $Target
    if (-not $targetConfig) {
        Write-Error "No configuration for target: $Target"
        return
    }

    $TRIPLE = $targetConfig["triple"]
    $RUST_TARGET = $targetConfig["rust_target"]
    $ARCH = $targetConfig["arch"]
    $CPU = $targetConfig["cpu"]
    $ABI = $targetConfig["abi"]
    $ENDIAN = $targetConfig["endian"]

    # Architecture-specific data layout
    $dataLayout = switch ($ARCH) {
        "x86_64" { "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-f80:128-n8:16:32:64-S128" }
        "aarch64" { "e-m:e-i8:8:8-i16:16:16-i64:64-i128:128-n32:64-S128" }
        "riscv64" { "e-m:e-p:64:64-i64:64-i128:128-n32:64-S128" }
        "ppc64le" { "e-m:e-i64:64-n32:64-S128" }
        "s390x" { "E-m:e-i64:64-n32:64-S128" }
        default { "e-m:e-p:64:64-i64:64-i128:128-n32:64-S128" }
    }

    # Target features
    $features = switch ($ARCH) {
        "x86_64" { "+crt-static,+sse,+sse2,+fxsr" }
        "aarch64" { "+crt-static,+neon,+fp-armv8" }
        "riscv64" { "+crt-static,+m,+a,+f,+d,+c" }
        "ppc64le" { "+crt-static,+altivec,+vsx" }
        "s390x" { "+crt-static" }
        default { "+crt-static" }
    }

    $spec = @{
        "llvm-target" = $TRIPLE
        "target-endian" = $ENDIAN
        "target-pointer-width" = "64"
        "target-c-integer-width" = "64"
        "data-layout" = $dataLayout
        "arch" = $ARCH
        "target-env" = "musl"
        "target-vendor" = "unknown"
        "os" = "linux"
        "linker" = "$PREFIX/toolchains/$TRIPLE/bin/${TRIPLE}-gcc"
        "linker-flavor" = "gcc"
        "llvm-abiname" = $ABI
        "cpu" = $CPU
        "features" = $features
        "dynamic-linking" = $false
        "executables" = $true
        "relocation-model" = "static"
        "code-model" = "kernel"
        "disable-redzone" = $true
        "frame-pointer" = "always"
        "function-sections" = $true
        "eh-frame-header" = $false
        "emit-debug-gdb-scripts" = $false
        "llvm-args" = @()
        "link-args" = @(
            "-Wl,-O1",
            "-Wl,--as-needed",
            "-Wl,-z,now",
            "-Wl,-z,relro",
            "-static",
            "-L$PREFIX/sysroots/$TRIPLE/lib",
            "-L$PREFIX/sysroots/$TRIPLE/usr/lib"
        )
        "link-env" = @()
        "pre-link-args" = @{
            "gcc" = @(
                "-Wl,-O1",
                "-Wl,--as-needed",
                "-Wl,-z,now",
                "-Wl,-z,relro"
            )
        }
        "post-link-args" = @{
            "gcc" = @("-static")
        }
        "crt-static-allows-dylibs" = $false
        "crt-static-default" = $true
        "crt-static-respected" = $true
        "stack-probes" = @{ "kind" = "inline-asm" }
        "target-family" = @("unix")
        "is-like-linux" = $true
        "is-like-wasi" = $false
        "default-dwarf-version" = 4
        "allow-dwarf5" = $true
        "eh-frame-header" = $false
        "requires-uwtable" = $true
        "supported-sanitizers" = @()
        "default-codegen-units" = 1
        "default-codegen-backend" = "llvm"
        "panic-strategy" = "abort"
    }

    $specJson = $spec | ConvertTo-Json -Depth 10 -Compress
    $specPath = "$OutputDir/$RUST_TARGET.json"
    Set-Content -Path $specPath -Value $specJson -Encoding UTF8
    Write-Host "Generated: $specPath"
}

Write-Host "=== Generating Rust Target Specifications ==="
Write-Host "Output directory: $OutputDir"

foreach ($target in $Targets) {
    Generate-TargetSpec $target
}

Write-Host "Done!"