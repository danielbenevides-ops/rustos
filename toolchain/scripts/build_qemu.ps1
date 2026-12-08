<#
.SYNOPSIS
    Build QEMU user-mode and system-mode emulation for cross-target testing
.DESCRIPTION
    This script builds QEMU with support for user-mode emulation (for running cross-compiled binaries)
    and system-mode emulation (for full VM testing) for all supported targets.
.NOTES
    Requires: git, meson, ninja, python3, pkg-config, glib2-devel, pixman-devel, libslirp-devel
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$UserTargets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [string[]]$SystemTargets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [int]$Jobs = 0,

    [Parameter(Mandatory=$false)]
    [switch]$Clean,

    [Parameter(Mandatory=$false)]
    [switch]$SkipExisting,

    [Parameter(Mandatory=$false)]
    [switch]$Verbose,

    [Parameter(Mandatory=$false)]
    [switch]$EnableKVM,

    [Parameter(Mandatory=$false)]
    [switch]$EnableSlirp
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

# Load configuration
function Load-Config {
    param([string]$Path)
    if (-not (Test-Path $Path)) {
        Write-Error "Config file not found: $Path"
        exit 1
    }
    $content = Get-Content $Path -Raw
    $config = @{}
    $currentSection = ""
    foreach ($line in $content -split "`n") {
        $line = $line.Trim()
        if ($line -match '^\[(.+)\]$') {
            $currentSection = $matches[1]
            $config[$currentSection] = @{}
        } elseif ($line -match '^(\w+)\s*=\s*(.+)$') {
            $key = $matches[1]
            $value = $matches[2].Trim(' "''')
            if ($currentSection) {
                $config[$currentSection][$key] = $value
            } else {
                $config[$key] = $value
            }
        }
    }
    return $config
}

$config = Load-Config $ConfigFile
$globalConfig = $config["global"]
$qemuConfig = $config["qemu"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"
$CACHE_DIR = $globalConfig["cache_dir"] ?? "$PREFIX/cache"
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$JOBS = if ($Jobs -gt 0) { $Jobs } elseif ([int]::TryParse($globalConfig["jobs"], [ref]$null)) { [int]$globalConfig["jobs"] } else { [Environment]::ProcessorCount }
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))
$SKIP_EXISTING = $SkipExisting -or ([bool]::TryParse($globalConfig["skip_existing"], [ref]$null))
$ENABLE_KVM = $EnableKVM -or ([bool]::TryParse($qemuConfig.kvm, [ref]$null))
$ENABLE_SLIRP = $EnableSlirp -or ([bool]::TryParse($qemuConfig.slirp, [ref]$null))
$QEMU_VERSION = $qemuConfig.version

$USER_TARGETS = $qemuConfig.user_targets ?? $UserTargets
$SYSTEM_TARGETS = $qemuConfig.system_targets ?? $SystemTargets

# Create directories
$null = New-Item -ItemType Directory -Force -Path $CACHE_DIR, $LOG_DIR, "$PREFIX/toolchains/qemu", "$PREFIX/build"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/qemu.log" -Value $logMessage
}

function Invoke-CommandLogged {
    param([string]$Command, [string]$WorkingDir, [string]$LogFile)
    Write-Log "Executing: $Command" "DEBUG"
    $startTime = Get-Date
    try {
        $output = & $Command 2>&1 | Tee-Object -Variable cmdOutput
        $exitCode = $LASTEXITCODE
        $duration = (Get-Date) - $startTime
        if ($exitCode -ne 0) {
            Write-Log "Command failed with exit code $exitCode (took $($duration.TotalSeconds)s): $Command" "ERROR"
            $cmdOutput | ForEach-Object { Write-Log $_ "ERROR" }
            return $false
        } else {
            Write-Log "Command succeeded (took $($duration.TotalSeconds)s): $Command" "DEBUG"
            if ($VERBOSE) { $cmdOutput | ForEach-Object { Write-Log $_ "DEBUG" } }
            return $true
        }
    } catch {
        Write-Log "Exception: $($_.Exception.Message)" "ERROR"
        return $false
    }
}

