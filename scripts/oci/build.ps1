#!/usr/bin/env pwsh
# OCI Image Builder - Build Script (PowerShell)
# Builds the Rust project and installs the binary

param(
    [switch]$Install,
    [switch]$Clean
)

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ProjectDir = $ScriptDir
$BuildDir = Join-Path $ProjectDir "target\release"
$BinaryName = "oci-builder.exe"

Write-Host "Building OCI Image Builder..." -ForegroundColor Green
Write-Host "Project directory: $ProjectDir" -ForegroundColor Cyan

# Check if Rust is installed
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "Error: Rust/Cargo not found. Please install Rust first."
    Write-Host "Visit: https://rustup.rs/" -ForegroundColor Yellow
    exit 1
}

if ($Clean) {
    Write-Host "Cleaning previous build..." -ForegroundColor Yellow
    cargo clean
}

# Build the project
Set-Location $ProjectDir
Write-Host "Running cargo build --release..." -ForegroundColor Cyan
cargo build --release

if ($LASTEXITCODE -ne 0) {
    Write-Error "Build failed!"
    exit 1
}

# Check if binary was created
$BinaryPath = Join-Path $BuildDir $BinaryName
if (-not (Test-Path $BinaryPath)) {
    Write-Error "Error: Binary not found at $BinaryPath"
    exit 1
}

Write-Host "Build successful!" -ForegroundColor Green
Write-Host "Binary location: $BinaryPath" -ForegroundColor Cyan

# Optionally install to user's PATH
if ($Install) {
    $UserBinDir = Join-Path $env:USERPROFILE ".cargo\bin"
    if (-not (Test-Path $UserBinDir)) {
        New-Item -ItemType Directory -Path $UserBinDir -Force | Out-Null
    }
    Write-Host "Installing to $UserBinDir..." -ForegroundColor Yellow
    Copy-Item $BinaryPath -Destination $UserBinDir -Force
    Write-Host "Installation complete!" -ForegroundColor Green
    Write-Host "Make sure $UserBinDir is in your PATH" -ForegroundColor Yellow
    Write-Host "You can now run: oci-builder --help" -ForegroundColor Cyan
}

# Print usage
Write-Host ""
Write-Host "Usage examples:" -ForegroundColor Green
Write-Host "  $BinaryPath build --template package.yaml --arch x86_64"
Write-Host "  $BinaryPath generate-dockerfile --template package.yaml --output Dockerfile"
Write-Host "  $BinaryPath scan --image myapp:latest --scanner trivy"
Write-Host "  $BinaryPath sign --image myapp:latest --keyless"
Write-Host "  $BinaryPath k8s-deploy --image myapp:latest --output ./k8s"
Write-Host "  $BinaryPath push-ghcr --image myapp:latest --owner myorg --repo myapp --tags v1.0.0,latest"