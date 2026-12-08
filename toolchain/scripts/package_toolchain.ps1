<#
.SYNOPSIS
    Package RustOS cross-compilation toolchain for distribution
.DESCRIPTION
    This script creates a portable archive of the toolchain that can be extracted
    and used on another machine.
.NOTES
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ToolchainRoot = "H:\rustos\toolchain",

    [Parameter(Mandatory=$false)]
    [string]$OutputDir = "H:\rustos\toolchain\dist",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [string]$ToolchainType = "musl",

    [Parameter(Mandatory=$false)]
    [string]$Version = "",

    [Parameter(Mandatory=$false)]
    [switch]$IncludeQEMU,

    [Parameter(Mandatory=$false)]
    [switch]$IncludeLLVM,

    [Parameter(Mandatory=$false)]
    [switch]$IncludeRust,

    [Parameter(Mandatory=$false)]
    [switch]$IncludeCMake,

    [Parameter(Mandatory=$false)]
    [switch]$IncludeSources,

    [Parameter(Mandatory=$false)]
    [switch]$Compress,

    [Parameter(Mandatory=$false)]
    [switch]$Verify
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ToolchainRoot)) {
    Write-Error "Toolchain root not found: $ToolchainRoot"
    exit 1
}

# Load config for version info
$configFile = "$ToolchainRoot\config\targets.toml"
if (Test-Path $configFile) {
    $content = Get-Content $configFile -Raw
    if ($content -match 'version\s*=\s*"([^"]+)"') {
        $configVersion = $matches[1]
    }
}

$VERSION = if ($Version) { $Version } elseif ($configVersion) { $configVersion } else { "dev-$(Get-Date -Format 'yyyyMMdd')" }
$PACKAGE_NAME = "rustos-toolchain-$VERSION"
$PACKAGE_DIR = "$OutputDir\$PACKAGE_NAME"
$ARCHIVE_NAME = "$PACKAGE_NAME.tar.gz"

$null = New-Item -ItemType Directory -Force -Path $OutputDir, $PACKAGE_DIR

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    Write-Host "[$timestamp] [$Level] $Message"
}

function Copy-Directory {
    param([string]$Source, [string]$Dest, [string]$Description)
    if (Test-Path $Source) {
        Write-Log "Copying $Description..."
        Copy-Item -Path $Source -Destination $Dest -Recurse -Force -ErrorAction SilentlyContinue
        $count = (Get-ChildItem $Dest -Recurse -ErrorAction SilentlyContinue).Count
        Write-Log "  Copied $count items"
        return $true
    } else {
        Write-Log "$Description not found: $Source" "WARN"
        return $false
    }
}

