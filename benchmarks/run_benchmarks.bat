@echo off
REM RUSTOS Benchmark Runner Script for Windows
REM Runs all benchmarks on test-minimal, base, and desktop profiles

set BENCHMARK_DIR=H:\rustos\benchmarks
set RESULTS_DIR=H:\rustos\benchmarks\results
set BINARY=%BENCHMARK_DIR%\target\release\rustos-benchmarks.exe

echo ========================================
echo RUSTOS Performance Benchmark Suite
echo ========================================
echo.

REM Check if binary exists
if not exist "%BINARY%" (
    echo Building benchmark binary...
    cd /d "%BENCHMARK_DIR%"
    cargo build --release
)

REM Create results directory
if not exist "%RESULTS_DIR%" mkdir "%RESULTS_DIR%"

REM Function to run benchmarks for a profile
:run_profile
set PROFILE=%1
set ITERATIONS=%2
if "%ITERATIONS%"=="" set ITERATIONS=5

echo.
echo ========================================
echo Running benchmarks for profile: %PROFILE%
echo Iterations: %ITERATIONS%
echo ========================================

"%BINARY%" all ^
    --profile "%PROFILE%" ^
    --iterations %ITERATIONS% ^
    --output-dir "%RESULTS_DIR%\%PROFILE%" ^
    --config "%BENCHMARK_DIR%\config.toml" ^
    2>&1 | tee "%RESULTS_DIR%\%PROFILE%\benchmark.log"

echo Completed profile: %PROFILE%
goto :eof

echo Starting benchmark run on all profiles...
echo Results will be saved to: %RESULTS_DIR%
echo.

REM Test-minimal (fastest)
call :run_profile "test-minimal" 5

REM Base profile
call :run_profile "base" 5

REM Desktop profile (slowest)
call :run_profile "desktop" 5

echo.
echo ========================================
echo All benchmarks completed!
echo ========================================
echo.
echo Results available in:
echo   %RESULTS_DIR%\test-minimal\
echo   %RESULTS_DIR%\base\
echo   %RESULTS_DIR%\desktop\
echo.
echo To generate combined report:
echo   %BINARY% report --results-dir %RESULTS_DIR% --output-dir %RESULTS_DIR%\combined