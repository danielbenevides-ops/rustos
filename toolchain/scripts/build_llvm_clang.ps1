<#
.SYNOPSIS
    Build LLVM/Clang cross-compilation toolchain for all supported targets
.DESCRIPTION
    This script builds LLVM/Clang with support for cross-compilation to x86_64, aarch64, riscv64, ppc64le, and s390x.
    It builds clang, lld, compiler-rt, libcxx, libcxxabi, and libunwind.
.NOTES
    Requires: git, cmake, ninja, python3, gcc/g++ (host compiler)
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
    [switch]$Verbose,

    [Parameter(Mandatory=$false)]
    [string]$BuildType = "Release"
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
$llvmConfig = $config["llvm_clang"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"
$CACHE_DIR = $globalConfig["cache_dir"] ?? "$PREFIX/cache"
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$JOBS = if ($Jobs -gt 0) { $Jobs } elseif ([int]::TryParse($globalConfig["jobs"], [ref]$null)) { [int]$globalConfig["jobs"] } else { [Environment]::ProcessorCount }
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))
$SKIP_EXISTING = $SkipExisting -or ([bool]::TryParse($globalConfig["skip_existing"], [ref]$null))
$BUILD_TYPE = $BuildType

# Create directories
$null = New-Item -ItemType Directory -Force -Path $CACHE_DIR, $LOG_DIR, "$PREFIX/toolchains/llvm"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/llvm-clang.log" -Value $logMessage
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

