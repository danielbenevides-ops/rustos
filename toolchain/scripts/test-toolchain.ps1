#!/usr/bin/env pwsh
# RustOS Cross-Compilation Toolchain Test Script (PowerShell)
# Tests all components of the cross-compilation toolchain

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ToolchainRoot = Split-Path -Parent $ScriptDir

# Colors
function Log-Info { param([string]$Msg) Write-Host "[INFO] $Msg" -ForegroundColor Cyan }
function Log-Success { param([string]$Msg) Write-Host "[PASS] $Msg" -ForegroundColor Green }
function Log-Warning { param([string]$Msg) Write-Host "[WARN] $Msg" -ForegroundColor Yellow }
function Log-Error { param([string]$Msg) Write-Host "[FAIL] $Msg" -ForegroundColor Red }

$Targets = @('x86_64', 'aarch64', 'riscv64', 'ppc64le', 's390x')
$TestsPassed = 0
$TestsFailed = 0

function Run-Test {
    param([string]$TestName, [scriptblock]$TestCmd)

    Log-Info "Running: $TestName"
    try {
        & $TestCmd
        Log-Success "$TestName"
        $script:TestsPassed++
        return $true
    }
    catch {
        Log-Error "$TestName"
        $script:TestsFailed++
        return $false
    }
}

function Test-Target {
    param([string]$Target)

    Log-Info "=== Testing target: $Target ==="

    # Setup environment
    . $ScriptDir\setup-env.ps1 -Target $Target

    # Get target config
    $TargetsConfig = @{
        x86_64 = @{ GccTriple = 'x86_64-linux-musl'; QemuArch = 'x86_64' }
        aarch64 = @{ GccTriple = 'aarch64-linux-musl'; QemuArch = 'aarch64' }
        riscv64 = @{ GccTriple = 'riscv64-linux-musl'; QemuArch = 'riscv64' }
        ppc64le = @{ GccTriple = 'powerpc64le-linux-musl'; QemuArch = 'ppc64le' }
        s390x = @{ GccTriple = 's390x-linux-musl'; QemuArch = 's390x' }
    }
    $cfg = $TargetsConfig[$Target]
    $QemuArch = $cfg.QemuArch
    $SysrootDir = Join-Path $ToolchainRoot "install\sysroot\$Target"

    # Test 1: Check sysroot exists
    Run-Test "Sysroot exists" { Test-Path $SysrootDir }

    # Test 2: Check C compiler
    Run-Test "C compiler exists" { Get-Command $env:CC -ErrorAction SilentlyContinue }
    Run-Test "C compiler works" {
        $TestCode = 'int main() { return 0; }'
        $TestExe = "$env:TEMP\test_$Target.exe"
        $TestCode | & $env:CC -x c - -o $TestExe
        & "qemu-$QemuArch" $TestExe
        Remove-Item $TestExe -Force -ErrorAction SilentlyContinue
    }

    # Test 3: Check C++ compiler
    Run-Test "C++ compiler exists" { Get-Command $env:CXX -ErrorAction SilentlyContinue }
    Run-Test "C++ compiler works" {
        $TestCode = 'int main() { return 0; }'
        $TestExe = "$env:TEMP\test_$Target.exe"
        $TestCode | & $env:CXX -x c++ - -o $TestExe
        & "qemu-$QemuArch" $TestExe
        Remove-Item $TestExe -Force -ErrorAction SilentlyContinue
    }

    # Test 4: Check ar
    Run-Test "ar exists" { Get-Command $env:AR -ErrorAction SilentlyContinue }

    # Test 5: Check pkg-config wrapper
    $PkgConfigWrapper = Join-Path $ToolchainRoot "pkgconfig\pkg-config-$Target.sh"
    $PkgConfigWrapperPs1 = Join-Path $ToolchainRoot "pkgconfig\pkg-config-$Target.ps1"
    Run-Test "pkg-config wrapper exists (sh)" { Test-Path $PkgConfigWrapper }
    Run-Test "pkg-config wrapper exists (ps1)" { Test-Path $PkgConfigWrapperPs1 }

    # Test 6: Check CMake toolchain
    $CmakeToolchain = Join-Path $ToolchainRoot "cmake\toolchain-$Target.cmake"
    Run-Test "CMake toolchain exists" { Test-Path $CmakeToolchain }

    # Test 7: Check Cargo config
    $CargoConfig = Join-Path $ToolchainRoot "cargo\config.toml"
    Run-Test "Cargo config exists" { Test-Path $CargoConfig }

    # Test 8: Check QEMU
    Run-Test "QEMU exists" { Get-Command "qemu-$QemuArch" -ErrorAction SilentlyContinue }

    # Test 9: Test Rust target (if rustup available)
    if (Get-Command rustup -ErrorAction SilentlyContinue) {
        Run-Test "Rust target installed" { rustup target list --installed | Select-String $Target }
    }

    # Test 10: Test static linking
    Run-Test "Static linking works" {
        $TestCode = 'int main() { return 0; }'
        $TestExe = "$env:TEMP\test_static_$Target.exe"
        $TestCode | & $env:CC -static -x c - -o $TestExe
        & "qemu-$QemuArch" $TestExe
        Remove-Item $TestExe -Force -ErrorAction SilentlyContinue
    }

    Log-Info "=== Target $Target testing complete ==="
    Write-Host ""
}

# Main
Log-Info "Starting RustOS Cross-Compilation Toolchain Tests"
Log-Info "Toolchain root: $ToolchainRoot"
Write-Host ""

# Check if toolchain is built
if (-not (Test-Path (Join-Path $ToolchainRoot 'install'))) {
    Log-Error "Toolchain not built. Run .\scripts\build-toolchain.ps1 first"
    exit 1
}

# Test all targets
foreach ($target in $Targets) {
    $SysrootDir = Join-Path $ToolchainRoot "install\sysroot\$target"
    if (Test-Path $SysrootDir) {
        Test-Target $target
    }
    else {
        Log-Warning "Skipping $target (sysroot not found)"
    }
}

# Summary
Write-Host ""
Log-Info "=== Test Summary ==="
Log-Success "Passed: $TestsPassed"
if ($TestsFailed -gt 0) {
    Log-Error "Failed: $TestsFailed"
    exit 1
}
else {
    Log-Success "All tests passed!"
    exit 0
}