function Get-DirectorySize {
    param([string]$Path)
    if (Test-Path $Path) {
        $size = (Get-ChildItem $Path -Recurse -Force -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum
        return [math]::Round($size / 1MB, 2)
    }
    return 0
}

Write-Log "=== Packaging RustOS Toolchain ==="
Write-Log "Version: $VERSION"
Write-Log "Output: $OutputDir"
Write-Log "Targets: $($Targets -join ', ')"

# 1. Copy toolchains
Write-Log ""
Write-Log "--- Copying Toolchains ---"
$toolchainsDir = "$PACKAGE_DIR\toolchains"
$null = New-Item -ItemType Directory -Force -Path $toolchainsDir

foreach ($target in $Targets) {
    $targetConfig = $null
    # Parse config for target info
    if (Test-Path $configFile) {
        $content = Get-Content $configFile -Raw
        if ($content -match "\[target\.$target\].*?triple\s*=\s*\"([^\"]+)\"") {
            $triple = $matches[1]
            $src = "$ToolchainRoot\toolchains\$triple"
            $dst = "$toolchainsDir\$triple"
            Copy-Directory $src $dst "Toolchain $target ($triple)"
        }
    }
}

# 2. Copy LLVM if requested
if ($IncludeLLVM) {
    Write-Log ""
    Write-Log "--- Copying LLVM/Clang ---"
    Copy-Directory "$ToolchainRoot\toolchains\llvm" "$toolchainsDir\llvm" "LLVM/Clang"
}

# 3. Copy QEMU if requested
if ($IncludeQEMU) {
    Write-Log ""
    Write-Log "--- Copying QEMU ---"
    Copy-Directory "$ToolchainRoot\toolchains\qemu" "$toolchainsDir\qemu" "QEMU"
}

# 4. Copy sysroots
Write-Log ""
Write-Log "--- Copying Sysroots ---"
$sysrootsDir = "$PACKAGE_DIR\sysroots"
$null = New-Item -ItemType Directory -Force -Path $sysrootsDir

foreach ($target in $Targets) {
    if (Test-Path $configFile) {
        $content = Get-Content $configFile -Raw
        if ($content -match "\[target\.$target\].*?triple\s*=\s*\"([^\"]+)\"") {
            $triple = $matches[1]
            $src = "$ToolchainRoot\sysroots\$triple"
            $dst = "$sysrootsDir\$triple"
            Copy-Directory $src $dst "Sysroot $target ($triple)"
        }
    }
}

# 5. Copy CMake toolchains
if ($IncludeCMake) {
    Write-Log ""
    Write-Log "--- Copying CMake Toolchains ---"
    Copy-Directory "$ToolchainRoot\cmake" "$PACKAGE_DIR\cmake" "CMake toolchains"
}

# 6. Copy Cargo config
if ($IncludeRust) {
    Write-Log ""
    Write-Log "--- Copying Cargo/Rust Config ---"
    Copy-Directory "$ToolchainRoot\cargo" "$PACKAGE_DIR\cargo" "Cargo config"
}

# 7. Copy pkg-config wrapper
Write-Log ""
Write-Log "--- Copying pkg-config Wrapper ---"
Copy-Directory "$ToolchainRoot\pkg-config" "$PACKAGE_DIR\pkg-config" "pkg-config wrapper"

# 8. Copy scripts (for reference)
if ($IncludeSources) {
    Write-Log ""
    Write-Log "--- Copying Build Scripts ---"
    Copy-Directory "$ToolchainRoot\scripts" "$PACKAGE_DIR\scripts" "Build scripts"
    Copy-Directory "$ToolchainRoot\config" "$PACKAGE_DIR\config" "Configuration"
}

# 9. Create manifest
Write-Log ""
Write-Log "--- Creating Manifest ---"
$manifest = @{
    name = "RustOS Cross-Compilation Toolchain"
    version = $VERSION
    created = Get-Date -Format "yyyy-MM-ddTHH:mm:ssZ"
    toolchain_type = $ToolchainType
    targets = @()
    components = @{
        toolchains = $true
        llvm = $IncludeLLVM
        qemu = $IncludeQEMU
        cmake = $IncludeCMake
        rust = $IncludeRust
        scripts = $IncludeSources
    }
    sizes_mb = @{}
}

foreach ($target in $Targets) {
    if (Test-Path $configFile) {
        $content = Get-Content $configFile -Raw
        if ($content -match "\[target\.$target\].*?triple\s*=\s*\"([^\"]+)\"") {
            $triple = $matches[1]
            $targetConfig = $content | Select-String -Pattern "\[target\.$target\]" -Context 0,20
            $manifest.targets += @{
                name = $target
                triple = $triple
                rust_target = if ($targetConfig.Context.PostContext -match 'rust_target\s*=\s*"([^"]+)"') { $matches[1] } else { "" }
            }
        }
    }
}

# Calculate sizes
$manifest.sizes_mb.toolchains = Get-DirectorySize "$PACKAGE_DIR\toolchains"
$manifest.sizes_mb.sysroots = Get-DirectorySize "$PACKAGE_DIR\sysroots"
$manifest.sizes_mb.cmake = Get-DirectorySize "$PACKAGE_DIR\cmake"
$manifest.sizes_mb.cargo = Get-DirectorySize "$PACKAGE_DIR\cargo"
$manifest.sizes_mb.pkg_config = Get-DirectorySize "$PACKAGE_DIR\pkg-config"
if ($IncludeSources) {
    $manifest.sizes_mb.scripts = Get-DirectorySize "$PACKAGE_DIR\scripts"
    $manifest.sizes_mb.config = Get-DirectorySize "$PACKAGE_DIR\config"
}

$manifestJson = $manifest | ConvertTo-Json -Depth 10
Set-Content -Path "$PACKAGE_DIR\MANIFEST.json" -Value $manifestJson -Encoding UTF8

# Create README for package
$packageReadme = @"
# RustOS Cross-Compilation Toolchain $VERSION

This package contains a complete cross-compilation toolchain for the following targets:
$($Targets | ForEach-Object { "- $_" } -join "`n")

## Contents

- \`toolchains/\` - Cross-compilation toolchains (musl-based)
- \`sysroots/\` - Target sysroots with headers and libraries
- \`cmake/\` - CMake toolchain files
- \`cargo/\` - Cargo configuration for cross-compilation
- \`pkg-config/\` - pkg-config cross-compilation wrapper

## Quick Start

### Environment Setup

\`\`\`bash
# Linux/macOS
export RUSTOS_TOOLCHAIN_ROOT=/path/to/extracted/toolchain
export PATH=\$RUSTOS_TOOLCHAIN_ROOT/toolchains/qemu/bin:\$RUSTOS_TOOLCHAIN_ROOT/toolchains/qemu/wrappers:\$PATH
source \$RUSTOS_TOOLCHAIN_ROOT/cargo/env

# Windows PowerShell
\$env:RUSTOS_TOOLCHAIN_ROOT = "C:\path\to\extracted\toolchain"
\$env:PATH += ";\$env:RUSTOS_TOOLCHAIN_ROOT\toolchains\qemu\bin;\$env:RUSTOS_TOOLCHAIN_ROOT\toolchains\qemu\wrappers"
. \$env:RUSTOS_TOOLCHAIN_ROOT\cargo\env
\`\`\`

### Cross-Compiling with Cargo

\`\`\`bash
cargo build --target aarch64-unknown-linux-musl --release
\`\`\`

### Cross-Compiling with CMake

\`\`\`bash
cmake -DCMAKE_TOOLCHAIN_FILE=\$RUSTOS_TOOLCHAIN_ROOT/cmake/aarch64-linux-musl.cmake \
      -DCMAKE_BUILD_TYPE=Release \
      -B build_aarch64 .
cmake --build build_aarch64 --config Release
\`\`\`

### Running with QEMU

\`\`\`bash
\$RUSTOS_TOOLCHAIN_ROOT/toolchains/qemu/wrappers/qemu-aarch64-user ./myapp
\`\`\`

## Toolchain Details

$(foreach ($target in $Targets) {
    if (Test-Path $configFile) {
        $content = Get-Content $configFile -Raw
        if ($content -match "\[target\.$target\].*?triple\s*=\s*\"([^\"]+)\".*?rust_target\s*=\s*\"([^\"]+)\"") {
            "### $target
- Triple: $($matches[1])
- Rust Target: $($matches[2])
"
        }
    }
})

## License

Individual components retain their original licenses:
- musl: MIT
- LLVM/Clang: Apache-2.0 WITH LLVM-exception
- QEMU: GPL-2.0-only
- Rust: MIT OR Apache-2.0

See individual component directories for license files.
"@

Set-Content -Path "$PACKAGE_DIR\README.md" -Value $packageReadme -Encoding UTF8

# 10. Create archive
Write-Log ""
Write-Log "--- Creating Archive ---"
$archivePath = "$OutputDir\$ARCHIVE_NAME"

if ($Compress) {
    Write-Log "Compressing to $archivePath..."
    & tar -czf $archivePath -C $OutputDir $PACKAGE_NAME
    Write-Log "Archive created: $archivePath"

    # Generate checksums
    $sha256 = Get-FileHash -Path $archivePath -Algorithm SHA256 | Select-Object -ExpandProperty Hash
    Set-Content -Path "$archivePath.sha256" -Value "$sha256  $ARCHIVE_NAME" -Encoding UTF8
    Write-Log "SHA256: $sha256"
} else {
    Write-Log "Skipping compression (use -Compress to create archive)"
}

# 11. Verify package
if ($Verify) {
    Write-Log ""
    Write-Log "--- Verifying Package ---"

    # Check essential files
    $essential = @(
        "$PACKAGE_DIR\MANIFEST.json",
        "$PACKAGE_DIR\README.md"
    )

    foreach ($file in $essential) {
        if (Test-Path $file) {
            Write-Log "  ✓ $file"
        } else {
            Write-Log "  ✗ MISSING: $file" "ERROR"
        }
    }

    # Check each target
    foreach ($target in $Targets) {
        if (Test-Path $configFile) {
            $content = Get-Content $configFile -Raw
            if ($content -match "\[target\.$target\].*?triple\s*=\s*\"([^\"]+)\"") {
                $triple = $matches[1]
                $checks = @(
                    "$PACKAGE_DIR\toolchains\$triple\bin\${triple}-gcc",
                    "$PACKAGE_DIR\sysroots\$triple\usr\include\stdio.h",
                    "$PACKAGE_DIR\sysroots\$triple\usr\lib\libc.a"
                )
                foreach ($check in $checks) {
                    if (Test-Path $check) {
                        Write-Log "  ✓ $target: $(Split-Path $check -Leaf)"
                    } else {
                        Write-Log "  ✗ $target: MISSING $(Split-Path $check -Leaf)" "WARN"
                    }
                }
            }
        }
    }
}

# Summary
Write-Log ""
Write-Log "=== Package Summary ==="
Write-Log "Package directory: $PACKAGE_DIR"
Write-Log "Toolchains size: $($manifest.sizes_mb.toolchains) MB"
Write-Log "Sysroots size: $($manifest.sizes_mb.sysroots) MB"
Write-Log "CMake size: $($manifest.sizes_mb.cmake) MB"
Write-Log "Cargo size: $($manifest.sizes_mb.cargo) MB"
if ($Compress) {
    $archiveSize = Get-DirectorySize $archivePath
    Write-Log "Archive size: $archiveSize MB"
    Write-Log "Archive: $archivePath"
    Write-Log "Checksum: $archivePath.sha256"
}
Write-Log ""
Write-Log "To use the toolchain:"
Write-Log "  1. Extract: tar -xzf $ARCHIVE_NAME"
Write-Log "  2. Source environment: source cargo/env (or . cargo/env.ps1 on Windows)"
Write-Log "  3. Cross-compile: cargo build --target <target>"
Write-Log ""
Write-Log "Done!"