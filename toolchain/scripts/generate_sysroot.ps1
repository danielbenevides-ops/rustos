<#
.SYNOPSIS
    Generate sysroots for cross-compilation targets
.DESCRIPTION
    This script creates complete sysroots with kernel headers, libc headers, CRT objects,
    and libraries for all supported targets.
.NOTES
    Requires: Previously built toolchains (musl-cross-make or GCC)
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [string]$ToolchainType = "musl",  # musl, gcc, llvm

    [Parameter(Mandatory=$false)]
    [switch]$Clean,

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
$sysrootConfig = $config["sysroot"]

$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))

$GENERATE = [bool]::TryParse($sysrootConfig.generate, [ref]$null)
$KERNEL_HEADERS = [bool]::TryParse($sysrootConfig.kernel_headers, [ref]$null)
$LIBC_HEADERS = [bool]::TryParse($sysrootConfig.libc_headers, [ref]$null)
$CRT_OBJECTS = [bool]::TryParse($sysrootConfig.crt_objects, [ref]$null)
$STRIP = [bool]::TryParse($sysrootConfig.strip, [ref]$null)

# Create directories
$null = New-Item -ItemType Directory -Force -Path $LOG_DIR, "$PREFIX/sysroots"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/sysroot.log" -Value $logMessage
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

function Download-KernelHeaders {
    param([string]$Target, [string]$Arch, [string]$CacheDir, [string]$LogFile)

    Write-Log "Downloading Linux kernel headers for $Target ($Arch)..."

    $kernelVersion = "6.6.30"  # LTS version
    $kernelUrl = "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$kernelVersion.tar.xz"
    $kernelArchive = "$CacheDir/linux-$kernelVersion.tar.xz"
    $kernelSrc = "$CacheDir/linux-$kernelVersion"

    if (-not (Download-Source $kernelUrl $kernelArchive)) {
        return $false
    }

    if (-not (Extract-Source $kernelArchive $kernelSrc)) {
        return $false
    }

    return $true
}

function Install-KernelHeaders {
    param([string]$Target, [string]$Triple, [string]$Arch, [string]$KernelSrc, [string]$SysrootDir, [string]$LogFile)

    Write-Log "Installing kernel headers for $Target..."

    $headersDir = "$SysrootDir/usr/include"
    $null = New-Item -ItemType Directory -Force -Path $headersDir

    # Architecture mapping for kernel headers
    $kernelArchMap = @{
        "x86_64" = "x86"
        "aarch64" = "arm64"
        "riscv64" = "riscv"
        "ppc64le" = "powerpc"
        "s390x" = "s390"
    }
    $kernelArch = $kernelArchMap[$Arch] ?? $Arch

    # Install headers
    $makeCmd = "make ARCH=$kernelArch INSTALL_HDR_PATH=$headersDir headers_install"
    if (-not (Invoke-CommandLogged $makeCmd $KernelSrc $LogFile)) {
        return $false
    }

    # Clean up unnecessary files
    Get-ChildItem -Path "$headersDir" -Recurse -Include "*.h" | Where-Object { $_.Name -match "^\." } | Remove-Item -Force

    Write-Log "Kernel headers installed to $headersDir"
    return $true
}

function Install-MuslHeaders {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$SysrootDir, [string]$LogFile)

    Write-Log "Installing musl libc headers for $Target..."

    $muslInclude = "$ToolchainDir/include"
    $sysrootInclude = "$SysrootDir/usr/include"
    $sysrootLib = "$SysrootDir/usr/lib"

    $null = New-Item -ItemType Directory -Force -Path $sysrootInclude, $sysrootLib

    # Copy headers
    if (Test-Path $muslInclude) {
        Copy-Item -Path "$muslInclude/*" -Destination $sysrootInclude -Recurse -Force
        Write-Log "Copied musl headers from $muslInclude to $sysrootInclude"
    }

    # Copy libraries
    $muslLib = "$ToolchainDir/lib"
    if (Test-Path $muslLib) {
        Copy-Item -Path "$muslLib/*" -Destination $sysrootLib -Recurse -Force
        Write-Log "Copied musl libraries from $muslLib to $sysrootLib"
    }

    # Copy CRT objects
    $crtFiles = @("crt1.o", "crti.o", "crtn.o", "Scrt1.o", "rcrt1.o")
    foreach ($crt in $crtFiles) {
        $src = "$muslLib/$crt"
        $dst = "$sysrootLib/$crt"
        if (Test-Path $src) {
            Copy-Item -Path $src -Destination $dst -Force
        }
    }

    return $true
}

