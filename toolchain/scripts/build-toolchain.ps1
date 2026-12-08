#!/usr/bin/env pwsh
# RustOS Cross-Compilation Toolchain Build Script (PowerShell)
# Builds complete cross-compilation toolchain for multiple architectures
# Usage: ./build-toolchain.ps1 [-Target <target>] [-Stage <stage>] [-Jobs <count>]

param(
    [Parameter(Position=0)]
    [ValidateSet('all', 'x86_64', 'aarch64', 'riscv64', 'ppc64le', 's390x')]
    [string]$Target = 'all',

    [Parameter(Position=1)]
    [string]$Stage = 'all',

    [Parameter()]
    [int]$Jobs = [Environment]::ProcessorCount
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ToolchainRoot = Split-Path -Parent $ScriptDir
$ConfigFile = Join-Path $ToolchainRoot 'config.toml'

# Colors
$Red = [ConsoleColor]::Red
$Green = [ConsoleColor]::Green
$Yellow = [ConsoleColor]::Yellow
$Blue = [ConsoleColor]::Cyan
$Gray = [ConsoleColor]::Gray

function Log-Info { param([string]$Msg) Write-Host "[INFO] $Msg" -ForegroundColor $Blue }
function Log-Success { param([string]$Msg) Write-Host "[SUCCESS] $Msg" -ForegroundColor $Green }
function Log-Warning { param([string]$Msg) Write-Host "[WARNING] $Msg" -ForegroundColor $Yellow }
function Log-Error { param([string]$Msg) Write-Host "[ERROR] $Msg" -ForegroundColor $Red }

# Target configurations
$Targets = @{
    x86_64 = @{
        Triple = 'x86_64-unknown-linux-musl'
        GccTriple = 'x86_64-linux-musl'
        LlvmTriple = 'x86_64-pc-linux-gnu'
        QemuArch = 'x86_64'
        Cpu = 'x86-64'
        Endian = 'little'
    }
    aarch64 = @{
        Triple = 'aarch64-unknown-linux-musl'
        GccTriple = 'aarch64-linux-musl'
        LlvmTriple = 'aarch64-linux-gnu'
        QemuArch = 'aarch64'
        Cpu = 'cortex-a57'
        Endian = 'little'
    }
    riscv64 = @{
        Triple = 'riscv64gc-unknown-linux-musl'
        GccTriple = 'riscv64-linux-musl'
        LlvmTriple = 'riscv64-linux-gnu'
        QemuArch = 'riscv64'
        Cpu = 'generic-rv64'
        Endian = 'little'
    }
    ppc64le = @{
        Triple = 'powerpc64le-unknown-linux-musl'
        GccTriple = 'powerpc64le-linux-musl'
        LlvmTriple = 'powerpc64le-linux-gnu'
        QemuArch = 'ppc64le'
        Cpu = 'power9'
        Endian = 'little'
    }
    s390x = @{
        Triple = 's390x-unknown-linux-musl'
        GccTriple = 's390x-linux-musl'
        LlvmTriple = 's390x-linux-gnu'
        QemuArch = 's390x'
        Cpu = 'z13'
        Endian = 'big'
    }
}

function Setup-Environment {
    $global:BuildDir = Join-Path $ToolchainRoot 'build'
    $global:InstallDir = Join-Path $ToolchainRoot 'install'
    $global:SourceDir = Join-Path $ToolchainRoot 'src'

    New-Item -ItemType Directory -Force -Path $global:BuildDir, $global:InstallDir, $global:SourceDir | Out-Null

    $env:PATH = "$global:InstallDir\bin;$env:PATH"
    $env:PKG_CONFIG_PATH = "$global:InstallDir\lib\pkgconfig;$global:InstallDir\share\pkgconfig"
    $env:PKG_CONFIG_LIBDIR = "$global:InstallDir\lib\pkgconfig;$global:InstallDir\share\pkgconfig"
    $env:PKG_CONFIG_SYSROOT_DIR = $global:InstallDir
}

function Get-TargetConfig {
    param([string]$TargetName)
    if (-not $Targets.ContainsKey($TargetName)) {
        Log-Error "Unknown target: $TargetName"
        exit 1
    }
    return $Targets[$TargetName]
}

# Stage 1: musl-cross-make
function Build-MuslCross {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Building musl-cross-make for $TargetName ($($cfg.Triple))"

    $MuslDir = Join-Path $global:SourceDir 'musl-cross-make'
    $OutputDir = Join-Path $ToolchainRoot 'musl-cross\output' $TargetName

    if (-not (Test-Path $MuslDir)) {
        Log-Info "Cloning musl-cross-make..."
        git clone https://github.com/richfelker/musl-cross-make.git $MuslDir
    }

    Set-Location $MuslDir
    git pull origin master

    $ConfigContent = @"
TARGET = $($cfg.GccTriple)
OUTPUT = $OutputDir
DL_CMD = wget -c -q -O
GCC_VER = 13.2.0
BINUTILS_VER = 2.42
MUSL_VER = 1.2.5
LINUX_VER = 6.6
GMP_VER = 6.3.0
MPFR_VER = 4.2.1
MPC_VER = 1.3.1
ISL_VER = 0.26
COMMON_CONFIG += --disable-nls --disable-multilib
GCC_CONFIG += --enable-languages=c,c++ --disable-libssp --disable-libquadmath --disable-libsanitizer
BINUTILS_CONFIG += --enable-deterministic-archives
"@

    $ConfigFile = "config-$TargetName.mak"
    $ConfigContent | Set-Content -Path $ConfigFile -Encoding UTF8

    Log-Info "Building musl-cross toolchain for $TargetName..."
    & make -j$Jobs -f $ConfigFile install

    Log-Success "musl-cross-make for $TargetName completed"
}

# Stage 2: LLVM/Clang
function Build-LLVM {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Building LLVM/Clang for $TargetName ($($cfg.LlvmTriple))"

    $LlvmDir = Join-Path $global:SourceDir 'llvm-project'
    $BuildDir = Join-Path $global:BuildDir "llvm-$TargetName"
    $InstallDir = Join-Path $global:InstallDir "llvm-$TargetName"

    if (-not (Test-Path $LlvmDir)) {
        Log-Info "Cloning LLVM..."
        git clone --branch release/18.x --depth 1 https://github.com/llvm/llvm-project.git $LlvmDir
    }

    New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
    Set-Location $BuildDir

    $SysrootDir = Join-Path $global:InstallDir "sysroot\$TargetName"
    New-Item -ItemType Directory -Force -Path $SysrootDir | Out-Null

    $CMakeArgs = @(
        "$LlvmDir\llvm"
        "-DCMAKE_INSTALL_PREFIX=$InstallDir"
        "-DCMAKE_BUILD_TYPE=Release"
        "-DLLVM_TARGETS_TO_BUILD=X86;AArch64;RISCV;PowerPC;SystemZ"
        "-DLLVM_ENABLE_PROJECTS=clang;lld;compiler-rt;libcxx;libcxxabi;libunwind;polly"
        "-DLLVM_INCLUDE_TESTS=OFF"
        "-DLLVM_INCLUDE_EXAMPLES=OFF"
        "-DLLVM_INCLUDE_DOCS=OFF"
        "-DLLVM_ENABLE_ASSERTIONS=OFF"
        "-DCLANG_DEFAULT_CXX_STDLIB=libc++"
        "-DCLANG_DEFAULT_RTLIB=compiler-rt"
        "-DCLANG_DEFAULT_UNWINDLIB=libunwind"
        "-DLIBCXX_ENABLE_STATIC=ON"
        "-DLIBCXX_ENABLE_SHARED=OFF"
        "-DLIBCXXABI_ENABLE_STATIC=ON"
        "-DLIBCXXABI_ENABLE_SHARED=OFF"
        "-DLIBUNWIND_ENABLE_STATIC=ON"
        "-DLIBUNWIND_ENABLE_SHARED=OFF"
        "-DCOMPILER_RT_BUILD_SANITIZERS=OFF"
        "-DCOMPILER_RT_BUILD_XRAY=OFF"
        "-DCOMPILER_RT_BUILD_LIBFUZZER=OFF"
        "-DCOMPILER_RT_BUILD_PROFILE=OFF"
        "-DCMAKE_CROSSCOMPILING=ON"
        "-DCMAKE_SYSROOT=$SysrootDir"
        "-DCMAKE_C_COMPILER_TARGET=$($cfg.LlvmTriple)"
        "-DCMAKE_CXX_COMPILER_TARGET=$($cfg.LlvmTriple)"
        "-DCMAKE_ASM_COMPILER_TARGET=$($cfg.LlvmTriple)"
    )

    & cmake @CMakeArgs
    & cmake --build . -j$Jobs --target install

    Log-Success "LLVM/Clang for $TargetName completed"
}

# Stage 3: GCC cross-compilation (simplified for Windows - downloads prebuilt)
function Build-GCC {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Setting up GCC cross-compiler for $TargetName ($($cfg.GccTriple))"

    $GccDir = Join-Path $global:SourceDir 'gcc'
    $BuildDir = Join-Path $global:BuildDir "gcc-$TargetName"
    $InstallDir = Join-Path $global:InstallDir "gcc-$TargetName"

    New-Item -ItemType Directory -Force -Path $BuildDir, $InstallDir | Out-Null

    # On Windows, we'll download prebuilt toolchains instead of building from source
    Log-Warning "GCC cross-compilation from source not fully supported on Windows."
    Log-Info "Consider using WSL2 or Linux for native GCC cross-compilation build."
    Log-Info "For Windows, prebuilt toolchains will be downloaded."

    $ToolchainUrl = "https://musl.cc/$($cfg.GccTriple)-cross.tgz"
    $ToolchainFile = Join-Path $global:SourceDir "$($cfg.GccTriple)-cross.tgz"

    if (-not (Test-Path $ToolchainFile)) {
        Log-Info "Downloading prebuilt toolchain from $ToolchainUrl..."
        try {
            Invoke-WebRequest -Uri $ToolchainUrl -OutFile $ToolchainFile -UseBasicParsing
        }
        catch {
            Log-Warning "Failed to download prebuilt toolchain. You may need to build manually."
            return
        }
    }

    Log-Info "Extracting toolchain..."
    tar -xzf $ToolchainFile -C $global:InstallDir

    $ExtractedDir = Join-Path $global:InstallDir "$($cfg.GccTriple)-cross"
    if (Test-Path $ExtractedDir) {
        Move-Item $ExtractedDir\* $InstallDir -Force
        Remove-Item $ExtractedDir -Force -Recurse
    }

    Log-Success "GCC cross-compiler for $TargetName setup completed"
}

# Stage 4: Rust cross-compilation
function Build-Rust {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Setting up Rust cross-compilation for $TargetName ($($cfg.Triple))"

    # Check for rustup
    if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
        Log-Info "Installing rustup..."
        $InstallScript = Join-Path $env:TEMP 'rustup-init.exe'
        Invoke-WebRequest -Uri 'https://win.rustup.rs/x86_64' -OutFile $InstallScript -UseBasicParsing
        & $InstallScript -y
        $env:PATH += ";$env:USERPROFILE\.cargo\bin"
    }

    # Add target
    Log-Info "Adding Rust target: $($cfg.Triple)"
    rustup target add $cfg.Triple

    # Create cargo config
    $CargoDir = Join-Path $ToolchainRoot 'cargo'
    New-Item -ItemType Directory -Force -Path $CargoDir | Out-Null

    $ConfigContent = @"
[target.$($cfg.Triple)]
linker = `"$($cfg.GccTriple)-gcc`"
ar = `"$($cfg.GccTriple)-ar`"
runner = `"qemu-$($cfg.QemuArch)`"

[build]
target = `"$($cfg.Triple)`"

[target.$($cfg.Triple)]
rustflags = [
    `"-C"`, `"linker=$($cfg.GccTriple)-gcc"`,
    `"-C"`, `"ar=$($cfg.GccTriple)-ar"`,
    `"-L"`, `"$global:InstallDir\sysroot\$TargetName\usr\lib"`,
    `"-L"`, `"$global:InstallDir\sysroot\$TargetName\lib"`,
    `"--sysroot"`, `"$global:InstallDir\sysroot\$TargetName"`
]

[env]
CC_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-gcc`"
CXX_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-g++`"
AR_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-ar`"
RANLIB_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-ranlib`"
"@

    $ConfigFile = Join-Path $CargoDir "config-$TargetName.toml"
    $ConfigContent | Set-Content -Path $ConfigFile -Encoding UTF8

    Log-Success "Rust cross-compilation setup for $TargetName completed"
}

