<#
.SYNOPSIS
    Verify RustOS cross-compilation toolchain installation
.DESCRIPTION
    This script runs comprehensive tests to verify all toolchain components are working correctly.
.NOTES
    Run from: H:\rustos\toolchain\scripts
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [switch]$Verbose,

    [Parameter(Mandatory=$false)]
    [switch]$Quick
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
$PREFIX = $globalConfig["prefix"] ?? "H:/rustos/toolchain"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $prefix = switch ($Level) {
        "ERROR" { "[ERROR] " }
        "WARN"  { "[WARN]  " }
        "PASS"  { "[PASS]  " }
        "FAIL"  { "[FAIL]  " }
        "INFO"  { "[INFO]  " }
        default { "[$Level] " }
    }
    Write-Host "$prefix$Message"
}

function Write-Section {
    param([string]$Title)
    Write-Host ""
    Write-Host "============================================"
    Write-Host "  $Title"
    Write-Host "============================================"
}

function Test-PathExists {
    param([string]$Path, [string]$Description)
    if (Test-Path $Path) {
        Write-Log "$Description: $Path" "PASS"
        return $true
    } else {
        Write-Log "$Description NOT FOUND: $Path" "FAIL"
        return $false
    }
}

function Test-Command {
    param([string]$Command, [string]$Description, [string[]]$Args = @())
    try {
        $result = & $Command $Args 2>&1
        if ($LASTEXITCODE -eq 0) {
            Write-Log "$Description: OK" "PASS"
            if ($Verbose) { Write-Host "  Output: $($result[0])" }
            return $true
        } else {
            Write-Log "$Description: FAILED (exit code $LASTEXITCODE)" "FAIL"
            if ($Verbose) { Write-Host "  Error: $result" }
            return $false
        }
    } catch {
        Write-Log "$Description: EXCEPTION - $($_.Exception.Message)" "FAIL"
        return $false
    }
}

$passed = 0
$failed = 0
$warnings = 0

function Record-Result {
    param([bool]$Success, [string]$Level = "")
    if ($Success) { $script:passed++ } else { $script:failed++ }
    if ($Level -eq "WARN") { $script:warnings++ }
}

# =============================================================================
# Main Verification
# =============================================================================
Write-Section "RustOS Toolchain Verification"
Write-Host "Toolchain root: $PREFIX"
Write-Host "Targets to verify: $($Targets -join ', ')"
Write-Host "Quick mode: $Quick"

# 1. Directory Structure
Write-Section "1. Directory Structure"
$dirs = @(
    "$PREFIX\toolchains",
    "$PREFIX\sysroots",
    "$PREFIX\cmake",
    "$PREFIX\cargo",
    "$PREFIX\pkg-config",
    "$PREFIX\toolchains\qemu",
    "$PREFIX\toolchains\qemu\wrappers"
)
foreach ($dir in $dirs) {
    Record-Result (Test-PathExists $dir "Directory")
}

# 2. Configuration Files
Write-Section "2. Configuration Files"
$configFiles = @(
    "$PREFIX\config\targets.toml",
    "$PREFIX\cargo\config.toml"
)
foreach ($file in $configFiles) {
    Record-Result (Test-PathExists $file "Config file")
}

