<#
.SYNOPSIS
    Build GCC cross-compilation toolchain with binutils, glibc, and GCC
.DESCRIPTION
    This script builds a complete GCC cross-compilation toolchain including binutils, glibc, and GCC
    for all supported targets: x86_64, aarch64, riscv64, ppc64le, s390x.
.NOTES
    Requires: git, make, gcc, g++, wget/curl, tar, xz, bzip2, gzip, patch, texinfo, flex, bison
    Run from: H:\rustos\toolchain\scripts
    This is a lengthy build process (several hours).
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
    [switch]$Verbose,

    [Parameter(Mandatory=$false)]
    [string[]]$Stages = @("binutils", "gcc-stage1", "glibc", "gcc-stage2", "gcc-stage3")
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
$gccConfig = $config["gcc"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"
$CACHE_DIR = $globalConfig["cache_dir"] ?? "$PREFIX/cache"
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$JOBS = if ($Jobs -gt 0) { $Jobs } elseif ([int]::TryParse($globalConfig["jobs"], [ref]$null)) { [int]$globalConfig["jobs"] } else { [Environment]::ProcessorCount }
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))
$SKIP_EXISTING = $SkipExisting -or ([bool]::TryParse($globalConfig["skip_existing"], [ref]$null))

$GCC_VERSION = $gccConfig.version
$BINUTILS_VERSION = $gccConfig.binutils_version
$GLIBC_VERSION = $gccConfig.glibc_version
$GMP_VERSION = $gccConfig.gmp_version
$MPFR_VERSION = $gccConfig.mpfr_version
$MPC_VERSION = $gccConfig.mpc_version
$ISL_VERSION = $gccConfig.isl_version
$LANGUAGES = $gccConfig.languages -join ","
$ENABLE_PLUGINS = $gccConfig.enable_plugins
$ENABLE_GOLD = $gccConfig.enable_gold
$ENABLE_LTO = $gccConfig.enable_lto

# Create directories
$null = New-Item -ItemType Directory -Force -Path $CACHE_DIR, $LOG_DIR, "$PREFIX/toolchains", "$PREFIX/src", "$PREFIX/build"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/gcc-cross.log" -Value $logMessage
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

function Download-Source {
    param([string]$Url, [string]$OutputFile, [string]$ExpectedHash = "")

    if (Test-Path $OutputFile) {
        if ($ExpectedHash) {
            $actualHash = Get-FileHash -Path $OutputFile -Algorithm SHA256 | Select-Object -ExpandProperty Hash
            if ($actualHash -eq $ExpectedHash) {
                Write-Log "Source already downloaded and verified: $OutputFile"
                return $true
            }
        } else {
            Write-Log "Source already downloaded: $OutputFile"
            return $true
        }
    }

    Write-Log "Downloading $Url..."
    try {
        Invoke-WebRequest -Uri $Url -OutFile $OutputFile -UseBasicParsing
        if ($ExpectedHash) {
            $actualHash = Get-FileHash -Path $OutputFile -Algorithm SHA256 | Select-Object -ExpandProperty Hash
            if ($actualHash -ne $ExpectedHash) {
                Write-Log "Hash mismatch for $OutputFile" "ERROR"
                return $false
            }
        }
        return $true
    } catch {
        Write-Log "Failed to download $Url: $($_.Exception.Message)" "ERROR"
        return $false
    }
}

function Extract-Source {
    param([string]$Archive, [string]$DestDir)

    if (Test-Path "$DestDir/.extracted") {
        Write-Log "Already extracted: $DestDir"
        return $true
    }

    Write-Log "Extracting $Archive to $DestDir..."
    $null = New-Item -ItemType Directory -Force -Path $DestDir

    try {
        if ($Archive -match '\.tar\.(gz|xz|bz2)$') {
            & tar -xf $Archive -C $DestDir --strip-components=1
        } elseif ($Archive -match '\.zip$') {
            Expand-Archive -Path $Archive -DestinationPath $DestDir -Force
        } else {
            Write-Log "Unknown archive format: $Archive" "ERROR"
            return $false
        }
        New-Item -ItemType File -Force -Path "$DestDir/.extracted" | Out-Null
        return $true
    } catch {
        Write-Log "Failed to extract $Archive: $($_.Exception.Message)" "ERROR"
        return $false
    }
}