# Stage 5: Sysroot generation
function Build-Sysroot {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Generating sysroot for $TargetName"

    $SysrootDir = Join-Path $global:InstallDir "sysroot\$TargetName"
    New-Item -ItemType Directory -Force -Path @(
        "$SysrootDir\usr\include"
        "$SysrootDir\usr\lib"
        "$SysrootDir\lib"
        "$SysrootDir\usr\share\pkgconfig"
        "$SysrootDir\usr\lib\pkgconfig"
    ) | Out-Null

    # Copy from musl-cross output
    $MuslOutput = Join-Path $ToolchainRoot "musl-cross\output\$TargetName"
    if (Test-Path $MuslOutput) {
        Copy-Item -Path "$MuslOutput\$($cfg.GccTriple)\include\*" -Destination "$SysrootDir\usr\include\" -Recurse -Force -ErrorAction SilentlyContinue
        Copy-Item -Path "$MuslOutput\$($cfg.GccTriple)\lib\*" -Destination "$SysrootDir\usr\lib\" -Recurse -Force -ErrorAction SilentlyContinue
        Copy-Item -Path "$MuslOutput\$($cfg.GccTriple)\lib\*" -Destination "$SysrootDir\lib\" -Recurse -Force -ErrorAction SilentlyContinue
    }

    # Copy from GCC install
    $GccInstall = Join-Path $global:InstallDir "gcc-$TargetName"
    if (Test-Path $GccInstall) {
        Copy-Item -Path "$GccInstall\$($cfg.GccTriple)\include\*" -Destination "$SysrootDir\usr\include\" -Recurse -Force -ErrorAction SilentlyContinue
        Copy-Item -Path "$GccInstall\$($cfg.GccTriple)\lib\*" -Destination "$SysrootDir\usr\lib\" -Recurse -Force -ErrorAction SilentlyContinue
        Copy-Item -Path "$GccInstall\$($cfg.GccTriple)\lib\*" -Destination "$SysrootDir\lib\" -Recurse -Force -ErrorAction SilentlyContinue
    }

    # Copy from LLVM install
    $LlvmInstall = Join-Path $global:InstallDir "llvm-$TargetName"
    if (Test-Path $LlvmInstall) {
        Copy-Item -Path "$LlvmInstall\include\*" -Destination "$SysrootDir\usr\include\" -Recurse -Force -ErrorAction SilentlyContinue
        Copy-Item -Path "$LlvmInstall\lib\*" -Destination "$SysrootDir\usr\lib\" -Recurse -Force -ErrorAction SilentlyContinue
    }

    # Generate pkg-config files
    Generate-PkgConfig $TargetName $SysrootDir

    Log-Success "Sysroot for $TargetName generated at $SysrootDir"
}