function Get-TargetConfig {
    param([string]$Target)
    return $config["target.$Target"]
}

function Download-QEMU {
    param([string]$CacheDir, [string]$LogFile)

    Write-Log "Downloading QEMU $QEMU_VERSION..."

    $qemuArchive = "$CacheDir/qemu-$QEMU_VERSION.tar.xz"
    $qemuUrl = "https://download.qemu.org/qemu-$QEMU_VERSION.tar.xz"

    if (-not (Download-Source $qemuUrl $qemuArchive)) {
        return $false
    }

    return $true
}

function Extract-QEMU {
    param([string]$Archive, [string]$DestDir, [string]$LogFile)

    if (Test-Path "$DestDir/.extracted") {
        Write-Log "QEMU already extracted: $DestDir"
        return $true
    }

    Write-Log "Extracting QEMU..."
    $null = New-Item -ItemType Directory -Force -Path $DestDir

    try {
        & tar -xf $Archive -C $DestDir --strip-components=1
        New-Item -ItemType File -Force -Path "$DestDir/.extracted" | Out-Null
        return $true
    } catch {
        Write-Log "Failed to extract QEMU: $($_.Exception.Message)" "ERROR"
        return $false
    }
}

function Configure-QEMU {
    param([string]$SrcDir, [string]$BuildDir, [string]$InstallDir, [string]$LogFile)

    Write-Log "Configuring QEMU..."

    $targetList = @()

    # User-mode targets
    foreach ($target in $USER_TARGETS) {
        $targetConfig = Get-TargetConfig $target
        $qemuArch = $targetConfig["qemu_arch"]
        $targetList += "$qemuArch-linux-user"
    }

    # System-mode targets
    foreach ($target in $SYSTEM_TARGETS) {
        $targetConfig = Get-TargetConfig $target
        $qemuArch = $targetConfig["qemu_arch"]
        $targetList += "$qemuArch-softmmu"
    }

    $targetListStr = $targetList -join ","

    $mesonArgs = @(
        "setup",
        "--prefix=$InstallDir",
        "--buildtype=release",
        "-Dtarget_list=$targetListStr",
        "-Dwerror=false",
        "-Ddocs=disabled",
        "-Dgtk=disabled",
        "-Dsdl=disabled",
        "-Dvte=disabled",
        "-Dcurses=disabled",
        "-Diconv=enabled",
        "-Dlinux-aio=enabled",
        "-Dlinux-io-uring=enabled",
        "-Dvirtfs=enabled",
        "-Dvhost-user=enabled",
        "-Dvhost-net=enabled",
        "-Dvhost-vsock=enabled",
        "-Dvhost-scsi=enabled",
        "-Dslirp=" + ($ENABLE_SLIRP ? "enabled" : "disabled"),
        "-Dkvm=" + ($ENABLE_KVM ? "enabled" : "disabled"),
        "-Dtpm=disabled",
        "-Dopengl=disabled",
        "-Dvirglrenderer=disabled",
        "-Dxen=disabled",
        "-Dxen-pci-passthrough=disabled",
        "-Dcap-ng=enabled",
        "-Dattr=enabled",
        "-Dinstall-blobs=enabled",
        "-Dfdt=enabled",
        "-Dlibpmem=disabled",
        "-Dgnutls=enabled",
        "-Dnettle=enabled",
        "-Dgcrypt=enabled",
        "$SrcDir"
    )

    $mesonCmd = "meson " + ($mesonArgs -join " ")
    if (-not (Invoke-CommandLogged $mesonCmd $BuildDir $LogFile)) {
        return $false
    }

    return $true
}

function Build-QEMU {
    param([string]$BuildDir, [string]$LogFile)

    Write-Log "Building QEMU..."
    if (-not (Invoke-CommandLogged "ninja -j$JOBS" $BuildDir $LogFile)) {
        return $false
    }
    return $true
}

