#!/usr/bin/env pwsh
# Build script for mkiso-rust

param(
    [switch]$Release,
    [switch]$Test,
    [switch]$Clean,
    [switch]$Install,
    [string]$Target = ""
)

$ErrorActionPreference = "Stop"

$projectDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$cargoArgs = @()

if ($Clean) {
    Write-Host "Cleaning build artifacts..." -ForegroundColor Yellow
    cargo clean --manifest-path "$projectDir\Cargo.toml"
    exit 0
}

if ($Release) {
    $cargoArgs += "--release"
}

if ($Target) {
    $cargoArgs += "--target", $Target
}

Write-Host "Building mkiso-rust..." -ForegroundColor Green
Write-Host "Cargo args: $cargoArgs" -ForegroundColor Cyan

cargo build --manifest-path "$projectDir\Cargo.toml" @cargoArgs

if ($Test) {
    Write-Host "Running tests..." -ForegroundColor Green
    cargo test --manifest-path "$projectDir\Cargo.toml" @cargoArgs
}

if ($Install) {
    Write-Host "Installing..." -ForegroundColor Green
    cargo install --path "$projectDir" @cargoArgs
}

Write-Host "Build complete!" -ForegroundColor Green