function Generate-PkgConfig {
    param([string]$TargetName, [string]$SysrootDir)
    $cfg = Get-TargetConfig $TargetName

    # Create pkg-config wrapper
    $WrapperContent = @"
#!/bin/bash
# pkg-config cross-wrapper for $TargetName
export PKG_CONFIG_LIBDIR="$SysrootDir/usr/lib/pkgconfig:$SysrootDir/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$SysrootDir"
export PKG_CONFIG_PATH=""
exec pkg-config "\$@"
"@

    $WrapperPath = Join-Path $ToolchainRoot "pkgconfig\pkg-config-$TargetName.sh"
    $WrapperContent | Set-Content -Path $WrapperPath -Encoding UTF8

    # Generate basic pkg-config files
    @(
        @('libc', 'C standard library', '-lc'),
        @('libm', 'Math library', '-lm'),
        @('libpthread', 'POSIX threads library', '-lpthread'),
        @('librt', 'Real-time library', '-lrt'),
        @('libdl', 'Dynamic linking library', '-ldl')
    ) | ForEach-Object {
        $Name = $_[0]
        $Desc = $_[1]
        $Libs = $_[2]
        $PcContent = @"
prefix=$SysrootDir/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: $Name
Description: $Desc
Version: 1.2.5
Libs: -L\${libdir} $Libs
Cflags: -I\${includedir}
"@
        $PcPath = Join-Path $SysrootDir "usr\lib\pkgconfig\$Name.pc"
        $PcContent | Set-Content -Path $PcPath -Encoding UTF8
    }
}