function Get-TargetConfig {
    param([string]$Target)
    return $config["target.$Target"]
}

function Build-Binutils {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$BuildDir, [string]$LogFile)

    Write-Log "Building binutils for $Target..."

    $binutilsDir = "$BuildDir/binutils"
    if ($SKIP_EXISTING -and (Test-Path "$ToolchainDir/bin/${Triple}-ld")) {
        Write-Log "binutils already installed, skipping"
        return $true
    }

    # Download
    $binutilsArchive = "$CACHE_DIR/binutils-$BINUTILS_VERSION.tar.xz"
    if (-not (Download-Source "https://ftp.gnu.org/gnu/binutils/binutils-$BINUTILS_VERSION.tar.xz" $binutilsArchive)) {
        return $false
    }

    # Extract
    if (-not (Extract-Source $binutilsArchive "$BuildDir/binutils-src")) {
        return $false
    }

    # Configure
    $configArgs = @(
        "--target=$Triple",
        "--prefix=$ToolchainDir",
        "--with-sysroot=$PREFIX/sysroots/$Triple",
        "--disable-nls",
        "--disable-werror",
        "--enable-gold" * $ENABLE_GOLD,
        "--enable-plugins" * $ENABLE_PLUGINS,
        "--enable-threads",
        "--enable-deterministic-archives",
        "--with-system-zlib",
    )

    $configCmd = "./configure " + ($configArgs -join " ")
    if (-not (Invoke-CommandLogged $configCmd "$BuildDir/binutils-src" $LogFile)) {
        return $false
    }

    # Build
    if (-not (Invoke-CommandLogged "make -j$JOBS" "$BuildDir/binutils-src" $LogFile)) {
        return $false
    }

    # Install
    if (-not (Invoke-CommandLogged "make install" "$BuildDir/binutils-src" $LogFile)) {
        return $false
    }

    Write-Log "binutils for $Target built and installed successfully"
    return $true
}

function Build-GCCStage1 {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$BuildDir, [string]$LogFile)

    Write-Log "Building GCC stage1 for $Target..."

    $gccDir = "$BuildDir/gcc-stage1"
    $marker = "$gccDir/.stage1_done"
    if ($SKIP_EXISTING -and (Test-Path $marker)) {
        Write-Log "GCC stage1 already built, skipping"
        return $true
    }

    # Download GCC
    $gccArchive = "$CACHE_DIR/gcc-$GCC_VERSION.tar.xz"
    if (-not (Download-Source "https://ftp.gnu.org/gnu/gcc/gcc-$GCC_VERSION/gcc-$GCC_VERSION.tar.xz" $gccArchive)) {
        return $false
    }

    # Extract
    if (-not (Extract-Source $gccArchive "$BuildDir/gcc-src")) {
        return $false
    }

    # Download prerequisites
    $prereqDir = "$BuildDir/gcc-src"
    $prereqs = @(
        @("gmp", $GMP_VERSION, "https://ftp.gnu.org/gnu/gmp/gmp-$GMP_VERSION.tar.xz"),
        @("mpfr", $MPFR_VERSION, "https://ftp.gnu.org/gnu/mpfr/mpfr-$MPFR_VERSION.tar.xz"),
        @("mpc", $MPC_VERSION, "https://ftp.gnu.org/gnu/mpc/mpc-$MPC_VERSION.tar.gz"),
        @("isl", $ISL_VERSION, "http://isl.gforge.inria.fr/isl-$ISL_VERSION.tar.xz")
    )

    foreach ($prereq in $prereqs) {
        $name = $prereq[0]
        $version = $prereq[1]
        $url = $prereq[2]
        $archive = "$CACHE_DIR/$name-$version.tar.xz"
        if ($url -match '\.gz$') { $archive = "$CACHE_DIR/$name-$version.tar.gz" }
        if (-not (Download-Source $url $archive)) { return $false }
        if (-not (Extract-Source $archive "$prereqDir/$name")) { return $false }
    }

    # Configure stage1
    $configArgs = @(
        "--target=$Triple",
        "--prefix=$ToolchainDir",
        "--with-sysroot=$PREFIX/sysroots/$Triple",
        "--with-newlib",
        "--without-headers",
        "--enable-languages=c,c++",
        "--disable-shared",
        "--disable-threads",
        "--disable-libatomic",
        "--disable-libgomp",
        "--disable-libquadmath",
        "--disable-libssp",
        "--disable-libvtv",
        "--disable-libstdcxx",
        "--disable-nls",
        "--disable-werror",
        "--enable-lto" * $ENABLE_LTO,
        "--with-system-zlib",
        "--enable-default-pie",
        "--enable-static",
    )

    $configCmd = "$BuildDir/gcc-src/configure " + ($configArgs -join " ")
    if (-not (Invoke-CommandLogged $configCmd $gccDir $LogFile)) {
        return $false
    }

    # Build
    if (-not (Invoke-CommandLogged "make -j$JOBS all-gcc all-target-libgcc" $gccDir $LogFile)) {
        return $false
    }

    # Install
    if (-not (Invoke-CommandLogged "make install-gcc install-target-libgcc" $gccDir $LogFile)) {
        return $false
    }

    New-Item -ItemType File -Force -Path $marker | Out-Null
    Write-Log "GCC stage1 for $Target built and installed successfully"
    return $true
}