function Install-GlibcHeaders {
    param([string]$Target, [string]$Triple, [string]$ToolchainDir, [string]$SysrootDir, [string]$LogFile)

    Write-Log "Installing glibc headers for $Target..."

    $sysrootInclude = "$SysrootDir/usr/include"
    $sysrootLib = "$SysrootDir/usr/lib"

    $null = New-Item -ItemType Directory -Force -Path $sysrootInclude, $sysrootLib

    # Copy from toolchain sysroot
    $toolchainSysroot = "$ToolchainDir/$Triple/sysroot"
    if (Test-Path $toolchainSysroot) {
        Copy-Item -Path "$toolchainSysroot/usr/include/*" -Destination $sysrootInclude -Recurse -Force
        Copy-Item -Path "$toolchainSysroot/usr/lib/*" -Destination $sysrootLib -Recurse -Force
        Copy-Item -Path "$toolchainSysroot/lib/*" -Destination "$SysrootDir/lib" -Recurse -Force -ErrorAction SilentlyContinue
        Write-Log "Copied glibc headers and libraries from $toolchainSysroot"
    }

    return $true
}

function Install-LLVMHeaders {
    param([string]$Target, [string]$Triple, [string]$LLVMDir, [string]$SysrootDir, [string]$LogFile)

    Write-Log "Installing LLVM libcxx/libcxxabi headers for $Target..."

    $sysrootInclude = "$SysrootDir/usr/include"
    $sysrootLib = "$SysrootDir/usr/lib"

    $null = New-Item -ItemType Directory -Force -Path $sysrootInclude, $sysrootLib

    # Copy libcxx headers
    $libcxxInclude = "$LLVMDir/include/c++/v1"
    if (Test-Path $libcxxInclude) {
        Copy-Item -Path "$libcxxInclude/*" -Destination "$sysrootInclude/c++/v1" -Recurse -Force
        Write-Log "Copied libcxx headers"
    }

    # Copy libcxxabi headers
    $libcxxabiInclude = "$LLVMDir/include/__cxxabi"
    if (Test-Path $libcxxabiInclude) {
        Copy-Item -Path "$libcxxabiInclude/*" -Destination "$sysrootInclude/__cxxabi" -Recurse -Force
    }

    # Copy libraries
    $llvmLib = "$LLVMDir/lib"
    if (Test-Path $llvmLib) {
        Get-ChildItem -Path $llvmLib -Include "libc++.a", "libc++abi.a", "libunwind.a" | ForEach-Object {
            Copy-Item -Path $_.FullName -Destination $sysrootLib -Force
        }
        Write-Log "Copied LLVM libraries"
    }

    return $true
}

function Strip-Libraries {
    param([string]$SysrootDir, [string]$Triple, [string]$ToolchainDir, [string]$LogFile)

    Write-Log "Stripping debug symbols from libraries in $SysrootDir..."

    $stripTool = "$ToolchainDir/bin/${Triple}-strip"
    if (-not (Test-Path $stripTool)) {
        $stripTool = "strip"
    }

    $libDirs = @(
        "$SysrootDir/usr/lib",
        "$SysrootDir/lib",
        "$SysrootDir/usr/lib64",
        "$SysrootDir/lib64"
    )

    foreach ($libDir in $libDirs) {
        if (Test-Path $libDir) {
            Get-ChildItem -Path $libDir -Recurse -Include "*.a", "*.so", "*.so.*" | ForEach-Object {
                $file = $_.FullName
                try {
                    & $stripTool --strip-debug $file 2>$null
                } catch {
                    # Ignore strip errors
                }
            }
        }
    }

    Write-Log "Stripping completed"
    return $true
}

function Create-SysrootLinks {
    param([string]$SysrootDir, [string]$Triple)

    Write-Log "Creating sysroot compatibility links..."

    # Create standard directory structure
    $dirs = @(
        "usr/include",
        "usr/lib",
        "usr/lib/pkgconfig",
        "usr/share/pkgconfig",
        "lib",
        "lib64",
        "etc",
        "var"
    )

    foreach ($dir in $dirs) {
        $null = New-Item -ItemType Directory -Force -Path "$SysrootDir/$dir"
    }

    # Create lib -> lib64 symlink for 64-bit targets
    if (-not (Test-Path "$SysrootDir/lib64") -and (Test-Path "$SysrootDir/lib")) {
        try {
            New-Item -ItemType SymbolicLink -Path "$SysrootDir/lib64" -Target "lib" -Force | Out-Null
        } catch {
            # Symlinks may require admin on Windows
        }
    }

    # Create usr/lib -> lib symlink
    if (-not (Test-Path "$SysrootDir/usr/lib") -and (Test-Path "$SysrootDir/lib")) {
        try {
            New-Item -ItemType SymbolicLink -Path "$SysrootDir/usr/lib" -Target "../lib" -Force | Out-Null
        } catch {
        }
    }

    return $true
}