# Stage 6: QEMU user-mode emulation
function Build-QEMU {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Setting up QEMU user-mode for $TargetName ($($cfg.QemuArch))"

    $QemuDir = Join-Path $global:SourceDir 'qemu'
    $BuildDir = Join-Path $global:BuildDir "qemu-$TargetName"
    $InstallDir = Join-Path $global:InstallDir "qemu-$TargetName"

    if (-not (Test-Path $QemuDir)) {
        Log-Info "Cloning QEMU..."
        git clone --branch stable-9.0 --depth 1 https://gitlab.com/qemu-project/qemu.git $QemuDir
    }

    New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
    Set-Location $BuildDir

    Log-Warning "QEMU build from source on Windows requires MSYS2/MinGW. Downloading prebuilt instead."

    # Download prebuilt QEMU for Windows
    $QemuUrl = "https://qemu.weilnetz.de/w64/qemu-w64-setup-20240101.exe"
    $QemuInstaller = Join-Path $global:SourceDir "qemu-w64-setup.exe"

    if (-not (Test-Path $QemuInstaller)) {
        try {
            Invoke-WebRequest -Uri $QemuUrl -OutFile $QemuInstaller -UseBasicParsing
        }
        catch {
            Log-Warning "Failed to download QEMU installer. Install manually from https://qemu.weilnetz.de/"
            return
        }
    }

    Log-Info "QEMU installer downloaded. Run manually: $QemuInstaller"
    Log-Info "Or install via: choco install qemu"

    # Create symlinks for easier access
    $BinDir = Join-Path $global:InstallDir 'bin'
    New-Item -ItemType Directory -Force -Path $BinDir | Out-Null

    Log-Success "QEMU setup for $TargetName completed (manual installation required on Windows)"
}

# Stage 7: Cargo cross-config
function Build-CargoConfig {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Generating Cargo cross-config for $TargetName"

    $CargoDir = Join-Path $ToolchainRoot 'cargo'
    New-Item -ItemType Directory -Force -Path $CargoDir | Out-Null

    $ConfigContent = @"
[target.$($cfg.Triple)]
linker = `"$($cfg.GccTriple)-gcc`"
ar = `"$($cfg.GccTriple)-ar`"
runner = `"qemu-$($cfg.QemuArch)`"

[build]
target = `"$($cfg.Triple)`"

[target.$($cfg.Triple)]
rustflags = [
    `"-C"`, `"linker=$($cfg.GccTriple)-gcc"`,
    `"-C"`, `"ar=$($cfg.GccTriple)-ar"`,
    `"-L"`, `"$global:InstallDir\sysroot\$TargetName\usr\lib"`,
    `"-L"`, `"$global:InstallDir\sysroot\$TargetName\lib"`,
    `"--sysroot"`, `"$global:InstallDir\sysroot\$TargetName"`
]

[env]
CC_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-gcc`"
CXX_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-g++`"
AR_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-ar`"
RANLIB_$($cfg.Triple -replace '-', '_') = `"$($cfg.GccTriple)-ranlib`"
"@

    $ConfigFile = Join-Path $CargoDir "config-$TargetName.toml"
    $ConfigContent | Set-Content -Path $ConfigFile -Encoding UTF8

    # Create global cargo config
    $GlobalConfig = @"
# RustOS Cross-Compilation Cargo Configuration
# Include this in your project's .cargo/config.toml or set CARGO_CONFIG

[target.x86_64-unknown-linux-musl]
linker = "x86_64-linux-musl-gcc"
ar = "x86_64-linux-musl-ar"
runner = "qemu-x86_64"

[target.aarch64-unknown-linux-musl]
linker = "aarch64-linux-musl-gcc"
ar = "aarch64-linux-musl-ar"
runner = "qemu-aarch64"

[target.riscv64gc-unknown-linux-musl]
linker = "riscv64-linux-musl-gcc"
ar = "riscv64-linux-musl-ar"
runner = "qemu-riscv64"

[target.powerpc64le-unknown-linux-musl]
linker = "powerpc64le-linux-musl-gcc"
ar = "powerpc64le-linux-musl-ar"
runner = "qemu-ppc64le"

[target.s390x-unknown-linux-musl]
linker = "s390x-linux-musl-gcc"
ar = "s390x-linux-musl-ar"
runner = "qemu-s390x"

[build]
jobs = $Jobs

[net]
git-fetch-with-cli = true

[registry]
crates-io = "sparse+https://index.crates.io/"
"@

    $GlobalConfigFile = Join-Path $CargoDir 'config.toml'
    $GlobalConfig | Set-Content -Path $GlobalConfigFile -Encoding UTF8

    Log-Success "Cargo cross-config for $TargetName generated"
}

