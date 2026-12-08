<#
.SYNOPSIS
    Run QEMU Test Automation for RustOS

.DESCRIPTION
    PowerShell wrapper script for running QEMU tests on Windows.
    Handles environment setup, dependency checking, and test execution.

.PARAMETER Arch
    Target architecture (x86_64, aarch64)

.PARAMETER Firmware
    Firmware type (bios, uefi)

.PARAMETER Tests
    Comma-separated list of tests to run (boot,services,network,packages,benchmark)

.PARAMETER Parallel
    Run multiple VMs in parallel

.PARAMETER UpdateBaseline
    Update performance baseline after successful run

.PARAMETER Verbose
    Enable verbose output

.PARAMETER Config
    Path to configuration file

.EXAMPLE
    .\run-tests.ps1 -Arch x86_64 -Firmware bios

.EXAMPLE
    .\run-tests.ps1 -Arch x86_64 -Firmware uefi -Tests boot,services -Verbose

.EXAMPLE
    .\run-tests.ps1 -Parallel -UpdateBaseline
#>

param(
    [Parameter(Mandatory=$false)]
    [ValidateSet('x86_64', 'aarch64', 'i386')]
    [string]$Arch = 'x86_64',

    [Parameter(Mandatory=$false)]
    [ValidateSet('bios', 'uefi')]
    [string]$Firmware = 'bios',

    [Parameter(Mandatory=$false)]
    [string]$Tests = 'all',

    [Parameter(Mandatory=$false)]
    [switch]$Parallel,

    [Parameter(Mandatory=$false)]
    [switch]$UpdateBaseline,

    [Parameter(Mandatory=$false)]
    [switch]$Verbose,

    [Parameter(Mandatory=$false)]
    [string]$Config = 'H:\rustos\tests\qemu\config\qemu-config.yaml'
)

# Set strict mode
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Write-Log {
    param([string]$Message, [string]$Level = 'INFO')
    $timestamp = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'
    Write-Host "[$timestamp] [$Level] $Message"
}

function Check-Prerequisites {
    Write-Log "Checking prerequisites..."

    # Check QEMU
    $qemuPath = "C:\Program Files\qemu\qemu-system-x86_64.exe"
    if (-not (Test-Path $qemuPath)) {
        Write-Log "QEMU not found at $qemuPath" 'ERROR'
        Write-Log "Install with: choco install qemu" 'ERROR'
        return $false
    }
    Write-Log "QEMU found: $qemuPath"

    # Check Python
    try {
        $pythonVersion = python --version 2>&1
        Write-Log "Python: $pythonVersion"
    }
    catch {
        Write-Log "Python not found in PATH" 'ERROR'
        return $false
    }

    # Check Python packages
    $packages = @('paramiko', 'yaml', 'psutil')
    foreach ($pkg in $packages) {
        try {
            python -c "import $pkg" 2>$null
            Write-Log "Python package OK: $pkg"
        }
        catch {
            Write-Log "Missing Python package: $pkg" 'WARN'
            Write-Log "Install with: pip install $pkg" 'WARN'
        }
    }

    # Check disk image
    $imagePath = "C:\rustos\images\rustos-root.qcow2"
    if (-not (Test-Path $imagePath)) {
        Write-Log "RustOS disk image not found at $imagePath" 'WARN'
        Write-Log "Please place rustos-root.qcow2 in C:\rustos\images\" 'WARN'
    }
    else {
        Write-Log "Disk image found: $imagePath"
    }

    # Check firmware files
    $firmwareFiles = @(
        "C:\Program Files\qemu\share\qemu\bios.bin",
        "C:\Program Files\qemu\share\qemu\OVMF_CODE.fd",
        "C:\Program Files\qemu\share\qemu\OVMF_VARS.fd"
    )
    foreach ($fw in $firmwareFiles) {
        if (Test-Path $fw) {
            Write-Log "Firmware found: $fw"
        }
        else {
            Write-Log "Firmware not found: $fw" 'WARN'
        }
    }

    return $true
}

function Run-Tests {
    param(
        [string]$Arch,
        [string]$Firmware,
        [string]$Tests,
        [bool]$Parallel,
        [bool]$UpdateBaseline,
        [bool]$Verbose,
        [string]$Config
    )

    $scriptPath = "H:\rustos\tests\qemu\runner\test_runner.py"
    if (-not (Test-Path $scriptPath)) {
        Write-Log "Test runner not found at $scriptPath" 'ERROR'
        return 1
    }

    $args = @(
        "--config", $Config,
        "--arch", $Arch,
        "--firmware", $Firmware,
        "--report", "H:\rustos\tests\qemu\artifacts\report_${Arch}_${Firmware}_$(Get-Date -Format 'yyyyMMdd_HHmmss').json"
    )

    if ($Tests -ne 'all') {
        $args += "--tests"
        $args += $Tests.Split(',')
    }

    if ($Parallel) {
        $args += "--parallel"
    }

    if ($UpdateBaseline) {
        $args += "--update-baseline"
    }

    if ($Verbose) {
        $args += "--verbose"
    }

    Write-Log "Starting test run..."
    Write-Log "Command: python $scriptPath $($args -join ' ')"

    $startTime = Get-Date
    $exitCode = 0

    try {
        python $scriptPath @args
        $exitCode = $LASTEXITCODE
    }
    catch {
        Write-Log "Test execution failed: $_" 'ERROR'
        $exitCode = 1
    }

    $endTime = Get-Date
    $duration = $endTime - $startTime
    Write-Log "Test run completed in $($duration.TotalMinutes.ToString('F1')) minutes"
    Write-Log "Exit code: $exitCode"

    return $exitCode
}

function Main {
    Write-Log "=== QEMU Test Automation for RustOS ==="
    Write-Log "Architecture: $Arch"
    Write-Log "Firmware: $Firmware"
    Write-Log "Tests: $Tests"
    Write-Log "Parallel: $Parallel"
    Write-Log "Update Baseline: $UpdateBaseline"

    if (-not (Check-Prerequisites)) {
        Write-Log "Prerequisites check failed" 'ERROR'
        exit 1
    }

    $exitCode = Run-Tests -Arch $Arch -Firmware $Firmware -Tests $Tests `
        -Parallel $Parallel -UpdateBaseline $UpdateBaseline -Verbose $Verbose -Config $Config

    if ($exitCode -eq 0) {
        Write-Log "All tests PASSED" 'INFO'
    }
    else {
        Write-Log "Tests FAILED (exit code: $exitCode)" 'ERROR'
    }

    exit $exitCode
}

Main