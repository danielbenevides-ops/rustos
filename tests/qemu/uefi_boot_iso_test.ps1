<#
.SYNOPSIS
    UEFI Boot ISO Test for RustOS - Boots ISO with OVMF UEFI firmware and verifies boot to prompt.

.DESCRIPTION
    This script boots a RustOS ISO using QEMU with OVMF UEFI firmware, waits for the login prompt,
    captures the serial console output, and saves logs to the artifacts directory.
    Runs without admin/root privileges using WHPX/TCG acceleration on Windows.

.PARAMETER IsoPath
    Path to the RustOS ISO file.

.PARAMETER Timeout
    Boot timeout in seconds (default: 180).

.PARAMETER QemuBin
    QEMU binary name or path (default: qemu-system-x86_64.exe).

.PARAMETER ArtifactsDir
    Directory for test artifacts (default: H:\rustos\tests\qemu\artifacts).

.PARAMETER OvfmCode
    Override path for OVMF_CODE.fd.

.PARAMETER OvfmVars
    Override path for OVMF_VARS.fd.

.PARAMETER Verbose
    Enable verbose output.

.EXAMPLE
    .\uefi_boot_iso_test.ps1 -IsoPath "rustos.iso"

.EXAMPLE
    .\uefi_boot_iso_test.ps1 -IsoPath "rustos.iso" -Timeout 300 -ArtifactsDir ".\results" -Verbose
#>

param(
    [Parameter(Mandatory=$true, Position=0)]
    [string]$IsoPath,

    [Parameter(Position=1)]
    [int]$Timeout = 180,

    [string]$QemuBin = "qemu-system-x86_64.exe",

    [string]$ArtifactsDir = "H:\rustos\tests\qemu\artifacts",

    [string]$OvmfCode = "",

    [string]$OvmfVars = "",

    [switch]$VerboseOutput
)

# Configuration
$ErrorActionPreference = "Stop"

function Write-Log {
    param([string]$Level, [string]$Message)
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $colors = @{
        INFO = "Green"
        WARN = "Yellow"
        ERROR = "Red"
        DEBUG = "Cyan"
    }
    $color = $colors[$Level]
    if ($VerboseOutput -or $Level -ne "DEBUG") {
        Write-Host "[$timestamp] [$Level] $Message" -ForegroundColor $color
    }
}

function Find-Ovmf {
    param(
        [string]$Override,
        [string[]]$Paths,
        [string]$Name
    )
    
    # Check override
    if ($Override -and (Test-Path $Override)) {
        Write-Log "INFO" "Using $Name from override: $Override"
        return $Override
    }
    
    # Check environment variable
    $envVar = "OVMF_" + $Name.Split('_')[-1]
    $envPath = Get-Item "env:$envVar" -ErrorAction SilentlyContinue
    if ($envPath -and (Test-Path $envPath.Value)) {
        $val = $envPath.Value
        Write-Log "INFO" ("Using {0} from env {1}: {2}" -f $Name, $envVar, $val)
        return $val
    }
    
    # Check common paths
    foreach ($path in $Paths) {
        if (Test-Path $path) {
            Write-Log "INFO" "Found $Name at: $path"
            return $path
        }
    }
    
    # Not found
    $attempted = @()
    if ($Override) { $attempted += $Override }
    if ($envPath) { $attempted += $envPath.Value }
    $attempted += $Paths
    
    Write-Log "ERROR" ("{0} not found. Tried paths:" -f $Name)
    $attempted | ForEach-Object { Write-Log "ERROR" ("  {0}" -f $_) }
    Write-Log "ERROR" ("Set {0} environment variable or install QEMU with OVMF" -f $envVar)
    exit 1
}

# OVMF firmware paths
$OvmfCodePaths = @(
    "C:\Program Files\qemu\share\qemu\OVMF_CODE.fd",
    "C:\Program Files\qemu\share\OVMF_CODE.fd",
    "C:\QEMU\share\qemu\OVMF_CODE.fd",
    "$env:USERPROFILE\scoop\apps\qemu\current\share\qemu\OVMF_CODE.fd",
    "/mnt/c/Program Files/qemu/share/qemu/OVMF_CODE.fd",
    "/usr/share/OVMF/OVMF_CODE.fd",
    "/usr/share/edk2/ovmf/OVMF_CODE.fd",
    "/usr/share/edk2/x64/OVMF_CODE.fd",
    "/usr/share/qemu/OVMF_CODE.fd"
)

$OvmfVarsPaths = @(
    "C:\Program Files\qemu\share\qemu\OVMF_VARS.fd",
    "C:\Program Files\qemu\share\OVMF_VARS.fd",
    "C:\QEMU\share\qemu\OVMF_VARS.fd",
    "$env:USERPROFILE\scoop\apps\qemu\current\share\qemu\OVMF_VARS.fd",
    "/mnt/c/Program Files/qemu/share/qemu/OVMF_VARS.fd",
    "/usr/share/OVMF/OVMF_VARS.fd",
    "/usr/share/edk2/ovmf/OVMF_VARS.fd",
    "/usr/share/edk2/x64/OVMF_VARS.fd",
    "/usr/share/qemu/OVMF_VARS.fd"
)

