<#
.SYNOPSIS
    Clean RustOS cross-compilation toolchain build artifacts
.DESCRIPTION
    This script removes build directories, caches, and optionally toolchains/sysroots.
.NOTES
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ToolchainRoot = "H:\rustos\toolchain",

    [Parameter(Mandatory=$false)]
    [switch]$BuildOnly,      # Only clean build directories

    [Parameter(Mandatory=$false)]
    [switch]$CacheOnly,      # Only clean cache

    [Parameter(Mandatory=$false)]
    [switch]$LogsOnly,       # Only clean logs

    [Parameter(Mandatory=$false)]
    [switch]$Toolchains,     # Clean toolchains (DANGEROUS)

    [Parameter(Mandatory=$false)]
    [switch]$Sysroots,       # Clean sysroots (DANGEROUS)

    [Parameter(Mandatory=$false)]
    [switch]$All,            # Clean everything (DANGEROUS)

    [Parameter(Mandatory=$false)]
    [switch]$Force,          # Skip confirmations

    [Parameter(Mandatory=$false)]
    [switch]$DryRun          # Show what would be deleted
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ToolchainRoot)) {
    Write-Error "Toolchain root not found: $ToolchainRoot"
    exit 1
}

function Confirm-Action {
    param([string]$Message)
    if ($Force) { return $true }
    $response = Read-Host "$Message (y/N)"
    return $response -eq 'y' -or $response -eq 'Y'
}

function Remove-Path {
    param([string]$Path, [string]$Description)
    if (Test-Path $Path) {
        $size = (Get-ChildItem $Path -Recurse -Force -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum
        $sizeMB = [math]::Round($size / 1MB, 2)
        if ($DryRun) {
            Write-Host "[DRY RUN] Would remove $Description: $Path ($sizeMB MB)"
        } else {
            Write-Host "Removing $Description: $Path ($sizeMB MB)..."
            Remove-Item -Recurse -Force -Path $Path -ErrorAction SilentlyContinue
            Write-Host "  Done"
        }
        return $size
    } else {
        Write-Host "$Description not found: $Path"
        return 0
    }
}

$totalSize = 0

Write-Host "=== RustOS Toolchain Cleanup ==="
Write-Host "Root: $ToolchainRoot"
Write-Host "Dry run: $DryRun"
Write-Host ""

# Build directories
if ($BuildOnly -or $All -or (-not $CacheOnly -and -not $LogsOnly -and -not $Toolchains -and -not $Sysroots)) {
    if (Confirm-Action "Clean build directories?") {
        $buildDirs = @(
            "$ToolchainRoot\build",
            "$ToolchainRoot\src"
        )
        foreach ($dir in $buildDirs) {
            $totalSize += Remove-Path $dir "Build directory"
        }
    }
}

# Cache
if ($CacheOnly -or $All -or (-not $BuildOnly -and -not $LogsOnly -and -not $Toolchains -and -not $Sysroots)) {
    if (Confirm-Action "Clean cache directory?")) {
        $totalSize += Remove-Path "$ToolchainRoot\cache" "Cache"
    }
}

# Logs
if ($LogsOnly -or $All -or (-not $BuildOnly -and -not $CacheOnly -and -not $Toolchains -and -not $Sysroots)) {
    if (Confirm-Action "Clean logs directory?")) {
        $totalSize += Remove-Path "$ToolchainRoot\logs" "Logs"
    }
}

# Toolchains (DANGEROUS)
if ($Toolchains -or $All) {
    Write-Warning "This will remove ALL compiled toolchains!"
    if (Confirm-Action "Are you SURE you want to remove toolchains?")) {
        $toolchainDirs = Get-ChildItem "$ToolchainRoot\toolchains" -Directory -ErrorAction SilentlyContinue
        foreach ($dir in $toolchainDirs) {
            if ($dir.Name -ne "qemu") {  # Keep QEMU by default
                $totalSize += Remove-Path $dir.FullName "Toolchain $($dir.Name)"
            }
        }
        # Optionally clean QEMU too
        if (Confirm-Action "Also remove QEMU?")) {
            $totalSize += Remove-Path "$ToolchainRoot\toolchains\qemu" "QEMU"
        }
    }
}

# Sysroots (DANGEROUS)
if ($Sysroots -or $All) {
    Write-Warning "This will remove ALL sysroots!"
    if (Confirm-Action "Are you SURE you want to remove sysroots?")) {
        $sysrootDirs = Get-ChildItem "$ToolchainRoot\sysroots" -Directory -ErrorAction SilentlyContinue
        foreach ($dir in $sysrootDirs) {
            $totalSize += Remove-Path $dir.FullName "Sysroot $($dir.Name)"
        }
    }
}

# Cargo/Rustup (DANGEROUS)
if ($All) {
    Write-Warning "This will remove Rust/Cargo installation!"
    if (Confirm-Action "Are you SURE you want to remove Rust/Cargo?")) {
        $totalSize += Remove-Path "$ToolchainRoot\cargo" "Cargo"
        $totalSize += Remove-Path "$ToolchainRoot\rustup" "Rustup"
    }
}

Write-Host ""
if ($DryRun) {
    Write-Host "[DRY RUN] Total space that would be freed: $([math]::Round($totalSize/1MB, 2)) MB"
} else {
    Write-Host "Total space freed: $([math]::Round($totalSize/1MB, 2)) MB"
    Write-Host "Cleanup complete!"
}