# Stage 8: pkg-config cross-wrapper
function Build-PkgConfigWrapper {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Creating pkg-config cross-wrapper for $TargetName"

    $SysrootDir = Join-Path $global:InstallDir "sysroot\$TargetName"
    $WrapperPath = Join-Path $ToolchainRoot "pkgconfig\pkg-config-$TargetName.ps1"

    $WrapperContent = @"
#!/usr/bin/env pwsh
# pkg-config cross-compilation wrapper for $TargetName
# Usage: pkg-config-$TargetName.ps1 [options] <package>...

`$SYSROOT = "$SysrootDir"
`$env:PKG_CONFIG_LIBDIR = "`$SYSROOT\usr\lib\pkgconfig;`$SYSROOT\usr\share\pkgconfig"
`$env:PKG_CONFIG_SYSROOT_DIR = "`$SYSROOT"
`$env:PKG_CONFIG_PATH = ""

# Find the real pkg-config
`$REAL_PKG_CONFIG = `$env:PKG_CONFIG_REAL ?? "pkg-config"
& `$REAL_PKG_CONFIG `@args
"@

    $WrapperContent | Set-Content -Path $WrapperPath -Encoding UTF8

    # Create symlinks for each target
    foreach ($t in @('x86_64', 'aarch64', 'riscv64', 'ppc64le', 's390x')) {
        $LinkPath = Join-Path $ToolchainRoot "pkgconfig\pkg-config-$t.ps1"
        if (-not (Test-Path $LinkPath)) {
            New-Item -ItemType SymbolicLink -Path $LinkPath -Target "pkg-config-$TargetName.ps1" -Force | Out-Null
        }
    }

    Log-Success "pkg-config cross-wrapper for $TargetName created"
}

# Stage 9: CMake cross-toolchain files
function Build-CMakeToolchain {
    param([string]$TargetName)
    $cfg = Get-TargetConfig $TargetName
    Log-Info "Generating CMake toolchain file for $TargetName"

    $CmakeDir = Join-Path $ToolchainRoot 'cmake'
    New-Item -ItemType Directory -Force -Path $CmakeDir | Out-Null

    $SysrootDir = Join-Path $global:InstallDir "sysroot\$TargetName"
    $GccInstall = Join-Path $global:InstallDir "gcc-$TargetName"
    $LlvmInstall = Join-Path $global:InstallDir "llvm-$TargetName"

    # Determine compiler paths
    $Cc = Join-Path $GccInstall "bin\$($cfg.GccTriple)-gcc.exe"
    $Cxx = Join-Path $GccInstall "bin\$($cfg.GccTriple)-g++.exe"
    $Ar = Join-Path $GccInstall "bin\$($cfg.GccTriple)-ar.exe"
    $Ranlib = Join-Path $GccInstall "bin\$($cfg.GccTriple)-ranlib.exe"
    $Strip = Join-Path $GccInstall "bin\$($cfg.GccTriple)-strip.exe"
    $Objcopy = Join-Path $GccInstall "bin\$($cfg.GccTriple)-objcopy.exe"
    $Objdump = Join-Path $GccInstall "bin\$($cfg.GccTriple)-objdump.exe"
    $As = Join-Path $GccInstall "bin\$($cfg.GccTriple)-as.exe"

    # Fallback to LLVM if GCC not available
    if (-not (Test-Path $Cc)) {
        $Cc = "`"$($LlvmInstall)\bin\clang.exe`" --target=$($cfg.LlvmTriple) --sysroot=$SysrootDir"
        $Cxx = "`"$($LlvmInstall)\bin\clang++.exe`" --target=$($cfg.LlvmTriple) --sysroot=$SysrootDir"
        $Ar = "`"$($LlvmInstall)\bin\llvm-ar.exe`""
        $Ranlib = "`"$($LlvmInstall)\bin\llvm-ranlib.exe`""
        $Strip = "`"$($LlvmInstall)\bin\llvm-strip.exe`""
        $Objcopy = "`"$($LlvmInstall)\bin\llvm-objcopy.exe`""
        $Objdump = "`"$($LlvmInstall)\bin\llvm-objdump.exe`""
        $As = "`"$($LlvmInstall)\bin\clang.exe`" --target=$($cfg.LlvmTriple) --sysroot=$SysrootDir"
    }

    $ToolchainContent = @"
# CMake Toolchain for $TargetName ($($cfg.Triple))
# Usage: cmake -DCMAKE_TOOLCHAIN_FILE=$CmakeDir\toolchain-$TargetName.cmake ..

set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR $TargetName)

# Compiler configuration
set(CMAKE_C_COMPILER $Cc)
set(CMAKE_CXX_COMPILER $Cxx)
set(CMAKE_ASM_COMPILER $As)
set(CMAKE_AR $Ar)
set(CMAKE_RANLIB $Ranlib)
set(CMAKE_STRIP $Strip)
set(CMAKE_OBJCOPY $Objcopy)
set(CMAKE_OBJDUMP $Objdump)

# Sysroot configuration
set(CMAKE_SYSROOT $SysrootDir)
set(CMAKE_FIND_ROOT_PATH $SysrootDir)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)

# Compiler flags
set(CMAKE_C_FLAGS "\${CMAKE_C_FLAGS} --sysroot=$SysrootDir" CACHE STRING "" FORCE)
set(CMAKE_CXX_FLAGS "\${CMAKE_CXX_FLAGS} --sysroot=$SysrootDir" CACHE STRING "" FORCE)
set(CMAKE_ASM_FLAGS "\${CMAKE_ASM_FLAGS} --sysroot=$SysrootDir" CACHE STRING "" FORCE)

# Linker flags
set(CMAKE_EXE_LINKER_FLAGS "\${CMAKE_EXE_LINKER_FLAGS} --sysroot=$SysrootDir" CACHE STRING "" FORCE)
set(CMAKE_SHARED_LINKER_FLAGS "\${CMAKE_SHARED_LINKER_FLAGS} --sysroot=$SysrootDir" CACHE STRING "" FORCE)
set(CMAKE_MODULE_LINKER_FLAGS "\${CMAKE_MODULE_LINKER_FLAGS} --sysroot=$SysrootDir" CACHE STRING "" FORCE)

# Target triple
set(CMAKE_C_COMPILER_TARGET $($cfg.LlvmTriple))
set(CMAKE_CXX_COMPILER_TARGET $($cfg.LlvmTriple))
set(CMAKE_ASM_COMPILER_TARGET $($cfg.LlvmTriple))

# pkg-config
set(PKG_CONFIG_EXECUTABLE $ToolchainRoot\pkgconfig\pkg-config-$TargetName.ps1)
set(ENV{PKG_CONFIG_LIBDIR} "$SysrootDir\usr\lib\pkgconfig;$SysrootDir\usr\share\pkgconfig")
set(ENV{PKG_CONFIG_SYSROOT_DIR} "$SysrootDir")

# Prevent CMake from trying to run target binaries
set(CMAKE_TRY_COMPILE_TARGET_TYPE STATIC_LIBRARY)

# Qt5/Qt6 cross-compilation support
set(QT_HOST_PATH $global:InstallDir\qt-host)

# Python cross-compilation support
set(PYTHON_EXECUTABLE $global:InstallDir\bin\python3.exe)

# Disable testing for cross-compilation
set(BUILD_TESTING OFF CACHE BOOL "" FORCE)
"@

    $ToolchainFile = Join-Path $CmakeDir "toolchain-$TargetName.cmake"
    $ToolchainContent | Set-Content -Path $ToolchainFile -Encoding UTF8

    Log-Success "CMake toolchain for $TargetName generated at $ToolchainFile"
}

# Stage 10: CI integration
function Build-CI {
    Log-Info "Generating CI configuration for multi-arch builds"

    $CiDir = Join-Path $ToolchainRoot 'ci'
    New-Item -ItemType Directory -Force -Path $CiDir | Out-Null

    # GitHub Actions workflow
    $GhWorkflow = @"
name: RustOS Cross-Compilation Toolchain Build

on:
  push:
    branches: [main, develop]
  pull_request:
    branches: [main, develop]
  workflow_dispatch:
    inputs:
      target:
        description: 'Target architecture'
        required: false
        default: 'all'
        type: choice
        options:
          - all
          - x86_64
          - aarch64
          - riscv64
          - ppc64le
          - s390x
      stage:
        description: 'Build stage'
        required: false
        default: 'all'
        type: choice
        options:
          - all
          - musl
          - llvm
          - gcc
          - rust
          - sysroot
          - qemu
          - cargo
          - pkgconfig
          - cmake

jobs:
  build:
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64
            docker_image: ubuntu:22.04
          - target: aarch64
            docker_image: ubuntu:22.04
          - target: riscv64
            docker_image: ubuntu:22.04
          - target: ppc64le
            docker_image: ubuntu:22.04
          - target: s390x
            docker_image: ubuntu:22.04
    container:
      image: \${{ matrix.docker_image }}
    steps:
      - name: Install dependencies
        run: |
          apt-get update && apt-get install -y \
            build-essential \
            git \
            wget \
            curl \
            python3 \
            cmake \
            ninja-build \
            pkg-config \
            libssl-dev \
            zlib1g-dev \
            libgmp-dev \
            libmpfr-dev \
            libmpc-dev \
            libisl-dev \
            texinfo \
            bison \
            flex \
            gperf \
            qemu-user-static \
            binfmt-support

      - name: Checkout toolchain
        uses: actions/checkout@v4
        with:
          path: rustos-toolchain

      - name: Build toolchain
        working-directory: rustos-toolchain
        run: |
          chmod +x scripts/build-toolchain.sh
          ./scripts/build-toolchain.sh \${{ matrix.target }} \${{ github.event.inputs.stage || 'all' }}

      - name: Upload artifacts
        uses: actions/upload-artifact@v4
        with:
          name: toolchain-\${{ matrix.target }}
          path: |
            install/
            cargo/config.toml
            cmake/toolchain-\${{ matrix.target }}.cmake
          retention-days: 7

  test:
    needs: build
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64
            runner: qemu-x86_64
          - target: aarch64
            runner: qemu-aarch64
          - target: riscv64
            runner: qemu-riscv64
          - target: ppc64le
            runner: qemu-ppc64le
          - target: s390x
            runner: qemu-s390x
    steps:
      - name: Download artifacts
        uses: actions/download-artifact@v4
        with:
          name: toolchain-\${{ matrix.target }}
          path: toolchain

      - name: Test cross-compilation
        run: |
          export PATH="\$PWD/toolchain/install/bin:\$PATH"
          export CARGO_CONFIG="\$PWD/toolchain/cargo/config.toml"
          
          # Test C compilation
          echo 'int main() { return 0; }' > test.c
          \${{ matrix.target }}-linux-musl-gcc -o test test.c
          \${{ matrix.runner }} ./test
          
          # Test C++ compilation
          echo 'int main() { return 0; }' > test.cpp
          \${{ matrix.target }}-linux-musl-g++ -o test test.cpp
          \${{ matrix.runner }} ./test

      - name: Test Rust cross-compilation
        run: |
          export PATH="\$PWD/toolchain/install/bin:\$PATH"
          rustup target add \${{ matrix.target }}-unknown-linux-musl
          cargo build --target \${{ matrix.target }}-unknown-linux-musl --manifest-path test-rust/Cargo.toml

  release:
    needs: [build, test]
    if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/')
    runs-on: ubuntu-latest
    steps:
      - name: Download all artifacts
        uses: actions/download-artifact@v4
        with:
          path: artifacts

      - name: Create release package
        run: |
          cd artifacts
          tar -czf rustos-toolchain-\${{ github.ref_name }}.tar.gz *
          
      - name: Upload release
        uses: softprops/action-gh-release@v2
        with:
          files: artifacts/rustos-toolchain-\${{ github.ref_name }}.tar.gz
"@

    $GhWorkflow | Set-Content -Path (Join-Path $CiDir 'build-multiarch.yml') -Encoding UTF8

    # Docker Compose for local CI
    $DockerCompose = @"
version: '3.8'

services:
  build-x86_64:
    image: ubuntu:22.04
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh x86_64 all

  build-aarch64:
    image: ubuntu:22.04
    platform: linux/arm64
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh aarch64 all

  build-riscv64:
    image: ubuntu:22.04
    platform: linux/riscv64
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh riscv64 all

  build-ppc64le:
    image: ubuntu:22.04
    platform: linux/ppc64le
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh ppc64le all

  build-s390x:
    image: ubuntu:22.04
    platform: linux/s390x
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh s390x all
"@

    $DockerCompose | Set-Content -Path (Join-Path $CiDir 'docker-compose.yml') -Encoding UTF8

    # GitLab CI
    $GitlabCi = @"
stages:
  - build
  - test
  - package
  - deploy

variables:
  TOOLCHAIN_ROOT: "\$CI_PROJECT_DIR/rustos/toolchain"
  JOBS: "4"

build:x86_64:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh x86_64 all
  artifacts:
    paths:
      - \$TOOLCHAIN_ROOT/install/
      - \$TOOLCHAIN_ROOT/cargo/config.toml
      - \$TOOLCHAIN_ROOT/cmake/toolchain-x86_64.cmake
    expire_in: 1 week

build:aarch64:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh aarch64 all
  artifacts:
    paths:
      - \$TOOLCHAIN_ROOT/install/
      - \$TOOLCHAIN_ROOT/cargo/config.toml
      - \$TOOLCHAIN_ROOT/cmake/toolchain-aarch64.cmake
    expire_in: 1 week

build:riscv64:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh riscv64 all
  artifacts:
    paths:
      - \$TOOLCHAIN_ROOT/install/
      - \$TOOLCHAIN_ROOT/cargo/config.toml
      - \$TOOLCHAIN_ROOT/cmake/toolchain-riscv64.cmake
    expire_in: 1 week

build:ppc64le:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh ppc64le all
  artifacts:
    paths:
      - \$TOOLCHAIN_ROOT/install/
      - \$TOOLCHAIN_ROOT/cargo/config.toml
      - \$TOOLCHAIN_ROOT/cmake/toolchain-ppc64le.cmake
    expire_in: 1 week

build:s390x:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - \$TOOLCHAIN_ROOT/scripts/build-toolchain.sh s390x all
  artifacts:
    paths:
      - \$TOOLCHAIN_ROOT/install/
      - \$TOOLCHAIN_ROOT/cargo/config.toml
      - \$TOOLCHAIN_ROOT/cmake/toolchain-s390x.cmake
    expire_in: 1 week

test:cross:
  stage: test
  needs:
    - build:x86_64
    - build:aarch64
    - build:riscv64
    - build:ppc64le
    - build:s390x
  image: ubuntu:22.04
  script:
    - for target in x86_64 aarch64 riscv64 ppc64le s390x; do
        export PATH="\$TOOLCHAIN_ROOT/install/bin:\$PATH"
        echo 'int main() { return 0; }' > test.c
        \${target}-linux-musl-gcc -o test test.c
        qemu-\${target} ./test
      done
  artifacts:
    reports:
      junit: test-results.xml

package:
  stage: package
  needs: [test:cross]
  image: ubuntu:22.04
  script:
    - cd \$TOOLCHAIN_ROOT
    - tar -czf rustos-toolchain-\${CI_COMMIT_TAG:-\${CI_COMMIT_SHORT_SHA}}.tar.gz install/ cargo/ cmake/ pkgconfig/
  artifacts:
    paths:
      - \$TOOLCHAIN_ROOT/rustos-toolchain-*.tar.gz
    expire_in: 1 month

deploy:
  stage: deploy
  needs: [package]
  image: alpine:latest
  script:
    - apk add --no-cache curl
    - curl -X POST -H "Authorization: Bearer \$DEPLOY_TOKEN" -F "file=@\$TOOLCHAIN_ROOT/rustos-toolchain-\${CI_COMMIT_TAG:-\${CI_COMMIT_SHORT_SHA}}.tar.gz" \$DEPLOY_URL
  only:
    - tags
"@

    $GitlabCi | Set-Content -Path (Join-Path $CiDir '.gitlab-ci.yml') -Encoding UTF8

    Log-Success "CI configuration generated"
}

# Main build function
function Build-All {
    $TargetsList = @()
    if ($Target -eq 'all') {
        $TargetsList = @('x86_64', 'aarch64', 'riscv64', 'ppc64le', 's390x')
    } else {
        $TargetsList = @($Target)
    }

    $StagesList = @()
    if ($Stage -eq 'all') {
        $StagesList = @('musl', 'llvm', 'gcc', 'rust', 'sysroot', 'qemu', 'cargo', 'pkgconfig', 'cmake', 'ci')
    } else {
        $StagesList = $Stage -split ','
    }

    Setup-Environment

    foreach ($T in $TargetsList) {
        Log-Info "=== Building for target: $T ==="

        foreach ($S in $StagesList) {
            switch ($S) {
                'musl' { Build-MuslCross $T }
                'llvm' { Build-LLVM $T }
                'gcc' { Build-GCC $T }
                'rust' { Build-Rust $T }
                'sysroot' { Build-Sysroot $T }
                'qemu' { Build-QEMU $T }
                'cargo' { Build-CargoConfig $T }
                'pkgconfig' { Build-PkgConfigWrapper $T }
                'cmake' { Build-CMakeToolchain $T }
                'ci' { Build-CI }
                default { Log-Warning "Unknown stage: $S" }
            }
        }

        Log-Success "=== Target $T completed ==="
    }

    Log-Success "All builds completed successfully!"
}

# Handle help
if ($Target -eq 'help' -or $Stage -eq 'help') {
    @"
Usage: $MyInvocation.MyCommand.Name [-Target <target>] [-Stage <stage>] [-Jobs <count>]

TARGET:
  all          - Build for all targets (default)
  x86_64       - Build for x86_64
  aarch64      - Build for aarch64
  riscv64      - Build for riscv64
  ppc64le      - Build for ppc64le
  s390x        - Build for s390x

STAGE:
  all          - Build all stages (default)
  musl         - musl-cross-make only
  llvm         - LLVM/Clang only
  gcc          - GCC cross-compiler only
  rust         - Rust cross-compilation setup only
  sysroot      - Sysroot generation only
  qemu         - QEMU user-mode only
  cargo        - Cargo cross-config only
  pkgconfig    - pkg-config wrapper only
  cmake        - CMake toolchain files only
  ci           - CI configuration only

Examples:
  .\build-toolchain.ps1                           # Build everything for all targets
  .\build-toolchain.ps1 -Target x86_64            # Build everything for x86_64
  .\build-toolchain.ps1 -Target aarch64 -Stage gcc,llvm  # Build GCC and LLVM for aarch64
  .\build-toolchain.ps1 -Target all -Stage musl,gcc,sysroot  # Build musl, GCC, and sysroot for all targets
"@
    exit 0
}

Build-All