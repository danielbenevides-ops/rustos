<#
.SYNOPSIS
    Example PowerShell script to run RUSTOS QEMU boot tests on Windows.
    
.DESCRIPTION
    This script demonstrates how to use the QEMU boot testing infrastructure.
    Note: On Windows, KVM is not available, so QEMU will use TCG (slow).
    For production testing, use a Linux host with KVM support.
    
.PARAMETER Profile
    Test profile to run: test-minimal, base, desktop, or all
    
.PARAMETER IsoPath
    Path to the ISO file to test
    
.EXAMPLE
    .\test_example.ps1 -Profile test-minimal -IsoPath "C:\isos\rustos-test-minimal.iso"
    
.EXAMPLE
    .\test_example.ps1 -Profile all -MinimalIso "C:\isos\rustos-test-minimal.iso" -BaseIso "C:\isos\rustos-base.iso" -DesktopIso "C:\isos\rustos-desktop.iso"
#>

param(
    [Parameter(Mandatory=$true)]
    [ValidateSet("test-minimal", "base", "desktop", "all")]
    [string]$Profile,
    
    [string]$IsoPath,
    
    [string]$MinimalIso,
    [string]$BaseIso,
    [string]$DesktopIso,
    
    [int]$MemoryMB = 2048,
    [int]$Cpus = 2,
    [switch]$NoKvm,
    [switch]$Vnc,
    [string]$OutputDir = "test-results",
    [string]$LogLevel = "info"
)

Write-Host "===========================================" -ForegroundColor Cyan
Write-Host "RUSTOS QEMU Boot Test Runner (PowerShell)" -ForegroundColor Cyan
Write-Host "===========================================" -ForegroundColor Cyan
Write-Host ""

Write-Warning "IMPORTANT: Running on Windows - KVM acceleration NOT available"
Write-Warning "QEMU will use TCG (software emulation) which is significantly slower"
Write-Warning "For full testing with KVM, use a Linux host with /dev/kvm"
Write-Host ""

# Check if QEMU is available
$qemuPath = (Get-Command "qemu-system-x86_64" -ErrorAction SilentlyContinue).Source
if (-not $qemuPath) {
    Write-Error "QEMU not found in PATH. Install QEMU from https://qemu.weilnetz.de/w64/"
    Write-Host "Or install via Chocolatey: choco install qemu" -ForegroundColor Yellow
    exit 1
}
Write-Host "Found QEMU: $qemuPath" -ForegroundColor Green

# Build the test binary if needed
$projectRoot = Resolve-Path "..\..\.."
$cargoBin = "$projectRoot\tests\integration\qemu\target\release\rustos-qemu-test.exe"

if (-not (Test-Path $cargoBin)) {
    Write-Host "Building test binary..." -ForegroundColor Yellow
    Set-Location "$projectRoot\tests\integration\qemu"
    cargo build --release --bin rustos-qemu-test
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Build failed"
        exit 1
    }
}

Write-Host "Using test binary: $cargoBin" -ForegroundColor Green

# Prepare arguments
$args = @(
    "--memory", $MemoryMB.ToString(),
    "--cpus", $Cpus.ToString(),
    "--log-level", $LogLevel,
    "--output", $OutputDir
)

if ($NoKvm) { $args += "--no-kvm" }
if ($Vnc) { $args += "--vnc" }

# Run test based on profile
switch ($Profile) {
    "test-minimal" {
        if (-not $IsoPath) { Write-Error "IsoPath required for test-minimal"; exit 1 }
        if (-not (Test-Path $IsoPath)) { Write-Error "ISO not found: $IsoPath"; exit 1 }
        & $cargoBin test-minimal --iso $IsoPath @args
    }
    "base" {
        if (-not $IsoPath) { Write-Error "IsoPath required for base"; exit 1 }
        if (-not (Test-Path $IsoPath)) { Write-Error "ISO not found: $IsoPath"; exit 1 }
        & $cargoBin test-base --iso $IsoPath @args
    }
    "desktop" {
        if (-not $IsoPath) { Write-Error "IsoPath required for desktop"; exit 1 }
        if (-not (Test-Path $IsoPath)) { Write-Error "ISO not found: $IsoPath"; exit 1 }
        & $cargoBin test-desktop --iso $IsoPath @args
    }
    "all" {
        $allArgs = @()
        if ($MinimalIso) { $allArgs += "--minimal-iso", $MinimalIso }
        if ($BaseIso) { $allArgs += "--base-iso", $BaseIso }
        if ($DesktopIso) { $allArgs += "--desktop-iso", $DesktopIso }
        & $cargoBin test-all @args @allArgs
    }
}

$exitCode = $LASTEXITCODE
if ($exitCode -eq 0) {
    Write-Host "Test completed successfully!" -ForegroundColor Green
} else {
    Write-Error "Test failed with exit code $exitCode"
}
exit $exitCode