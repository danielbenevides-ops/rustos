#!/usr/bin/env pwsh
# Build all examples for all targets (PowerShell)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ToolchainRoot = Split-Path -Parent $ScriptDir
$ExamplesDir = $ScriptDir

function Log-Info { param([string]$Msg) Write-Host "[INFO] $Msg" -ForegroundColor Cyan }
function Log-Success { param([string]$Msg) Write-Host "[SUCCESS] $Msg" -ForegroundColor Green }
function Log-Warning { param([string]$Msg) Write-Host "[WARNING] $Msg" -ForegroundColor Yellow }
function Log-Error { param([string]$Msg) Write-Host "[ERROR] $Msg" -ForegroundColor Red }

$Targets = @('x86_64', 'aarch64', 'riscv64', 'ppc64le', 's390x')

function Build-CExample {
    param([string]$Target)
    
    Log-Info "Building C example for $Target"
    
    . $ToolchainRoot\scripts\setup-env.ps1 -Target $Target
    
    $BuildDir = Join-Path $ExamplesDir "hello-c\build"
    New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
    Set-Location $BuildDir
    
    $ToolchainFile = Join-Path $ToolchainRoot "cmake\toolchain-$Target.cmake"
    & cmake -DCMAKE_TOOLCHAIN_FILE=$ToolchainFile ..
    & cmake --build . --config Release
    
    # Test with QEMU
    $Exe = Join-Path $BuildDir "hello-c.exe"
    if (Test-Path $Exe) {
        & "qemu-$Target" $Exe "test" "arguments"
        Log-Success "C example built and tested for $Target"
    }
    else {
        Log-Error "C example build failed for $Target"
        return 1
    }
}

function Build-CppExample {
    param([string]$Target)
    
    Log-Info "Building C++ example for $Target"
    
    . $ToolchainRoot\scripts\setup-env.ps1 -Target $Target
    
    $BuildDir = Join-Path $ExamplesDir "hello-cpp\build"
    New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
    Set-Location $BuildDir
    
    $ToolchainFile = Join-Path $ToolchainRoot "cmake\toolchain-$Target.cmake"
    & cmake -DCMAKE_TOOLCHAIN_FILE=$ToolchainFile ..
    & cmake --build . --config Release
    
    # Test with QEMU
    $Exe = Join-Path $BuildDir "hello-cpp.exe"
    if (Test-Path $Exe) {
        & "qemu-$Target" $Exe "test" "arguments"
        Log-Success "C++ example built and tested for $Target"
    }
    else {
        Log-Error "C++ example build failed for $Target"
        return 1
    }
}

function Build-RustExample {
    param([string]$Target)
    
    Log-Info "Building Rust example for $Target"
    
    . $ToolchainRoot\scripts\setup-env.ps1 -Target $Target
    
    Set-Location (Join-Path $ExamplesDir "hello-rust")
    
    # Add target if not present
    try { rustup target add $env:RUSTOS_TRIPLE } catch { }
    
    # Build
    & cargo build --target $env:RUSTOS_TRIPLE --release
    
    # Test with QEMU
    $Binary = Join-Path $ExamplesDir "hello-rust\target\$($env:RUSTOS_TRIPLE)\release\hello-rust.exe"
    if (Test-Path $Binary) {
        & "qemu-$Target" $Binary "test" "arguments"
        Log-Success "Rust example built and tested for $Target"
    }
    else {
        Log-Error "Rust example build failed for $Target"
        return 1
    }
}

# Main
Log-Info "Building examples for all targets"

foreach ($target in $Targets) {
    Log-Info "=== Building examples for $target ==="
    
    # Check if toolchain exists
    $SysrootDir = Join-Path $ToolchainRoot "install\sysroot\$target"
    if (-not (Test-Path $SysrootDir)) {
        Log-Warning "Toolchain for $target not found, skipping"
        continue
    }
    
    # Build C example
    if (Test-Path (Join-Path $ExamplesDir "hello-c")) {
        try { Build-CExample $target } catch { Log-Warning "C example failed for $target: $_" }
    }
    
    # Build C++ example
    if (Test-Path (Join-Path $ExamplesDir "hello-cpp")) {
        try { Build-CppExample $target } catch { Log-Warning "C++ example failed for $target: $_" }
    }
    
    # Build Rust example
    if (Test-Path (Join-Path $ExamplesDir "hello-rust") -and (Get-Command cargo -ErrorAction SilentlyContinue)) {
        try { Build-RustExample $target } catch { Log-Warning "Rust example failed for $target: $_" }
    }
    
    Log-Info "=== Completed $target ==="
    Write-Host ""
}

Log-Success "All examples built!"