function Install-QEMU {
    param([string]$BuildDir, [string]$LogFile)

    Write-Log "Installing QEMU..."
    if (-not (Invoke-CommandLogged "ninja install" $BuildDir $LogFile)) {
        return $false
    }
    return $true
}

function Create-QEMUWrappers {
    param([string]$InstallDir, [string[]]$Targets, [string]$LogFile)

    Write-Log "Creating QEMU wrapper scripts..."

    $wrapperDir = "$InstallDir/wrappers"
    $null = New-Item -ItemType Directory -Force -Path $wrapperDir

    foreach ($target in $Targets) {
        $targetConfig = Get-TargetConfig $target
        $qemuArch = $targetConfig["qemu_arch"]
        $triple = $targetConfig["triple"]
        $sysroot = "$PREFIX/sysroots/$triple"

        # User-mode wrapper
        $userWrapper = "$wrapperDir/qemu-$qemuArch-user"
        $userWrapperContent = @"
#!/bin/bash
# QEMU user-mode wrapper for $target ($qemuArch)
# Provides sysroot and library path for cross-compiled binaries

QEMU_BIN="$InstallDir/bin/qemu-$qemuArch"
SYSROOT="$sysroot"

if [ ! -x "\$QEMU_BIN" ]; then
    echo "Error: QEMU binary not found at \$QEMU_BIN" >&2
    exit 1
fi

# Set up library paths
export QEMU_LD_PREFIX="\$SYSROOT"
export LD_LIBRARY_PATH="\$SYSROOT/usr/lib:\$SYSROOT/lib:\${LD_LIBRARY_PATH}"

exec "\$QEMU_BIN" "\$@"
"@
        Set-Content -Path $userWrapper -Value $userWrapperContent -Encoding UTF8
        (Get-Item $userWrapper).Attributes = "Executable"

        # System-mode wrapper (for VM testing)
        $systemWrapper = "$wrapperDir/qemu-$qemuArch-system"
        $systemWrapperContent = @"
#!/bin/bash
# QEMU system-mode wrapper for $target ($qemuArch)
# For full VM emulation

QEMU_BIN="$InstallDir/bin/qemu-system-$qemuArch"

if [ ! -x "\$QEMU_BIN" ]; then
    echo "Error: QEMU binary not found at \$QEMU_BIN" >&2
    exit 1
fi

# Default VM options
DEFAULT_OPTS=(
    -M virt
    -cpu host
    -smp 2
    -m 1G
    -nographic
    -netdev user,id=net0
    -device virtio-net-device,netdev=net0
)

exec "\$QEMU_BIN" \${DEFAULT_OPTS[@]} "\$@"
"@
        Set-Content -Path $systemWrapper -Value $systemWrapperContent -Encoding UTF8
        (Get-Item $systemWrapper).Attributes = "Executable"

        Write-Log "Created wrappers for $target: qemu-$qemuArch-user, qemu-$qemuArch-system"
    }

    return $true
}

function Verify-QEMU {
    param([string]$InstallDir, [string[]]$Targets, [string]$LogFile)

    Write-Log "Verifying QEMU installation..."

    foreach ($target in $Targets) {
        $targetConfig = Get-TargetConfig $target
        $qemuArch = $targetConfig["qemu_arch"]

        $userBin = "$InstallDir/bin/qemu-$qemuArch"
        $systemBin = "$InstallDir/bin/qemu-system-$qemuArch"

        if (Test-Path $userBin) {
            $version = & $userBin --version | Select-Object -First 1
            Write-Log "User-mode QEMU for $target ($qemuArch): $version"
        } else {
            Write-Log "User-mode QEMU for $target ($qemuArch) NOT FOUND" "WARN"
        }

        if (Test-Path $systemBin) {
            $version = & $systemBin --version | Select-Object -First 1
            Write-Log "System-mode QEMU for $target ($qemuArch): $version"
        } else {
            Write-Log "System-mode QEMU for $target ($qemuArch) NOT FOUND" "WARN"
        }
    }

    return $true
}