# 3. Target Toolchains
Write-Section "3. Target Toolchains"
foreach ($target in $Targets) {
    $targetConfig = $config["target.$target"]
    $triple = $targetConfig["triple"]
    $toolchainDir = "$PREFIX\toolchains\$triple"
    $sysrootDir = "$PREFIX\sysroots\$triple"

    Write-Host ""
    Write-Host "--- $target ($triple) ---"

    # Toolchain directory
    Record-Result (Test-PathExists $toolchainDir "Toolchain directory")

    # Essential binaries
    $binaries = @("gcc", "g++", "ar", "as", "ld", "nm", "objcopy", "objdump", "ranlib", "readelf", "strip", "addr2line")
    foreach ($bin in $binaries) {
        $binPath = "$toolchainDir\bin\${triple}-$bin"
        Record-Result (Test-PathExists $binPath "$bin binary")
    }

    # Test compiler version
    $gccPath = "$toolchainDir\bin\${triple}-gcc"
    if (Test-Path $gccPath) {
        Record-Result (Test-Command $gccPath "GCC version check" @("--version"))
    }

    # Sysroot directory
    Record-Result (Test-PathExists $sysrootDir "Sysroot directory")

    # Sysroot structure
    $sysrootDirs = @("usr/include", "usr/lib", "usr/lib/pkgconfig", "lib")
    foreach ($dir in $sysrootDirs) {
        Record-Result (Test-PathExists "$sysrootDir\$dir" "Sysroot $dir")
    }

    # Key headers
    $headers = @("stdio.h", "stdlib.h", "string.h", "pthread.h", "unistd.h", "fcntl.h", "sys/types.h", "sys/stat.h")
    foreach ($header in $headers) {
        Record-Result (Test-PathExists "$sysrootDir\usr\include\$header" "Header $header")
    }

    # Key libraries
    $libs = @("libc.a", "libm.a", "libpthread.a", "libdl.a", "librt.a", "libgcc.a", "libstdc++.a")
    foreach ($lib in $libs) {
        Record-Result (Test-PathExists "$sysrootDir\usr\lib\$lib" "Library $lib")
    }

    # CRT objects
    $crtFiles = @("crt1.o", "crti.o", "crtn.o")
    foreach ($crt in $crtFiles) {
        Record-Result (Test-PathExists "$sysrootDir\usr\lib\$crt" "CRT $crt")
    }

    # pkg-config files
    $pcFiles = @("libc.pc", "libm.pc", "libpthread.pc", "libdl.pc", "librt.pc", "libgcc.pc", "libstdc++.pc")
    foreach ($pc in $pcFiles) {
        Record-Result (Test-PathExists "$sysrootDir\usr\lib\pkgconfig\$pc" "pkg-config $pc")
    }
}

# 4. LLVM/Clang
Write-Section "4. LLVM/Clang"
$llvmDir = "$PREFIX\toolchains\llvm"
Record-Result (Test-PathExists $llvmDir "LLVM directory")

$llvmBinaries = @("clang", "clang++", "lld", "llvm-ar", "llvm-ranlib", "llvm-strip", "llvm-objcopy", "llvm-objdump", "llvm-readelf", "llvm-nm", "llvm-as", "llvm-link", "llvm-dis")
foreach ($bin in $llvmBinaries) {
    Record-Result (Test-PathExists "$llvmDir\bin\$bin" "LLVM $bin")
}

if (Test-Path "$llvmDir\bin\clang") {
    Record-Result (Test-Command "$llvmDir\bin\clang" "Clang version" @("--version"))
}

# 5. Rust
Write-Section "5. Rust Cross-Compilation"
$cargoHome = "$PREFIX\cargo"
$rustupHome = "$PREFIX\rustup"
Record-Result (Test-PathExists "$cargoHome\bin\rustup.exe" "rustup")
Record-Result (Test-PathExists "$cargoHome\bin\cargo.exe" "cargo")
Record-Result (Test-PathExists "$cargoHome\bin\rustc.exe" "rustc")

if (Test-Path "$cargoHome\bin\rustup.exe") {
    $env:RUSTUP_HOME = $rustupHome
    $env:CARGO_HOME = $cargoHome
    $env:PATH += ";$cargoHome\bin"

    Record-Result (Test-Command "$cargoHome\bin\rustup.exe" "rustup targets" @("target", "list", "--installed"))

    foreach ($target in $Targets) {
        $targetConfig = $config["target.$target"]
        $rustTarget = $targetConfig["rust_target"]
        Record-Result (Test-Command "$cargoHome\bin\rustup.exe" "Rust target $rustTarget" @("target", "add", $rustTarget))
    }
}

# 6. Cargo Config
Write-Section "6. Cargo Configuration"
$cargoConfig = "$PREFIX\cargo\config.toml"
if (Test-Path $cargoConfig) {
    $content = Get-Content $cargoConfig -Raw
    foreach ($target in $Targets) {
        $targetConfig = $config["target.$target"]
        $rustTarget = $targetConfig["rust_target"]
        $triple = $targetConfig["triple"]

        $hasTarget = $content -match "\[target\.$rustTarget\]"
        Record-Result $hasTarget "Cargo config for $rustTarget"

        if ($hasTarget) {
            $hasLinker = $content -match "linker\s*=\s*\"$PREFIX\\\\toolchains\\\\$triple\\\\bin\\\${triple}-gcc\""
            Record-Result $hasLinker "  Linker configured"

            $hasRunner = $content -match "runner\s*=\s*\".*qemu.*\""
            Record-Result $hasRunner "  Runner configured"
        }
    }
}