function Generate-PkgConfigFiles {
    param([string]$Target, [string]$Triple, [string]$SysrootDir, [string]$ToolchainDir, [string]$LogFile)

    Write-Log "Generating pkg-config files for $Target..."

    $pcDir = "$SysrootDir/usr/lib/pkgconfig"
    $null = New-Item -ItemType Directory -Force -Path $pcDir

    # Get compiler paths
    $cc = "$ToolchainDir/bin/${Triple}-gcc"
    $cxx = "$ToolchainDir/bin/${Triple}-g++"
    $ar = "$ToolchainDir/bin/${Triple}-ar"
    $strip = "$ToolchainDir/bin/${Triple}-strip"
    $ranlib = "$ToolchainDir/bin/${Triple}-ranlib"

    # Generate basic pkg-config files for common libraries
    $libraries = @{
        "libc" = @{
            description = "C standard library"
            version = "1.0"
            libs = "-lc"
            cflags = "-I${SysrootDir}/usr/include"
        }
        "libm" = @{
            description = "Math library"
            version = "1.0"
            libs = "-lm"
            cflags = ""
        }
        "libpthread" = @{
            description = "POSIX threads library"
            version = "1.0"
            libs = "-lpthread"
            cflags = ""
        }
        "libdl" = @{
            description = "Dynamic loading library"
            version = "1.0"
            libs = "-ldl"
            cflags = ""
        }
        "librt" = @{
            description = "Real-time library"
            version = "1.0"
            libs = "-lrt"
            cflags = ""
        }
        "libgcc" = @{
            description = "GCC support library"
            version = "1.0"
            libs = "-lgcc"
            cflags = ""
        }
        "libstdc++" = @{
            description = "GNU Standard C++ Library"
            version = "1.0"
            libs = "-lstdc++"
            cflags = "-I${SysrootDir}/usr/include/c++/v1"
        }
    }

    foreach ($lib in $libraries.Keys) {
        $info = $libraries[$lib]
        $pcContent = @"
prefix=${SysrootDir}/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: $lib
Description: $($info.description)
Version: $($info.version)
Libs: $($info.libs)
Cflags: $($info.cflags)
"@
        Set-Content -Path "$pcDir/$lib.pc" -Value $pcContent -Encoding UTF8
    }

    Write-Log "Generated pkg-config files in $pcDir"
    return $true
}