# Main execution
Write-Log "=== QEMU build started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "User Targets: $($USER_TARGETS -join ', ')"
Write-Log "System Targets: $($SYSTEM_TARGETS -join ', ')"
Write-Log "Jobs: $JOBS"
Write-Log "QEMU Version: $QEMU_VERSION"
Write-Log "Enable KVM: $ENABLE_KVM"
Write-Log "Enable SLIRP: $ENABLE_SLIRP"

$ALL_TARGETS = $USER_TARGETS + $SYSTEM_TARGETS | Select-Object -Unique

$QEMU_SRC_DIR = "$PREFIX/src/qemu-$QEMU_VERSION"
$QEMU_BUILD_DIR = "$PREFIX/build/qemu"
$QEMU_INSTALL_DIR = "$PREFIX/toolchains/qemu"
$LOG_FILE = "$LOG_DIR/qemu-build.log"

# Check if already built
if ($SKIP_EXISTING -and (Test-Path "$QEMU_INSTALL_DIR/bin/qemu-x86_64")) {
    Write-Log "QEMU already installed at $QEMU_INSTALL_DIR, skipping (use -Clean to rebuild)" "WARN"
    Create-QEMUWrappers $QEMU_INSTALL_DIR $ALL_TARGETS $LOG_FILE
    Verify-QEMU $QEMU_INSTALL_DIR $ALL_TARGETS $LOG_FILE
    Write-Log "=== QEMU setup completed (using existing build) ==="
    exit 0
}

# Clean if requested
if ($Clean) {
    if (Test-Path $QEMU_BUILD_DIR) {
        Write-Log "Cleaning build directory: $QEMU_BUILD_DIR"
        Remove-Item -Recurse -Force $QEMU_BUILD_DIR -ErrorAction SilentlyContinue
    }
    if (Test-Path $QEMU_INSTALL_DIR) {
        Write-Log "Cleaning install directory: $QEMU_INSTALL_DIR"
        Remove-Item -Recurse -Force $QEMU_INSTALL_DIR -ErrorAction SilentlyContinue
    }
}

$null = New-Item -ItemType Directory -Force -Path $QEMU_BUILD_DIR, $QEMU_INSTALL_DIR

# Download
if (-not (Download-QEMU $CACHE_DIR $LOG_FILE)) {
    Write-Log "Failed to download QEMU" "ERROR"
    exit 1
}

# Extract
if (-not (Extract-QEMU "$CACHE_DIR/qemu-$QEMU_VERSION.tar.xz" $QEMU_SRC_DIR $LOG_FILE)) {
    Write-Log "Failed to extract QEMU" "ERROR"
    exit 1
}

# Configure
if (-not (Configure-QEMU $QEMU_SRC_DIR $QEMU_BUILD_DIR $QEMU_INSTALL_DIR $LOG_FILE)) {
    Write-Log "Failed to configure QEMU" "ERROR"
    exit 1
}

# Build
if (-not (Build-QEMU $QEMU_BUILD_DIR $LOG_FILE)) {
    Write-Log "Failed to build QEMU" "ERROR"
    exit 1
}

# Install
if (-not (Install-QEMU $QEMU_BUILD_DIR $LOG_FILE)) {
    Write-Log "Failed to install QEMU" "ERROR"
    exit 1
}

# Create wrappers
if (-not (Create-QEMUWrappers $QEMU_INSTALL_DIR $ALL_TARGETS $LOG_FILE)) {
    Write-Log "Failed to create QEMU wrappers" "WARN"
}

# Verify
Verify-QEMU $QEMU_INSTALL_DIR $ALL_TARGETS $LOG_FILE

Write-Log "=== QEMU built and installed successfully ==="
Write-Log "Install directory: $QEMU_INSTALL_DIR"
Write-Log "Wrappers: $QEMU_INSTALL_DIR/wrappers"
exit 0