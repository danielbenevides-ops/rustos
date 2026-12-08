<#
.SYNOPSIS
    Build musl-cross-make toolchains for all supported targets
.DESCRIPTION
    This script automates building musl-cross-make for x86_64, aarch64, riscv64, ppc64le, and s390x targets.
    It downloads, configures, and builds the toolchain with musl libc.
.NOTES
    Requires: git, make, gcc, wget/curl, tar, xz
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [int]$Jobs = 0,

    [Parameter(Mandatory=$false)]
    [switch]$Clean,

    [Parameter(Mandatory=$false)]
    [switch]$SkipExisting,

    [Parameter(Mandatory=$false)]
    [switch]$Verbose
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
    # Simple TOML parsing for our needs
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
$muslConfig = $config["musl_cross_make"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"
$CACHE_DIR = $globalConfig["cache_dir"] ?? "$PREFIX/cache"
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$JOBS = if ($Jobs -gt 0) { $Jobs } elseif ([int]::TryParse($globalConfig["jobs"], [ref]$null)) { [int]$globalConfig["jobs"] } else { [Environment]::ProcessorCount }
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))
$SKIP_EXISTING = $SkipExisting -or ([bool]::TryParse($globalConfig["skip_existing"], [ref]$null))

# Create directories
$null = New-Item -ItemType Directory -Force -Path $CACHE_DIR, $LOG_DIR, "$PREFIX/toolchains"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/musl-cross-make.log" -Value $logMessage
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

function Build-MuslCrossMake {
    param([string]$Target)

    $targetConfig = Get-TargetConfig $Target
    if (-not $targetConfig) {
        Write-Log "No configuration found for target: $Target" "ERROR"
        return $false
    }

    $TRIPLE = $targetConfig["triple"]
    $TOOLCHAIN_DIR = "$PREFIX/toolchains/$TRIPLE"
    $BUILD_DIR = "$PREFIX/build/musl-cross-make-$TRIPLE"
    $LOG_FILE = "$LOG_DIR/musl-cross-make-$TRIPLE.log"

    Write-Log "Building musl-cross-make for $Target ($TRIPLE)"

    # Check if already built
    if ($SKIP_EXISTING -and (Test-Path "$TOOLCHAIN_DIR/bin/${TRIPLE}-gcc")) {
        Write-Log "Toolchain already exists at $TOOLCHAIN_DIR, skipping (use -Clean to rebuild)" "WARN"
        return $true
    }

    # Clean if requested
    if ($Clean -and (Test-Path $BUILD_DIR)) {
        Write-Log "Cleaning build directory: $BUILD_DIR"
        Remove-Item -Recurse -Force $BUILD_DIR -ErrorAction SilentlyContinue
    }

    $null = New-Item -ItemType Directory -Force -Path $BUILD_DIR

    # Clone musl-cross-make
    $MCM_DIR = "$BUILD_DIR/musl-cross-make"
    if (-not (Test-Path "$MCM_DIR/.git")) {
        Write-Log "Cloning musl-cross-make repository..."
        if (-not (Invoke-CommandLogged "git clone --depth 1 --branch v$($muslConfig.version) $($muslConfig.repository) $MCM_DIR" $BUILD_DIR $LOG_FILE)) {
            return $false
        }
    } else {
        Write-Log "Updating musl-cross-make repository..."
        Invoke-CommandLogged "git -C $MCM_DIR fetch --tags" $MCM_DIR $LOG_FILE
        Invoke-CommandLogged "git -C $MCM_DIR checkout v$($muslConfig.version)" $MCM_DIR $LOG_FILE
    }

    # Create config.mak
    $configMak = @"
TARGET = $TRIPLE
OUTPUT = $TOOLCHAIN_DIR
JOBS = $JOBS
"@

    # Add configure flags
    foreach ($flag in $muslConfig.configure_flags) {
        $configMak += "CONFIGURE_FLAGS += $flag`n"
    }

    # Target-specific overrides
    switch ($Target) {
        "x86_64" {
            $configMak += @"
GCC_CONFIG += --with-arch=x86-64-v3 --with-tune=generic --enable-default-pie
BINUTILS_CONFIG += --enable-default-pie
"@
        }
        "aarch64" {
            $configMak += @"
GCC_CONFIG += --with-arch=armv8-a --with-tune=neoverse-n1 --enable-default-pie
BINUTILS_CONFIG += --enable-default-pie
"@
        }
        "riscv64" {
            $configMak += @"
GCC_CONFIG += --with-arch=rv64gc --with-abi=lp64d --enable-default-pie
BINUTILS_CONFIG += --enable-default-pie
"@
        }
        "ppc64le" {
            $configMak += @"
GCC_CONFIG += --with-cpu=power10 --with-abi=elfv2 --enable-default-pie
BINUTILS_CONFIG += --enable-default-pie
"@
        }
        "s390x" {
            $configMak += @"
GCC_CONFIG += --with-arch=z15 --enable-default-pie
BINUTILS_CONFIG += --enable-default-pie
"@
        }
    }

    $configMakPath = "$MCM_DIR/config.mak"
    Set-Content -Path $configMakPath -Value $configMak -Encoding UTF8
    Write-Log "Generated config.mak at $configMakPath"

    # Build
    Write-Log "Starting build (this may take a while)..."
    $buildCmd = "make -j$JOBS"
    if ($VERBOSE) { $buildCmd += " V=1" }
    if (-not (Invoke-CommandLogged $buildCmd $MCM_DIR $LOG_FILE)) {
        return $false
    }

    # Install
    Write-Log "Installing toolchain..."
    if (-not (Invoke-CommandLogged "make install" $MCM_DIR $LOG_FILE)) {
        return $false
    }

    # Verify installation
    $gccPath = "$TOOLCHAIN_DIR/bin/${TRIPLE}-gcc"
    if (Test-Path $gccPath) {
        $version = & $gccPath --version | Select-Object -First 1
        Write-Log "Successfully built $Target toolchain: $version"
        return $true
    } else {
        Write-Log "Toolchain build appears to have failed - gcc not found at $gccPath" "ERROR"
        return $false
    }
}

# Main execution
Write-Log "=== musl-cross-make build started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "Targets: $($Targets -join ', ')"
Write-Log "Jobs: $JOBS"

$failed = @()
foreach ($target in $Targets) {
    $success = Build-MuslCrossMake $target
    if (-not $success) {
        $failed += $target
    }
}

if ($failed.Count -gt 0) {
    Write-Log "Build failed for targets: $($failed -join ', ')" "ERROR"
    exit 1
} else {
    Write-Log "=== All targets built successfully ==="
    exit 0
}