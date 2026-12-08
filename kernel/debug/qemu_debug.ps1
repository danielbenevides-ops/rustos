#!/usr/bin/env pwsh
<#
.SYNOPSIS
    QEMU + GDB Debugging Script for Rust Kernel Modules (Windows/PowerShell)

.DESCRIPTION
    This script sets up QEMU with kernel debugging and connects GDB.
    Supports both native Windows QEMU and WSL2.

.NOTES
    Author: Rust-for-Linux Team
    License: GPL-2.0-only
#>

param(
    [string]$KernelDir = "$env:KDIR",
    [string]$QemuBin = "qemu-system-x86_64.exe",
    [string]$GdbBin = "gdb.exe",
    [string]$Arch = "x86_64",
    [int]$GdbPort = 1234,
    [switch]$NoKvm,
    [switch]$NoKgdbwait,
    [switch]$UseWsl
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Color([string]$Message, [ConsoleColor]$Color = [ConsoleColor]::Green) {
    Write-Host $Message -ForegroundColor $Color
}

# Default kernel directory
if (-not $KernelDir) {
    $KernelDir = "C:\linux"
    if (-not (Test-Path "$KernelDir\arch\x86\boot\bzImage")) {
        Write-Color "Error: Kernel not found. Set KDIR environment variable or use -KernelDir parameter." -Color Red
        exit 1
    }
}

$KernelImage = Join-Path $KernelDir "arch\x86\boot\bzImage"
$Vmlinux = Join-Path $KernelDir "vmlinux"
$Initrd = "/boot/initrd.img-$(wsl uname -r)" # Will be resolved in WSL

# Check kernel exists
if (-not (Test-Path $KernelImage)) {
    Write-Color "Error: Kernel not found at $KernelImage" -Color Red
    exit 1
}

if (-not (Test-Path $Vmlinux)) {
    Write-Color "Warning: vmlinux not found at $Vmlinux. Debugging symbols may be limited." -Color Yellow
}

# QEMU options
$QemuOpts = @(
    "-cpu", "host",
    "-smp", "4",
    "-m", "4G",
    "-kernel", $KernelImage,
    "-append", "console=ttyS0 root=/dev/sda1 rw kgdboc=ttyS0,115200",
    "-nographic",
    "-serial", "mon:stdio",
    "-gdb", "tcp::$GdbPort",
    "-S"
)

if (-not $NoKgdbwait) {
    $QemuOpts += "kgdbwait"
}

if (-not $NoKvm) {
    if ($UseWsl) {
        # KVM in WSL2
        $QemuOpts += "-enable-kvm"
    } elseif (Test-Path "/dev/kvm") {
        $QemuOpts += "-enable-kvm"
    }
}

# Find QEMU binary
if ($UseWsl) {
    $QemuBin = "wsl qemu-system-x86_64"
} elseif (-not (Get-Command $QemuBin -ErrorAction SilentlyContinue)) {
    # Try common locations
    $PossiblePaths = @(
        "C:\Program Files\qemu\qemu-system-x86_64.exe",
        "C:\Program Files (x86)\qemu\qemu-system-x86_64.exe",
        "$env:USERPROFILE\scoop\apps\qemu\current\qemu-system-x86_64.exe",
        "$env:USERPROFILE\.cargo\bin\qemu-system-x86_64.exe"
    )
    
    foreach ($path in $PossiblePaths) {
        if (Test-Path $path) {
            $QemuBin = $path
            break
        }
    }
}

# Find GDB binary
if ($UseWsl) {
    $GdbBin = "wsl gdb"
} elseif (-not (Get-Command $GdbBin -ErrorAction SilentlyContinue)) {
    $PossiblePaths = @(
        "C:\Program Files\mingw64\bin\gdb.exe",
        "C:\msys64\mingw64\bin\gdb.exe",
        "$env:USERPROFILE\scoop\apps\gdb\current\bin\gdb.exe"
    )
    
    foreach ($path in $PossiblePaths) {
        if (Test-Path $path) {
            $GdbBin = $path
            break
        }
    }
}

Write-Color "Starting QEMU for kernel debugging..."
Write-Color "Kernel: $KernelImage"
Write-Color "GDB Port: $GdbPort"
Write-Color "Architecture: $Arch"
Write-Color "QEMU: $QemuBin"
Write-Color "GDB: $GdbBin"

# Start QEMU
Write-Color "Launching QEMU..." -Color Yellow

$QemuProcess = Start-Process -FilePath $QemuBin -ArgumentList $QemuOpts -PassThru -NoNewWindow

if (-not $QemuProcess) {
    Write-Color "Error: Failed to start QEMU" -Color Red
    exit 1
}

Write-Color "QEMU started (PID: $($QemuProcess.Id))" -Color Green

# Wait for QEMU to start listening
Start-Sleep -Seconds 3

# Check if QEMU is still running
$QemuProcess = Get-Process -Id $QemuProcess.Id -ErrorAction SilentlyContinue
if (-not $QemuProcess -or $QemuProcess.HasExited) {
    Write-Color "Error: QEMU process exited unexpectedly" -Color Red
    exit 1
}

# Create GDB script
$GdbScript = [IO.Path]::GetTempFileName()
@"
set architecture i386:x86-64:intel
target remote localhost:$GdbPort
add-auto-load-safe-path $KernelDir
source $KernelDir/scripts/gdb/vmlinux-gdb.py
file $Vmlinux
define hook-stop
    echo "\n=== Stopped ===\n"
    info registers
    bt
end
document hook-stop
    Print register state and backtrace on stop
end
"@ | Set-Content -Path $GdbScript -Encoding UTF8

Write-Color "Starting GDB..." -Color Yellow

try {
    if ($UseWsl) {
        & wsl gdb -x $GdbScript
    } else {
        & $GdbBin -x $GdbScript
    }
} finally {
    # Cleanup
    Remove-Item -Path $GdbScript -ErrorAction SilentlyContinue
    Stop-Process -Id $QemuProcess.Id -Force -ErrorAction SilentlyContinue
    Write-Color "Debug session ended" -Color Green
}