# Validate ISO
if (-not (Test-Path $IsoPath)) {
    Write-Log "ERROR" "ISO file not found: $IsoPath"
    exit 1
}

# Find OVMF
$OvmfCodePath = Find-Ovmf -Override $OvmfCode -Paths $OvmfCodePaths -Name "OVMF_CODE"
$OvmfVarsPath = Find-Ovmf -Override $OvmfVars -Paths $OvmfVarsPaths -Name "OVMF_VARS"

# Detect accelerator
$KvmFlag = ""
try {
    $accelHelp = & $QemuBin -accel help 2>$null
    if ($accelHelp -match "whpx") {
        $KvmFlag = "-accel whpx"
        Write-Log "INFO" "Using WHPX accelerator (Windows Hypervisor Platform)"
    } elseif ($accelHelp -match "haxm") {
        $KvmFlag = "-accel haxm"
        Write-Log "INFO" "Using HAXM accelerator"
    } else {
        $KvmFlag = "-accel tcg,thread=multi"
        Write-Log "WARN" "No hardware accelerator found, using TCG (software emulation)"
    }
} catch {
    $KvmFlag = "-accel tcg,thread=multi"
    $errMsg = $_.ToString()
    Write-Log "WARN" ("Could not detect accelerators, using TCG: {0}" -f $errMsg)
}

# Create test directory
$testDir = [System.IO.Path]::Combine($env:TEMP, "uefi_boot_iso_$(Get-Random)")
New-Item -ItemType Directory -Path $testDir | Out-Null

$serialLog = Join-Path $testDir "serial.log"
$pidFile = Join-Path $testDir "qemu.pid"
$bootLog = Join-Path $testDir "boot.log"
$screenshotDir = Join-Path $testDir "screenshots"
New-Item -ItemType Directory -Path $screenshotDir | Out-Null

# Generate random MAC, ports
$mac1 = Get-Random -Maximum 256
$mac2 = Get-Random -Maximum 256
$mac3 = Get-Random -Maximum 256
$macAddr = "52:54:00:{0:X2}:{1:X2}:{2:X2}" -f $mac1, $mac2, $mac3
$sshPort = 2222 + (Get-Random -Maximum 1000)
$vncPort = 5900 + (Get-Random -Maximum 100)

Write-Log "INFO" "Starting QEMU with UEFI firmware..."
Write-Log "INFO" "ISO: $IsoPath"
Write-Log "INFO" "Timeout: ${Timeout}s"
Write-Log "INFO" "QEMU: $QemuBin $KvmFlag"
Write-Log "INFO" "SSH port: $sshPort, VNC port: $vncPort"
Write-Log "INFO" "Serial log: $serialLog"

# Build QEMU command
$qemuArgs = @(
    $KvmFlag.Split(" ", [StringSplitOptions]::RemoveEmptyEntries)
    "-m", "2G"
    "-smp", "2"
    "-machine", "q35"
    "-cpu", "host"
    "-bios", $OvmfCodePath
    "-drive", "if=pflash,format=raw,file=$OvmfVarsPath"
    "-cdrom", $IsoPath
    "-boot", "d"
    "-netdev", "user,id=net0,hostfwd=tcp::$sshPort-:22"
    "-device", "virtio-net-pci,netdev=net0,mac=$macAddr"
    "-serial", "file:$serialLog"
    "-display", "vnc=:$vncPort"
    "-pidfile", $pidFile
    "-name", "rustos-uefi-iso-boot-test"
)

# Start QEMU
Write-Log "DEBUG" "QEMU command: $QemuBin $($qemuArgs -join ' ')"
$process = Start-Process -FilePath $QemuBin -ArgumentList $qemuArgs -PassThru -WindowStyle Hidden

# Wait for PID file
$qemuPid = $null
for ($i = 0; $i -lt 10; $i++) {
    if (Test-Path $pidFile) {
        $pidContent = Get-Content $pidFile -ErrorAction SilentlyContinue
        if ($pidContent) {
            $qemuPid = $pidContent.Trim()
            break
        }
    }
    Start-Sleep -Seconds 1
}

if (-not $qemuPid) {
    # Try process PID
    $qemuPid = $process.Id
}

if (-not $qemuPid) {
    Write-Log "ERROR" "Failed to get QEMU PID"
    Remove-Item -Recurse -Force $testDir -ErrorAction SilentlyContinue
    exit 1
}

Write-Log "INFO" "QEMU started with PID: $qemuPid"

