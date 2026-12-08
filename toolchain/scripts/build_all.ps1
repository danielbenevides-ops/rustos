<#
.SYNOPSIS
    Master build script for complete RustOS cross-compilation toolchain
.DESCRIPTION
    This script orchestrates the complete build of all toolchain components:
    1. musl-cross-make (or GCC)
    2. LLVM/Clang
    3. Rust cross-compilation targets
    4. Sysroot generation
    5. QEMU user-mode emulation
    6. CMake toolchain files
    7. pkg-config wrapper
    8. Verification tests
.NOTES
    Run from: H:\rustos\toolchain\scripts
    This is a very long-running script (several hours).
#>

param(
    [Parameter(Mandatory=$false)]
    [string]$ConfigFile = "H:\rustos\toolchain\config\targets.toml",

    [Parameter(Mandatory=$false)]
    [string[]]$Targets = @("x86_64", "aarch64", "riscv64", "ppc64le", "s390x"),

    [Parameter(Mandatory=$false)]
    [string]$ToolchainType = "musl",  # musl, gcc, llvm

    [Parameter(Mandatory=$false)]
    [int]$Jobs = 0,

    [Parameter(Mandatory=$false)]
    [switch]$Clean,

    [Parameter(Mandatory=$false)]
    [switch]$SkipExisting,

    [Parameter(Mandatory=$false)]
    [switch]$Verbose,

    [Parameter(Mandatory=$false)]
    [switch]$SkipMusl,

    [Parameter(Mandatory=$false)]
    [switch]$SkipLLVM,

    [Parameter(Mandatory=$false)]
    [switch]$SkipRust,

    [Parameter(Mandatory=$false)]
    [switch]$SkipSysroot,

    [Parameter(Mandatory=$false)]
    [switch]$SkipQEMU,

    [Parameter(Mandatory=$false)]
    [switch]$SkipCMake,

    [Parameter(Mandatory=$false)]
    [switch]$SkipTests,

    [Parameter(Mandatory=$false)]
    [switch]$OnlyTests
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
$LOG_DIR = $globalConfig["log_dir"] ?? "$PREFIX/logs"
$JOBS = if ($Jobs -gt 0) { $Jobs } elseif ([int]::TryParse($globalConfig["jobs"], [ref]$null)) { [int]$globalConfig["jobs"] } else { [Environment]::ProcessorCount }
$VERBOSE = $Verbose -or ([bool]::TryParse($globalConfig["verbose"], [ref]$null))
$SKIP_EXISTING = $SkipExisting -or ([bool]::TryParse($globalConfig["skip_existing"], [ref]$null))

# Create directories
$null = New-Item -ItemType Directory -Force -Path $LOG_DIR, "$PREFIX/toolchains", "$PREFIX/sysroots", "$PREFIX/cache", "$PREFIX/build"

function Write-Log {
    param([string]$Message, [string]$Level = "INFO")
    $timestamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $logMessage = "[$timestamp] [$Level] $Message"
    Write-Host $logMessage
    Add-Content -Path "$LOG_DIR/build_all.log" -Value $logMessage
}

function Write-Section {
    param([string]$Title)
    Write-Log "============================================"
    Write-Log "  $Title"
    Write-Log "============================================"
}

function Invoke-Script {
    param([string]$ScriptPath, [string]$Arguments, [string]$LogFile)

    Write-Log "Running: $ScriptPath $Arguments"
    $startTime = Get-Date

    try {
        $cmd = "pwsh -File $ScriptPath $Arguments"
        $output = & $cmd 2>&1 | Tee-Object -Variable cmdOutput
        $exitCode = $LASTEXITCODE
        $duration = (Get-Date) - $startTime

        if ($exitCode -ne 0) {
            Write-Log "FAILED (exit code $exitCode, took $($duration.TotalMinutes.ToString('F1')) min): $ScriptPath" "ERROR"
            $cmdOutput | ForEach-Object { Write-Log $_ "ERROR" }
            return $false
        } else {
            Write-Log "SUCCESS (took $($duration.TotalMinutes.ToString('F1')) min): $ScriptPath"
            return $true
        }
    } catch {
        Write-Log "EXCEPTION: $($_.Exception.Message)" "ERROR"
        return $false
    }
}

# Parse common arguments
$commonArgs = @(
    "-ConfigFile", $ConfigFile,
    "-Targets", ($Targets -join ","),
    "-Jobs", $JOBS.ToString(),
    "-Verbose:$VERBOSE",
    "-SkipExisting:$SKIP_EXISTING"
)

if ($Clean) { $commonArgs += "-Clean" }

# Main execution
$overallStartTime = Get-Date
Write-Log "=== RustOS Cross-Compilation Toolchain Build Started ==="
Write-Log "Prefix: $PREFIX"
Write-Log "Targets: $($Targets -join ', ')"
Write-Log "Toolchain Type: $ToolchainType"
Write-Log "Jobs: $JOBS"
Write-Log "Clean: $Clean"
Write-Log "Skip Existing: $SKIP_EXISTING"
Write-Log "Log Directory: $LOG_DIR"

$failedSteps = @()
$stepTimes = @{}

# Step 1: musl-cross-make or GCC
if (-not $OnlyTests) {
    if (-not $SkipMusl) {
        Write-Section "Step 1: Building Base Toolchain ($ToolchainType)"

        $stepStart = Get-Date
        if ($ToolchainType -eq "gcc") {
            $success = Invoke-Script "$PREFIX/scripts/build_gcc_cross.ps1" ($commonArgs -join " ") "$LOG_DIR/build_gcc.log"
        } else {
            $success = Invoke-Script "$PREFIX/scripts/build_musl_cross_make.ps1" ($commonArgs -join " ") "$LOG_DIR/build_musl.log"
        }
        $stepTimes["Base Toolchain"] = (Get-Date) - $stepStart

        if (-not $success) { $failedSteps += "Base Toolchain ($ToolchainType)" }
    } else {
        Write-Log "Skipping base toolchain build (--SkipMusl)"
    }

    # Step 2: LLVM/Clang
    if (-not $SkipLLVM) {
        Write-Section "Step 2: Building LLVM/Clang"

        $stepStart = Get-Date
        $llvmArgs = $commonArgs + @("-BuildType", "Release")
        $success = Invoke-Script "$PREFIX/scripts/build_llvm_clang.ps1" ($llvmArgs -join " ") "$LOG_DIR/build_llvm.log"
        $stepTimes["LLVM/Clang"] = (Get-Date) - $stepStart

        if (-not $success) { $failedSteps += "LLVM/Clang" }
    } else {
        Write-Log "Skipping LLVM/Clang build (--SkipLLVM)"
    }

    # Step 3: Rust Cross-Compilation
    if (-not $SkipRust) {
        Write-Section "Step 3: Setting up Rust Cross-Compilation"

        $stepStart = Get-Date
        $success = Invoke-Script "$PREFIX/scripts/setup_rust_cross.ps1" ($commonArgs -join " ") "$LOG_DIR/setup_rust.log"
        $stepTimes["Rust Cross-Compilation"] = (Get-Date) - $stepStart

        if (-not $success) { $failedSteps += "Rust Cross-Compilation" }
    } else {
        Write-Log "Skipping Rust setup (--SkipRust)"
    }

    # Step 4: Sysroot Generation
    if (-not $SkipSysroot) {
        Write-Section "Step 4: Generating Sysroots"

        $stepStart = Get-Date
        $sysrootArgs = $commonArgs + @("-ToolchainType", $ToolchainType)
        $success = Invoke-Script "$PREFIX/scripts/generate_sysroot.ps1" ($sysrootArgs -join " ") "$LOG_DIR/generate_sysroot.log"
        $stepTimes["Sysroot Generation"] = (Get-Date) - $stepStart

        if (-not $success) { $failedSteps += "Sysroot Generation" }
    } else {
        Write-Log "Skipping sysroot generation (--SkipSysroot)"
    }

    # Step 5: QEMU
    if (-not $SkipQEMU) {
        Write-Section "Step 5: Building QEMU"

        $stepStart = Get-Date
        $qemuArgs = $commonArgs + @(
            "-UserTargets", ($Targets -join ","),
            "-SystemTargets", ($Targets -join ","),
            "-EnableSlirp"
        )
        $success = Invoke-Script "$PREFIX/scripts/build_qemu.ps1" ($qemuArgs -join " ") "$LOG_DIR/build_qemu.log"
        $stepTimes["QEMU"] = (Get-Date) - $stepStart

        if (-not $success) { $failedSteps += "QEMU" }
    } else {
        Write-Log "Skipping QEMU build (--SkipQEMU)"
    }

    # Step 6: CMake Toolchains
    if (-not $SkipCMake) {
        Write-Section "Step 6: Generating CMake Toolchain Files"

        $stepStart = Get-Date
        $cmakeArgs = $commonArgs + @("-ToolchainType", $ToolchainType)
        $success = Invoke-Script "$PREFIX/cmake/generate_cmake_toolchains.ps1" ($cmakeArgs -join " ") "$LOG_DIR/generate_cmake.log"
        $stepTimes["CMake Toolchains"] = (Get-Date) - $stepStart

        if (-not $success) { $failedSteps += "CMake Toolchains" }
    } else {
        Write-Log "Skipping CMake toolchain generation (--SkipCMake)"
    }
}

# Step 7: Verification Tests
if (-not $SkipTests) {
    Write-Section "Step 7: Running Verification Tests"

    $stepStart = Get-Date
    $testResults = @()

    foreach ($target in $Targets) {
        $targetConfig = $config["target.$target"]
        $triple = $targetConfig["triple"]
        $rustTarget = $targetConfig["rust_target"]
        $qemuArch = $targetConfig["qemu_arch"]

        Write-Log "Testing $target ($triple)..."

        # Test C compilation
        $cTest = @"
#include <stdio.h>
#include <pthread.h>
void* thread_func(void* arg) { printf("Thread running on %s\n", (char*)arg); return NULL; }
int main() { printf("Hello from C!\nTarget: $triple\n"); pthread_t t; pthread_create(&t, NULL, thread_func, "test"); pthread_join(t, NULL); return 0; }
"@
        Set-Content -Path "/tmp/test_c_$target.c" -Value $cTest -Encoding UTF8

        $cc = "$PREFIX/toolchains/$triple/bin/${triple}-gcc"
        $qemu = "$PREFIX/toolchains/qemu/wrappers/qemu-$qemuArch-user"

        if (Test-Path $cc -and Test-Path $qemu) {
            $result = & $cc -static -o "/tmp/test_c_$target" "/tmp/test_c_$target.c" -lpthread 2>&1
            if ($LASTEXITCODE -eq 0) {
                $result = & $qemu "/tmp/test_c_$target" 2>&1
                if ($LASTEXITCODE -eq 0) {
                    Write-Log "  C test: PASSED"
                    $testResults += "$target C: PASS"
                } else {
                    Write-Log "  C test: FAILED (runtime)" "ERROR"
                    $testResults += "$target C: FAIL (runtime)"
                }
            } else {
                Write-Log "  C test: FAILED (compile)" "ERROR"
                $testResults += "$target C: FAIL (compile)"
            }
        } else {
            Write-Log "  C test: SKIPPED (toolchain or QEMU not found)" "WARN"
            $testResults += "$target C: SKIP"
        }

        # Test C++ compilation
        $cppTest = @"
#include <iostream>
#include <thread>
#include <mutex>
std::mutex mtx; void thread_func(int id) { std::lock_guard<std::mutex> lock(mtx); std::cout << "Thread " << id << " on $triple" << std::endl; }
int main() { std::cout << "Hello from C++!\nTarget: $triple\n"; std::vector<std::thread> threads; for(int i=0;i<4;++i) threads.emplace_back(thread_func,i); for(auto& t:threads) t.join(); return 0; }
"@
        Set-Content -Path "/tmp/test_cpp_$target.cpp" -Value $cppTest -Encoding UTF8

        $cxx = "$PREFIX/toolchains/$triple/bin/${triple}-g++"
        if (Test-Path $cxx -and Test-Path $qemu) {
            $result = & $cxx -static -o "/tmp/test_cpp_$target" "/tmp/test_cpp_$target.cpp" -lpthread -lstdc++ 2>&1
            if ($LASTEXITCODE -eq 0) {
                $result = & $qemu "/tmp/test_cpp_$target" 2>&1
                if ($LASTEXITCODE -eq 0) {
                    Write-Log "  C++ test: PASSED"
                    $testResults += "$target C++: PASS"
                } else {
                    Write-Log "  C++ test: FAILED (runtime)" "ERROR"
                    $testResults += "$target C++: FAIL (runtime)"
                }
            } else {
                Write-Log "  C++ test: FAILED (compile)" "ERROR"
                $testResults += "$target C++: FAIL (compile)"
            }
        } else {
            Write-Log "  C++ test: SKIPPED (toolchain or QEMU not found)" "WARN"
            $testResults += "$target C++: SKIP"
        }

        # Test Rust compilation
        $rustTest = @"
use std::thread;
fn main() { println!("Hello from Rust!\nTarget: $triple"); let handles: Vec<_> = (0..4).map(|i| thread::spawn(move || println!("Thread {}", i))).collect(); for h in handles { h.join().unwrap(); } }
"@
        $cargoHome = "$PREFIX/cargo"
        $rustupHome = "$PREFIX/rustup"
        $cargoExe = "$cargoHome/bin/cargo.exe"
        $rustcExe = "$cargoHome/bin/rustc.exe"

        if (Test-Path $cargoExe -and Test-Path $qemu) {
            $testDir = "/tmp/test_rust_$target"
            if (Test-Path $testDir) { Remove-Item -Recurse -Force $testDir }
            New-Item -ItemType Directory -Force -Path $testDir/src | Out-Null
            Set-Content -Path "$testDir/src/main.rs" -Value $rustTest -Encoding UTF8

            $cargoConfig = @"
[target.$rustTarget]
linker = "$cc"
runner = "$qemu"
rustflags = ["-C", "target-feature=+crt-static", "-C", "link-arg=-static"]
"@
            $null = New-Item -ItemType Directory -Force -Path "$testDir/.cargo"
            Set-Content -Path "$testDir/.cargo/config.toml" -Value $cargoConfig -Encoding UTF8

            $env:CARGO_HOME = $cargoHome
            $env:RUSTUP_HOME = $rustupHome
            $env:PATH += ";$cargoHome/bin"

            Push-Location $testDir
            $result = & $cargoExe build --target $rustTarget --release 2>&1
            if ($LASTEXITCODE -eq 0) {
                $binary = "$testDir/target/$rustTarget/release/test_rust_$target"
                if (Test-Path $binary) {
                    $result = & $qemu $binary 2>&1
                    if ($LASTEXITCODE -eq 0) {
                        Write-Log "  Rust test: PASSED"
                        $testResults += "$target Rust: PASS"
                    } else {
                        Write-Log "  Rust test: FAILED (runtime)" "ERROR"
                        $testResults += "$target Rust: FAIL (runtime)"
                    }
                } else {
                    Write-Log "  Rust test: FAILED (binary not found)" "ERROR"
                    $testResults += "$target Rust: FAIL (binary)"
                }
            } else {
                Write-Log "  Rust test: FAILED (compile)" "ERROR"
                $testResults += "$target Rust: FAIL (compile)"
            }
            Pop-Location
        } else {
            Write-Log "  Rust test: SKIPPED (Rust or QEMU not found)" "WARN"
            $testResults += "$target Rust: SKIP"
        }

        # Test CMake
        $cmakeToolchain = "$PREFIX/cmake/$triple.cmake"
        if (Test-Path $cmakeToolchain -and Test-Path $cc -and Test-Path $qemu) {
            $buildDir = "/tmp/cmake_test_$target"
            if (Test-Path $buildDir) { Remove-Item -Recurse -Force $buildDir }
            $result = & cmake -DCMAKE_TOOLCHAIN_FILE=$cmakeToolchain -DCMAKE_BUILD_TYPE=Release -B $buildDir "$PREFIX/cmake/examples" 2>&1
            if ($LASTEXITCODE -eq 0) {
                $result = & cmake --build $buildDir --config Release 2>&1
                if ($LASTEXITCODE -eq 0) {
                    Write-Log "  CMake test: PASSED"
                    $testResults += "$target CMake: PASS"
                } else {
                    Write-Log "  CMake test: FAILED (build)" "ERROR"
                    $testResults += "$target CMake: FAIL (build)"
                }
            } else {
                Write-Log "  CMake test: FAILED (configure)" "ERROR"
                $testResults += "$target CMake: FAIL (configure)"
            }
        } else {
            Write-Log "  CMake test: SKIPPED (toolchain or CMake not found)" "WARN"
            $testResults += "$target CMake: SKIP"
        }
    }

    $stepTimes["Verification Tests"] = (Get-Date) - $stepStart

    Write-Log "Test Results Summary:"
    foreach ($result in $testResults) {
        if ($result -match "PASS") { Write-Log "  $result" }
        elseif ($result -match "FAIL") { Write-Log "  $result" "ERROR" }
        else { Write-Log "  $result" "WARN" }
    }

    $failCount = ($testResults | Where-Object { $_ -match "FAIL" }).Count
    if ($failCount -gt 0) {
        Write-Log "$failCount test(s) failed" "ERROR"
        $failedSteps += "Verification Tests ($failCount failures)"
    } else {
        Write-Log "All tests passed!"
    }
} else {
    Write-Log "Skipping verification tests (--SkipTests)"
}

# Summary
$totalDuration = (Get-Date) - $overallStartTime
Write-Log "=== Build Summary ==="
Write-Log "Total time: $($totalDuration.TotalMinutes.ToString('F1')) minutes"

Write-Log "Step times:"
foreach ($step in $stepTimes.Keys) {
    Write-Log "  $step: $($stepTimes[$step].TotalMinutes.ToString('F1')) min"
}

if ($failedSteps.Count -gt 0) {
    Write-Log "FAILED STEPS:" "ERROR"
    foreach ($step in $failedSteps) {
        Write-Log "  - $step" "ERROR"
    }
    Write-Log "=== BUILD FAILED ===" "ERROR"
    exit 1
} else {
    Write-Log "=== BUILD SUCCESSFUL ==="
    Write-Log ""
    Write-Log "Toolchain installed at: $PREFIX/toolchains"
    Write-Log "Sysroots at: $PREFIX/sysroots"
    Write-Log "CMake toolchains at: $PREFIX/cmake"
    Write-Log "Rust config at: $PREFIX/cargo/config.toml"
    Write-Log "QEMU at: $PREFIX/toolchains/qemu"
    Write-Log ""
    Write-Log "To use the toolchain:"
    Write-Log "  1. Source the environment: . $PREFIX/cargo/env"
    Write-Log "  2. Cross-compile with Cargo: cargo build --target <target>"
    Write-Log "  3. Use CMake: cmake -DCMAKE_TOOLCHAIN_FILE=$PREFIX/cmake/<triple>.cmake ..."
    Write-Log "  4. Run with QEMU: $PREFIX/toolchains/qemu/wrappers/qemu-<arch>-user <binary>"
    exit 0
}