function Build-Glibc {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$BuildDir, [string]$LogFile)

    Write-Log "Building glibc for $Target..."

    $glibcDir = "$BuildDir/glibc"
    $marker = "$glibcDir/.glibc_done"
    if ($SKIP_EXISTING -and (Test-Path $marker)) {
        Write-Log "glibc already built, skipping"
        return $true
    }

    # Download glibc
    $glibcArchive = "$CACHE_DIR/glibc-$GLIBC_VERSION.tar.xz"
    if (-not (Download-Source "https://ftp.gnu.org/gnu/glibc/glibc-$GLIBC_VERSION.tar.xz" $glibcArchive)) {
        return $false
    }

    # Extract
    if (-not (Extract-Source $glibcArchive "$BuildDir/glibc-src")) {
        return $false
    }

    # Configure
    $env:CC = "$ToolchainDir/bin/${Triple}-gcc"
    $env:CXX = "$ToolchainDir/bin/${Triple}-g++"
    $env:AR = "$ToolchainDir/bin/${Triple}-ar"
    $env:RANLIB = "$ToolchainDir/bin/${Triple}-ranlib"

    $configArgs = @(
        "--host=$Triple",
        "--prefix=/usr",
        "--with-headers=$PREFIX/sysroots/$Triple/usr/include",
        "--disable-werror",
        "--enable-kernel=4.19",
        "--enable-stack-protector=strong",
        "--enable-bind-now",
        "--disable-profile",
        "--disable-debug",
        "--enable-obsolete-rpc",
        "libc_cv_forced_unwind=yes",
        "libc_cv_c_cleanup=yes",
    )

    $configCmd = "$BuildDir/glibc-src/configure " + ($configArgs -join " ")
    if (-not (Invoke-CommandLogged $configCmd $glibcDir $LogFile)) {
        return $false
    }

    # Build
    if (-not (Invoke-CommandLogged "make -j$JOBS" $glibcDir $LogFile)) {
        return $false
    }

    # Install
    $installRoot = "$PREFIX/sysroots/$Triple"
    if (-not (Invoke-CommandLogged "make install_root=$installRoot install" $glibcDir $LogFile)) {
        return $false
    }

    New-Item -ItemType File -Force -Path $marker | Out-Null
    Write-Log "glibc for $Target built and installed successfully"
    return $true
}

