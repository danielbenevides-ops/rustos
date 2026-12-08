#!/usr/bin/env pwsh
# RustOS Cross-Compilation Toolchain Initialization Script (PowerShell)
# Run this after cloning to set up the toolchain

$ToolchainRoot = Split-Path -Parent $MyInvocation.MyCommand.Definition

function Log-Info { param([string]$Msg) Write-Host "[INFO] $Msg" -ForegroundColor Cyan }
function Log-Success { param([string]$Msg) Write-Host "[SUCCESS] $Msg" -ForegroundColor Green }
function Log-Warning { param([string]$Msg) Write-Host "[WARNING] $Msg" -ForegroundColor Yellow }
function Log-Error { param([string]$Msg) Write-Host "[ERROR] $Msg" -ForegroundColor Red }

Log-Info "Initializing RustOS Cross-Compilation Toolchain"
Log-Info "Toolchain root: $ToolchainRoot"

# Make scripts executable (not needed on Windows, but ensure they're not blocked)
Log-Info "Checking script files..."
Get-ChildItem "$ToolchainRoot\scripts\*.ps1", "$ToolchainRoot\scripts\*.sh", "$ToolchainRoot\pkgconfig\*.ps1", "$ToolchainRoot\pkgconfig\*.sh", "$ToolchainRoot\examples\*.ps1", "$ToolchainRoot\examples\*.sh" | ForEach-Object {
    try {
        Unblock-File -Path $_.FullName -ErrorAction SilentlyContinue
        Log-Success "  $($_.Name)"
    }
    catch {
        Log-Warning "  $($_.Name): $_"
    }
}

# Create necessary directories
Log-Info "Creating directory structure..."
@(
    "build",
    "install",
    "src",
    "target"
) | ForEach-Object {
    $Path = Join-Path $ToolchainRoot $_
    if (-not (Test-Path $Path)) {
        New-Item -ItemType Directory -Path $Path | Out-Null
    }
    Log-Success "  $_/"
}

# Verify structure
Log-Info "Verifying directory structure..."
@(
    "musl-cross", "llvm", "gcc", "rust", "sysroot", "qemu",
    "cargo", "pkgconfig", "cmake", "ci", "scripts", "targets", "examples"
) | ForEach-Object {
    $Path = Join-Path $ToolchainRoot $_
    if (Test-Path $Path) {
        Log-Success "  $_/"
    }
    else {
        Log-Warning "  $_/ (missing)"
    }
}

# Check for required tools
Log-Info "Checking for required tools..."
@(
    @{ Name = "git"; Cmd = "git --version" },
    @{ Name = "wget"; Cmd = "wget --version" },
    @{ Name = "curl"; Cmd = "curl --version" },
    @{ Name = "cmake"; Cmd = "cmake --version" },
    @{ Name = "make"; Cmd = "make --version" }
) | ForEach-Object {
    try {
        $Output = & $_.Cmd 2>$null | Select-Object -First 1
        Log-Success "  $($_.Name): $Output"
    }
    catch {
        Log-Warning "  $($_.Name): NOT FOUND"
    }
}

# Check for optional tools
Log-Info "Checking for optional tools..."
@(
    @{ Name = "rustup"; Cmd = "rustup --version" },
    @{ Name = "cargo"; Cmd = "cargo --version" },
    @{ Name = "qemu-x86_64"; Cmd = "qemu-x86_64 --version" },
    @{ Name = "ninja"; Cmd = "ninja --version" },
    @{ Name = "pkg-config"; Cmd = "pkg-config --version" }
) | ForEach-Object {
    try {
        $Output = & $_.Cmd 2>$null | Select-Object -First 1
        Log-Success "  $($_.Name): $Output"
    }
    catch {
        Log-Warning "  $($_.Name): NOT FOUND (will be installed during build)"
    }
}

# Check Docker
Log-Info "Checking for Docker..."
try {
    $Output = docker --version 2>$null
    Log-Success "  docker: $Output"
    try {
        $Output = docker-compose --version 2>$null
        Log-Success "  docker-compose: $Output"
    }
    catch {
        Log-Warning "  docker-compose: NOT FOUND"
    }
}
catch {
    Log-Warning "  docker: NOT FOUND (required for containerized builds)"
}

# Display next steps
Write-Host ""
Log-Info "=== Next Steps ==="
Write-Host ""
Write-Host "1. Build the toolchain (WSL2 recommended for Windows):"
Write-Host "   .\scripts\build-toolchain.ps1"
Write-Host ""
Write-Host "2. Or build for a specific target:"
Write-Host "   .\scripts\build-toolchain.ps1 -Target x86_64"
Write-Host ""
Write-Host "3. Or use Docker:"
Write-Host "   docker-compose build build-all"
Write-Host ""
Write-Host "4. Set up environment for a target:"
Write-Host "   . scripts\setup-env.ps1 -Target x86_64"
Write-Host ""
Write-Host "5. Test the toolchain:"
Write-Host "   .\scripts\test-toolchain.ps1"
Write-Host ""
Write-Host "6. Build examples:"
Write-Host "   .\examples\build-examples.ps1"
Write-Host ""
Write-Host "7. Read documentation:"
Write-Host "   cat README.md"
Write-Host ""

Log-Success "Initialization complete!"