# 7. Target Specs
Write-Section "7. Rust Target Specifications"
$targetSpecDir = "$PREFIX\cargo\targets"
foreach ($target in $Targets) {
    $targetConfig = $config["target.$target"]
    $rustTarget = $targetConfig["rust_target"]
    $specFile = "$targetSpecDir\$rustTarget.json"
    Record-Result (Test-PathExists $specFile "Target spec $rustTarget")
}

# 8. QEMU
Write-Section "8. QEMU Emulation"
$qemuDir = "$PREFIX\toolchains\qemu"
Record-Result (Test-PathExists $qemuDir "QEMU directory")

foreach ($target in $Targets) {
    $targetConfig = $config["target.$target"]
    $qemuArch = $targetConfig["qemu_arch"]

    $userBin = "$qemuDir\bin\qemu-$qemuArch"
    $systemBin = "$qemuDir\bin\qemu-system-$qemuArch"
    $wrapper = "$qemuDir\wrappers\qemu-$qemuArch-user"

    Record-Result (Test-PathExists $userBin "QEMU user $qemuArch")
    Record-Result (Test-PathExists $wrapper "QEMU wrapper $qemuArch")

    if (Test-Path $userBin) {
        Record-Result (Test-Command $userBin "QEMU $qemuArch version" @("--version"))
    }
}

# 9. CMake Toolchains
Write-Section "9. CMake Toolchain Files"
foreach ($target in $Targets) {
    $targetConfig = $config["target.$target"]
    $triple = $targetConfig["triple"]
    $toolchainFile = "$PREFIX\cmake\$triple.cmake"
    Record-Result (Test-PathExists $toolchainFile "CMake toolchain $triple")
}

$commonFiles = @("common.cmake", "host.cmake")
foreach ($file in $commonFiles) {
    Record-Result (Test-PathExists "$PREFIX\cmake\$file" "CMake $file")
}

$modulesDir = "$PREFIX\cmake\modules"
Record-Result (Test-PathExists $modulesDir "CMake modules directory")
if (Test-Path $modulesDir) {
    foreach ($module in @("FindMusl.cmake", "FindLibcxx.cmake")) {
        Record-Result (Test-PathExists "$modulesDir\$module" "CMake module $module")
    }
}

# 10. pkg-config Wrapper
Write-Section "10. pkg-config Wrapper"
$pkgConfigWrapper = "$PREFIX\pkg-config\cross-pkg-config.ps1"
Record-Result (Test-PathExists $pkgConfigWrapper "pkg-config wrapper")