function Build-GCCStage2 {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$BuildDir, [string]$LogFile)

    Write-Log "Building GCC stage2 for $Target..."

    $gccDir = "$BuildDir/gcc-stage2"
    $marker = "$gccDir/.stage2_done"
    if ($SKIP_EXISTING -and (Test-Path $marker)) {
        Write-Log "GCC stage2 already built, skipping"
        return $true
    }

    $env:CC = "$ToolchainDir/bin/${Triple}-gcc"
    $env:CXX = "$ToolchainDir/bin/${Triple}-g++"
    $env:AR = "$ToolchainDir/bin/${Triple}-ar"
    $env:RANLIB = "$ToolchainDir/bin/${Triple}-ranlib"

    # Configure stage2
    $configArgs = @(
        "--target=$Triple",
        "--prefix=$ToolchainDir",
        "--with-sysroot=$PREFIX/sysroots/$Triple",
        "--enable-languages=$LANGUAGES",
        "--enable-shared",
        "--enable-threads=posix",
        "--enable-libatomic",
        "--enable-libgomp",
        "--enable-libquadmath",
        "--enable-libssp",
        "--enable-libvtv",
        "--enable-libstdcxx",
        "--enable-libstdcxx-time",
        "--enable-__cxa_atexit",
        "--disable-libunwind-exceptions",
        "--disable-nls",
        "--disable-werror",
        "--enable-lto" * $ENABLE_LTO,
        "--with-system-zlib",
        "--enable-default-pie",
        "--enable-static",
        "--enable-linker-build-id",
        "--enable-plugin" * $ENABLE_PLUGINS,
        "--enable-gold" * $ENABLE_GOLD,
    )

    $configCmd = "$BuildDir/gcc-src/configure " + ($configArgs -join " ")
    if (-not (Invoke-CommandLogged $configCmd $gccDir $LogFile)) {
        return $false
    }

    # Build
    if (-not (Invoke-CommandLogged "make -j$JOBS" $gccDir $LogFile)) {
        return $false
    }

    # Install
    if (-not (Invoke-CommandLogged "make install" $gccDir $LogFile)) {
        return $false
    }

    New-Item -ItemType File -Force -Path $marker | Out-Null
    Write-Log "GCC stage2 for $Target built and installed successfully"
    return $true
}

function Build-GCCStage3 {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$BuildDir, [string]$LogFile)

    Write-Log "Building GCC stage3 (verification build) for $Target..."

    $gccDir = "$BuildDir/gcc-stage3"
    $marker = "$gccDir/.stage3_done"
    if ($SKIP_EXISTING -and (Test-Path $marker)) {
        Write-Log "GCC stage3 already built, skipping"
        return $true
    }

    $env:CC = "$ToolchainDir/bin/${Triple}-gcc"
    $env:CXX = "$ToolchainDir/bin/${Triple}-g++"
    $env:AR = "$ToolchainDir/bin/${Triple}-ar"
    $env:RANLIB = "$ToolchainDir/bin/${Triple}-ranlib"

    # Configure stage3 (same as stage2 but built with stage2 compiler)
    $configArgs = @(
        "--target=$Triple",
        "--prefix=$ToolchainDir",
        "--with-sysroot=$PREFIX/sysroots/$Triple",
        "--enable-languages=$LANGUAGES",
        "--enable-shared",
        "--enable-threads=posix",
        "--enable-libatomic",
        "--enable-libgomp",
        "--enable-libquadmath",
        "--enable-libssp",
        "--enable-libvtv",
        "--enable-libstdcxx",
        "--enable-libstdcxx-time",
        "--enable-__cxa_atexit",
        "--disable-libunwind-exceptions",
        "--disable-nls",
        "--disable-werror",
        "--enable-lto" * $ENABLE_LTO,
        "--with-system-zlib",
        "--enable-default-pie",
        "--enable-static",
        "--enable-linker-build-id",
        "--enable-plugin" * $ENABLE_PLUGINS,
        "--enable-gold" * $ENABLE_GOLD,
        "--enable-checking=release",
    )

    $configCmd = "$BuildDir/gcc-src/configure " + ($configArgs -join " ")
    if (-not (Invoke-CommandLogged $configCmd $gccDir $LogFile)) {
        return $false
    }

    # Build
    if (-not (Invoke-CommandLogged "make -j$JOBS" $gccDir $LogFile)) {
        return $false
    }

    # Compare with stage2 (verification)
    Write-Log "Comparing stage2 and stage3 builds..."
    $compareResult = & diff -r "$BuildDir/gcc-stage2/gcc" "$gccDir/gcc" 2>&1 | head -20
    if ($LASTEXITCODE -eq 0) {
        Write-Log "Stage2 and Stage3 builds are identical - verification passed!"
    } else {
        Write-Log "Stage2 and Stage3 builds differ (this may be expected):" "WARN"
        Write-Log $compareResult "WARN"
    }

    New-Item -ItemType File -Force -Path $marker | Out-Null
    Write-Log "GCC stage3 for $Target built successfully"
    return $true
}