# Wait for boot and login prompt
Write-Log "INFO" "Waiting for UEFI boot and login prompt (timeout: ${Timeout}s)..."
$startTime = [DateTime]::Now
$loginFound = $false
$bootDetected = $false

$uefiPatterns = @("UEFI", "EFI", "GRUB", "Loading", "Welcome to", "Starting", "kernel", "initramfs", "systemd", "runit")
$loginPatterns = @("login:", "Welcome to", "rustos login:", "# ", "$ ")

while ($true) {
    $elapsed = ([DateTime]::Now - $startTime).TotalSeconds
    
    if ($elapsed -ge $Timeout) {
        Write-Log "ERROR" "Timeout reached (${Timeout}s)"
        break
    }
    
    if (Test-Path $serialLog) {
        $content = Get-Content $serialLog -ErrorAction SilentlyContinue
        if ($content) {
            $lines = $content -split "`r`n|`n|`r"
            
            # Check for boot progress
            if (-not $bootDetected) {
                foreach ($line in $lines) {
                    foreach ($pattern in $uefiPatterns) {
                        if ($line -match [Regex]::Escape($pattern)) {
                            $bootDetected = $true
                            Write-Log "INFO" ("Boot progress detected (pattern: {0}) at {1:N1}s" -f $pattern, $elapsed)
                            break
                        }
                    }
                    if ($bootDetected) { break }
                }
            }
            
            # Check for login prompt
            if ($bootDetected -and -not $loginFound) {
                foreach ($line in $lines) {
                    foreach ($pattern in $loginPatterns) {
                        if ($line -like "*$pattern*") {
                            $loginFound = $true
                            Write-Log "INFO" ("Login prompt detected at {0:N1}s: {1}" -f $elapsed, $line)
                            break
                        }
                    }
                    if ($loginFound) { break }
                }
            }
        }
    }
    
    if ($loginFound) { break }
    
    # Check if QEMU process died
    $proc = Get-Process -Id $qemuPid -ErrorAction SilentlyContinue
    if (-not $proc -or $proc.HasExited) {
        Write-Log "ERROR" "QEMU process died unexpectedly"
        break
    }
    
    Start-Sleep -Milliseconds 500
}

# Save boot log
if (Test-Path $serialLog) {
    Copy-Item $serialLog $bootLog -Force
    Write-Log "INFO" "Boot log saved to: $bootLog"
}

# Timestamp for artifacts
$timestamp = Get-Date -Format "yyyyMMdd_HHmmss"
New-Item -ItemType Directory -Path $ArtifactsDir -Force | Out-Null

if ($loginFound) {
    Write-Log "INFO" "UEFI Boot ISO Test PASSED - Login prompt reached!"
    Write-Log "INFO" "Boot time: ${elapsed:N1}s"
    
    # Show last 30 lines
    Write-Host ""
    Write-Host "=== Last 30 lines of boot log ===" -ForegroundColor Cyan
    Get-Content $serialLog -Tail 30 | ForEach-Object { Write-Host $_ }
    Write-Host "=== End of boot log ===" -ForegroundColor Cyan
    
    # Copy logs to artifacts
    Copy-Item $serialLog "$ArtifactsDir\uefi_boot_iso_serial_${timestamp}.log" -Force
    Copy-Item $bootLog "$ArtifactsDir\uefi_boot_iso_${timestamp}.log" -Force
    Write-Log "INFO" "Logs copied to $ArtifactsDir"
    
    # Cleanup
    Stop-Process -Id $qemuPid -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $testDir -ErrorAction SilentlyContinue
    exit 0
} else {
    Write-Log "ERROR" "UEFI Boot ISO Test FAILED - Login prompt not found within ${Timeout}s"
    Write-Log "ERROR" "Serial log content:"
    if (Test-Path $serialLog) { Get-Content $serialLog | ForEach-Object { Write-Host $_ } }
    
    # Try to capture screenshot
    $ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
    if ($ffmpeg) {
        Write-Log "INFO" "Attempting to capture screenshot..."
        & $ffmpeg -y -vnc "localhost:${vncPort}" -vframes 1 "$screenshotDir\failure_${timestamp}.png" 2>$null
        if (Test-Path "$screenshotDir\failure_${timestamp}.png") {
            Copy-Item "$screenshotDir\failure_${timestamp}.png" "$ArtifactsDir\uefi_boot_iso_failure_${timestamp}.png" -Force
        }
    }
    
    # Save failure logs
    if (Test-Path $serialLog) { Copy-Item $serialLog "$ArtifactsDir\uefi_boot_iso_serial_FAILED_${timestamp}.log" -Force }
    if (Test-Path $bootLog) { Copy-Item $bootLog "$ArtifactsDir\uefi_boot_iso_FAILED_${timestamp}.log" -Force }
    
    # Cleanup
    Stop-Process -Id $qemuPid -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $testDir -ErrorAction SilentlyContinue
    exit 1
}