function Generate-SysrootForTarget {
    param([string]$Target)

    $targetConfig = Get-TargetConfig $Target
    if (-not $targetConfig) {
        Write-Log "No configuration found for target: $Target" "ERROR"
        return $false
    }

    $TRIPLE = $targetConfig["triple"]
    $ARCH = $targetConfig["arch"]
    $KERNEL_ARCH = $targetConfig["kernel_arch"]
    $SYSROOT_DIR = "$PREFIX/sysroots/$TRIPLE"
    $TOOLCHAIN_DIR = "$PREFIX/toolchains/$TRIPLE"
    $LLVM_DIR = "$PREFIX/toolchains/llvm"
    $LOG_FILE = "$LOG_DIR/sysroot-$TRIPLE.log"

    Write-Log "=== Generating sysroot for $Target ($TRIPLE) ==="

    if ($Clean -and (Test-Path $SYSROOT_DIR)) {
        Write-Log "Cleaning sysroot directory: $SYSROOT_DIR"
        Remove-Item -Recurse -Force $SYSROOT_DIR -ErrorAction SilentlyContinue
    }

    $null = New-Item -ItemType Directory -Force -Path $SYSROOT_DIR

    # Determine toolchain type and paths
    $toolchainPath = switch ($ToolchainType) {
        "musl" { $TOOLCHAIN_DIR }
        "gcc" { $TOOLCHAIN_DIR }
        "llvm" { $LLVM_DIR }
        default { $TOOLCHAIN_DIR }
    }

    # Create directory structure
    Create-SysrootLinks $SYSROOT_DIR $TRIPLE

    # Install kernel headers
    if ($KERNEL_HEADERS) {
        $kernelCache = "$PREFIX/cache/kernel-headers-$KERNEL_ARCH"
        if (-not (Test-Path "$kernelCache/.headers_installed")) {
            if (-not (Download-KernelHeaders $Target $KERNEL_ARCH $PREFIX/cache $LOG_FILE)) {
                return $false
            }
            $kernelSrc = "$PREFIX/cache/linux-6.6.30"
            if (-not (Install-KernelHeaders $Target $TRIPLE $KERNEL_ARCH $kernelSrc $SYSROOT_DIR $LOG_FILE)) {
                return $false
            }
            New-Item -ItemType File -Force -Path "$kernelCache/.headers_installed" | Out-Null
        } else {
            Write-Log "Kernel headers already installed, reusing..."
            $kernelSrc = "$PREFIX/cache/linux-6.6.30"
            Install-KernelHeaders $Target $TRIPLE $KERNEL_ARCH $kernelSrc $SYSROOT_DIR $LOG_FILE
        }
    }

    # Install libc headers and libraries
    if ($LIBC_HEADERS) {
        switch ($ToolchainType) {
            "musl" {
                if (-not (Install-MuslHeaders $Target $TRIPLE $toolchainPath $SYSROOT_DIR $LOG_FILE)) {
                    return $false
                }
            }
            "gcc" {
                if (-not (Install-GlibcHeaders $Target $TRIPLE $toolchainPath $SYSROOT_DIR $LOG_FILE)) {
                    return $false
                }
            }
            "llvm" {
                if (-not (Install-LLVMHeaders $Target $TRIPLE $toolchainPath $SYSROOT_DIR $LOG_FILE)) {
                    return $false
                }
            }
        }
    }

    # Install CRT objects
    if ($CRT_OBJECTS) {
        $crtSrc = "$toolchainPath/lib"
        $crtDst = "$SYSROOT_DIR/usr/lib"
        $crtFiles = @("crt1.o", "crti.o", "crtn.o", "Scrt1.o", "rcrt1.o", "crti.o", "crtn.o")
        foreach ($crt in $crtFiles) {
            $src = "$crtSrc/$crt"
            $dst = "$crtDst/$crt"
            if (Test-Path $src -and -not (Test-Path $dst)) {
                Copy-Item -Path $src -Destination $dst -Force
            }
        }
        Write-Log "CRT objects copied"
    }

    # Generate pkg-config files
    if (-not (Generate-PkgConfigFiles $Target $TRIPLE $SYSROOT_DIR $toolchainPath $LOG_FILE)) {
        return $false
    }

    # Strip libraries if requested
    if ($STRIP) {
        if (-not (Strip-Libraries $SYSROOT_DIR $TRIPLE $toolchainPath $LOG_FILE)) {
            return $false
        }
    }

    # Create sysroot manifest
    $manifest = @{
        target = $Target
        triple = $TRIPLE
        arch = $ARCH
        kernel_arch = $KERNEL_ARCH
        toolchain_type = $ToolchainType
        created = Get-Date -Format "yyyy-MM-ddTHH:mm:ssZ"
        directories = @(
            "usr/include",
            "usr/lib",
            "usr/lib/pkgconfig",
            "usr/share/pkgconfig",
            "lib",
            "lib64"
        )
    }
    $manifestJson = $manifest | ConvertTo-Json -Depth 5
    Set-Content -Path "$SYSROOT_DIR/.sysroot-manifest.json" -Value $manifestJson -Encoding UTF8

    Write-Log "=== Sysroot for $Target generated successfully at $SYSROOT_DIR ==="
    return $true
}

# Main execution
Write-Log "=== Sysroot generation started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "Targets: $($Targets -join ', ')"
Write-Log "Toolchain Type: $ToolchainType"
Write-Log "Kernel Headers: $KERNEL_HEADERS"
Write-Log "Libc Headers: $LIBC_HEADERS"
Write-Log "CRT Objects: $CRT_OBJECTS"
Write-Log "Strip: $STRIP"

$failed = @()
foreach ($target in $Targets) {
    $success = Generate-SysrootForTarget $target
    if (-not $success) {
        $failed += $target
    }
}

if ($failed.Count -gt 0) {
    Write-Log "Sysroot generation failed for targets: $($failed -join ', ')" "ERROR"
    exit 1
} else {
    Write-Log "=== All sysroots generated successfully ==="
    exit 0
}