function Build-LLVMClang {
    param([string[]]$Targets)

    $LLVM_DIR = "$PREFIX/src/llvm-project"
    $BUILD_DIR = "$PREFIX/build/llvm"
    $INSTALL_DIR = "$PREFIX/toolchains/llvm"
    $LOG_FILE = "$LOG_DIR/llvm-clang-build.log"

    Write-Log "Building LLVM/Clang for targets: $($Targets -join ', ')"

    # Check if already built
    if ($SKIP_EXISTING -and (Test-Path "$INSTALL_DIR/bin/clang")) {
        Write-Log "LLVM/Clang already exists at $INSTALL_DIR, skipping (use -Clean to rebuild)" "WARN"
        return $true
    }

    # Clean if requested
    if ($Clean) {
        if (Test-Path $BUILD_DIR) {
            Write-Log "Cleaning build directory: $BUILD_DIR"
            Remove-Item -Recurse -Force $BUILD_DIR -ErrorAction SilentlyContinue
        }
        if (Test-Path $INSTALL_DIR) {
            Write-Log "Cleaning install directory: $INSTALL_DIR"
            Remove-Item -Recurse -Force $INSTALL_DIR -ErrorAction SilentlyContinue
        }
    }

    $null = New-Item -ItemType Directory -Force -Path $BUILD_DIR, $INSTALL_DIR

    # Clone LLVM project
    if (-not (Test-Path "$LLVM_DIR/.git")) {
        Write-Log "Cloning LLVM project repository..."
        $cloneUrl = $llvmConfig.repository
        $version = $llvmConfig.version
        if (-not (Invoke-CommandLogged "git clone --depth 1 --branch llvmorg-$version $cloneUrl $LLVM_DIR" "$PREFIX/src" $LOG_FILE)) {
            return $false
        }
    } else {
        Write-Log "Updating LLVM project repository..."
        Invoke-CommandLogged "git -C $LLVM_DIR fetch --tags" $LLVM_DIR $LOG_FILE
        Invoke-CommandLogged "git -C $LLVM_DIR checkout llvmorg-$($llvmConfig.version)" $LLVM_DIR $LOG_FILE
    }

    # Configure CMake
    $projects = $llvmConfig.projects -join ";"
    $targets = $llvmConfig.targets -join ";"

    $cmakeArgs = @(
        "-G", "Ninja",
        "-DCMAKE_BUILD_TYPE=$BUILD_TYPE",
        "-DCMAKE_INSTALL_PREFIX=$INSTALL_DIR",
        "-DLLVM_ENABLE_PROJECTS=$projects",
        "-DLLVM_TARGETS_TO_BUILD=$targets",
        "-DLLVM_ENABLE_RUNTIMES=compiler-rt;libcxx;libcxxabi;libunwind",
        "-DLLVM_ENABLE_LTO=Thin",
        "-DLLVM_ENABLE_LLD=ON",
        "-DLLVM_PARALLEL_LINK_JOBS=4",
        "-DLLVM_PARALLEL_COMPILE_JOBS=$JOBS",
        "-DCLANG_DEFAULT_CXX_STDLIB=libc++",
        "-DCLANG_DEFAULT_LINKER=lld",
        "-DCLANG_ENABLE_BOOTSTRAP=ON",
        "-DCLANG_BOOTSTRAP_TARGETS=$targets",
        "-DCOMPILER_RT_BUILD_BUILTINS=ON",
        "-DCOMPILER_RT_BUILD_SANITIZERS=ON",
        "-DCOMPILER_RT_BUILD_XRAY=ON",
        "-DCOMPILER_RT_BUILD_LIBFUZZER=ON",
        "-DCOMPILER_RT_BUILD_PROFILE=ON",
        "-DCOMPILER_RT_DEFAULT_TARGET_ONLY=OFF",
        "-DLIBCXX_ENABLE_STATIC=ON",
        "-DLIBCXX_ENABLE_SHARED=OFF",
        "-DLIBCXX_ENABLE_EXPERIMENTAL_LIBRARY=OFF",
        "-DLIBCXXABI_ENABLE_STATIC=ON",
        "-DLIBCXXABI_ENABLE_SHARED=OFF",
        "-DLIBUNWIND_ENABLE_STATIC=ON",
        "-DLIBUNWIND_ENABLE_SHARED=OFF",
        "-DLLVM_INSTALL_TOOLCHAIN_ONLY=ON",
        "-DLLVM_INSTALL_UTILS=ON",
        "-DPYTHON_EXECUTABLE=$(which python3)",
        "-DCMAKE_C_COMPILER=clang",
        "-DCMAKE_CXX_COMPILER=clang++",
        "$LLVM_DIR/llvm"
    )

    if ($llvmConfig.ccache -eq "true") {
        $cmakeArgs += "-DLLVM_CCACHE_BUILD=ON"
    }

    Write-Log "Configuring LLVM with CMake..."
    $cmakeCmd = "cmake " + ($cmakeArgs -join " ")
    if (-not (Invoke-CommandLogged $cmakeCmd $BUILD_DIR $LOG_FILE)) {
        return $false
    }

    # Build
    Write-Log "Building LLVM/Clang (this will take a very long time)..."
    $buildCmd = "ninja -j$JOBS"
    if (-not (Invoke-CommandLogged $buildCmd $BUILD_DIR $LOG_FILE)) {
        return $false
    }

    # Install
    Write-Log "Installing LLVM/Clang..."
    if (-not (Invoke-CommandLogged "ninja install" $BUILD_DIR $LOG_FILE)) {
        return $false
    }

    # Verify installation
    $clangPath = "$INSTALL_DIR/bin/clang"
    if (Test-Path $clangPath) {
        $version = & $clangPath --version | Select-Object -First 1
        Write-Log "Successfully built LLVM/Clang: $version"

        # Create target-specific symlinks/wrappers
        foreach ($target in $Targets) {
            $targetConfig = Get-TargetConfig $target
            $triple = $targetConfig["triple"]
            $clangTarget = "$INSTALL_DIR/bin/${triple}-clang"
            if (-not (Test-Path $clangTarget)) {
                # Create wrapper script
                $wrapper = @"
#!/bin/bash
exec "$INSTALL_DIR/bin/clang" --target=$triple "\$@"
"@
                Set-Content -Path $clangTarget -Value $wrapper -Encoding UTF8
                Set-ItemProperty -Path $clangTarget -Name IsReadOnly -Value $false
                (Get-Item $clangTarget).Attributes = "Executable"
            }
        }
        return $true
    } else {
        Write-Log "LLVM/Clang build appears to have failed - clang not found at $clangPath" "ERROR"
        return $false
    }
}

# Main execution
Write-Log "=== LLVM/Clang build started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "Targets: $($Targets -join ', ')"
Write-Log "Jobs: $JOBS"
Write-Log "Build Type: $BUILD_TYPE"

$success = Build-LLVMClang $Targets

if (-not $success) {
    Write-Log "LLVM/Clang build failed" "ERROR"
    exit 1
} else {
    Write-Log "=== LLVM/Clang built successfully ==="
    exit 0
}