function Build-GCCForTarget {
    param([string]$Target)

    $targetConfig = Get-TargetConfig $Target
    if (-not $targetConfig) {
        Write-Log "No configuration found for target: $Target" "ERROR"
        return $false
    }

    $TRIPLE = $targetConfig["triple"]
    $TOOLCHAIN_DIR = "$PREFIX/toolchains/$TRIPLE"
    $BUILD_DIR = "$PREFIX/build/gcc-$TRIPLE"
    $LOG_FILE = "$LOG_DIR/gcc-$TRIPLE.log"

    Write-Log "=== Building GCC toolchain for $Target ($TRIPLE) ==="

    $null = New-Item -ItemType Directory -Force -Path $TOOLCHAIN_DIR, $BUILD_DIR, "$PREFIX/sysroots/$TRIPLE"

    # Stage 1: binutils
    if ("binutils" -in $Stages) {
        if (-not (Build-Binutils $Target $TRIPLE $TOOLCHAIN_DIR $BUILD_DIR $LOG_FILE)) {
            return $false
        }
    }

    # Stage 2: GCC stage1
    if ("gcc-stage1" -in $Stages) {
        if (-not (Build-GCCStage1 $Target $TRIPLE $TOOLCHAIN_DIR $BUILD_DIR $LOG_FILE)) {
            return $false
        }
    }

    # Stage 3: glibc
    if ("glibc" -in $Stages) {
        if (-not (Build-Glibc $Target $TRIPLE $TOOLCHAIN_DIR $BUILD_DIR $LOG_FILE)) {
            return $false
        }
    }

    # Stage 4: GCC stage2
    if ("gcc-stage2" -in $Stages) {
        if (-not (Build-GCCStage2 $Target $TRIPLE $TOOLCHAIN_DIR $BUILD_DIR $LOG_FILE)) {
            return $false
        }
    }

    # Stage 5: GCC stage3 (verification)
    if ("gcc-stage3" -in $Stages) {
        if (-not (Build-GCCStage3 $Target $TRIPLE $TOOLCHAIN_DIR $BUILD_DIR $LOG_FILE)) {
            return $false
        }
    }

    # Verify final toolchain
    $gccPath = "$TOOLCHAIN_DIR/bin/${TRIPLE}-gcc"
    if (Test-Path $gccPath) {
        $version = & $gccPath --version | Select-Object -First 1
        Write-Log "Successfully built GCC toolchain for $Target: $version"
        return $true
    } else {
        Write-Log "GCC toolchain build appears to have failed - gcc not found at $gccPath" "ERROR"
        return $false
    }
}

# Main execution
Write-Log "=== GCC cross-compilation build started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "Targets: $($Targets -join ', ')"
Write-Log "Jobs: $JOBS"
Write-Log "Stages: $($Stages -join ', ')"
Write-Log "GCC Version: $GCC_VERSION"
Write-Log "Binutils Version: $BINUTILS_VERSION"
Write-Log "glibc Version: $GLIBC_VERSION"

$failed = @()
foreach ($target in $Targets) {
    $success = Build-GCCForTarget $target
    if (-not $success) {
        $failed += $target
    }
}

if ($failed.Count -gt 0) {
    Write-Log "Build failed for targets: $($failed -join ', ')" "ERROR"
    exit 1
} else {
    Write-Log "=== All GCC toolchains built successfully ==="
    exit 0
}