# 11. Functional Tests (if not quick mode)
if (-not $Quick) {
    Write-Section "11. Functional Compilation Tests"

    foreach ($target in $Targets) {
        $targetConfig = $config["target.$target"]
        $triple = $targetConfig["triple"]
        $rustTarget = $targetConfig["rust_target"]
        $qemuArch = $targetConfig["qemu_arch"]

        $cc = "$PREFIX\toolchains\$triple\bin\${triple}-gcc"
        $cxx = "$PREFIX\toolchains\$triple\bin\${triple}-g++"
        $qemu = "$PREFIX\toolchains\qemu\wrappers\qemu-$qemuArch-user"

        if (-not (Test-Path $cc) -or -not (Test-Path $qemu)) {
            Write-Log "Skipping functional tests for $target (toolchain or QEMU missing)" "WARN"
            $warnings++
            continue
        }

        Write-Host ""
        Write-Host "--- Testing $target ---"

        # C test
        $cCode = @"
#include <stdio.h>
#include <pthread.h>
void* t(void* a) { printf("Thread on %s\n", (char*)a); return NULL; }
int main() { printf("C test OK\n"); pthread_t t1; pthread_create(&t1,NULL,t,"test"); pthread_join(t1,NULL); return 0; }
"@
        Set-Content -Path "/tmp/verify_c_$target.c" -Value $cCode -Encoding UTF8

        $compileResult = & $cc -static -o "/tmp/verify_c_$target" "/tmp/verify_c_$target.c" -lpthread 2>&1
        if ($LASTEXITCODE -eq 0) {
            Record-Result $true "C compile"
            $runResult = & $qemu "/tmp/verify_c_$target" 2>&1
            Record-Result ($LASTEXITCODE -eq 0) "C run"
        } else {
            Record-Result $false "C compile"
            if ($Verbose) { Write-Host "  Error: $compileResult" }
        }

        # C++ test
        $cppCode = @"
#include <iostream>
#include <thread>
#include <vector>
int main() { std::cout << "C++ test OK\n"; std::vector<std::thread> ts; for(int i=0;i<2;++i) ts.emplace_back([i]{std::cout << "Thread " << i << "\n";}); for(auto& t:ts) t.join(); return 0; }
"@
        Set-Content -Path "/tmp/verify_cpp_$target.cpp" -Value $cppCode -Encoding UTF8

        $compileResult = & $cxx -static -o "/tmp/verify_cpp_$target" "/tmp/verify_cpp_$target.cpp" -lpthread -lstdc++ 2>&1
        if ($LASTEXITCODE -eq 0) {
            Record-Result $true "C++ compile"
            $runResult = & $qemu "/tmp/verify_cpp_$target" 2>&1
            Record-Result ($LASTEXITCODE -eq 0) "C++ run"
        } else {
            Record-Result $false "C++ compile"
            if ($Verbose) { Write-Host "  Error: $compileResult" }
        }

        # Rust test
        $cargoExe = "$PREFIX\cargo\bin\cargo.exe"
        if (Test-Path $cargoExe) {
            $testDir = "/tmp/verify_rust_$target"
            if (Test-Path $testDir) { Remove-Item -Recurse -Force $testDir }
            New-Item -ItemType Directory -Force -Path "$testDir/src" | Out-Null

            $rustCode = @"
use std::thread;
fn main() { println!("Rust test OK"); let hs: Vec<_> = (0..2).map(|i| thread::spawn(move || println!("Thread {}", i))).collect(); for h in hs { h.join().unwrap(); } }
"@
            Set-Content -Path "$testDir/src/main.rs" -Value $rustCode -Encoding UTF8

            $cargoConfig = @"
[target.$rustTarget]
linker = "$cc"
runner = "$qemu"
rustflags = ["-C", "target-feature=+crt-static", "-C", "link-arg=-static"]
"@
            New-Item -ItemType Directory -Force -Path "$testDir/.cargo" | Out-Null
            Set-Content -Path "$testDir/.cargo/config.toml" -Value $cargoConfig -Encoding UTF8

            $env:CARGO_HOME = "$PREFIX\cargo"
            $env:RUSTUP_HOME = "$PREFIX\rustup"

            Push-Location $testDir
            $buildResult = & $cargoExe build --target $rustTarget --release 2>&1
            if ($LASTEXITCODE -eq 0) {
                Record-Result $true "Rust compile"
                $binary = "$testDir/target/$rustTarget/release/verify_rust_$target"
                if (Test-Path $binary) {
                    $runResult = & $qemu $binary 2>&1
                    Record-Result ($LASTEXITCODE -eq 0) "Rust run"
                } else {
                    Record-Result $false "Rust run (binary not found)"
                }
            } else {
                Record-Result $false "Rust compile"
                if ($Verbose) { Write-Host "  Error: $buildResult" }
            }
            Pop-Location
        }
    }
}

# 12. CMake Test
if (-not $Quick) {
    Write-Section "12. CMake Cross-Compilation Test"

    foreach ($target in $Targets) {
        $targetConfig = $config["target.$target"]
        $triple = $targetConfig["triple"]
        $toolchainFile = "$PREFIX\cmake\$triple.cmake"

        if (-not (Test-Path $toolchainFile)) {
            Write-Log "Skipping CMake test for $target (toolchain file missing)" "WARN"
            $warnings++
            continue
        }

        $buildDir = "/tmp/cmake_test_$target"
        if (Test-Path $buildDir) { Remove-Item -Recurse -Force $buildDir }

        $configResult = & cmake -DCMAKE_TOOLCHAIN_FILE=$toolchainFile -DCMAKE_BUILD_TYPE=Release -B $buildDir "$PREFIX\cmake\examples" 2>&1
        Record-Result ($LASTEXITCODE -eq 0) "CMake configure $target"

        if ($LASTEXITCODE -eq 0) {
            $buildResult = & cmake --build $buildDir --config Release 2>&1
            Record-Result ($LASTEXITCODE -eq 0) "CMake build $target"
        }
    }
}

# Summary
Write-Section "Verification Summary"
Write-Host "Passed:  $passed" -ForegroundColor Green
Write-Host "Failed:  $failed" -ForegroundColor Red
Write-Host "Warnings: $warnings" -ForegroundColor Yellow
Write-Host "Total:   $($passed + $failed + $warnings)"

if ($failed -gt 0) {
    Write-Host ""
    Write-Host "VERIFICATION FAILED" -ForegroundColor Red
    exit 1
} else {
    Write-Host ""
    Write-Host "VERIFICATION PASSED" -ForegroundColor Green
    exit 0
}