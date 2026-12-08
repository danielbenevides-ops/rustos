@echo off
REM QEMU Test Automation for RustOS - Batch wrapper
REM Usage: run-tests.bat [arch] [firmware] [tests] [parallel] [update-baseline]

setlocal enabledelayedexpansion

SET ARCH=%1
SET FIRMWARE=%2
SET TESTS=%3
SET PARALLEL=%4
SET UPDATE_BASELINE=%5

if "%ARCH%"=="" set ARCH=x86_64
if "%FIRMWARE%"=="" set FIRMWARE=bios
if "%TESTS%"=="" set TESTS=all
if "%PARALLEL%"=="" set PARALLEL=false
if "%UPDATE_BASELINE%"=="" set UPDATE_BASELINE=false

echo ========================================
echo QEMU Test Automation for RustOS
echo ========================================
echo Architecture: %ARCH%
echo Firmware: %FIRMWARE%
echo Tests: %TESTS%
echo Parallel: %PARALLEL%
echo Update Baseline: %UPDATE_BASELINE%
echo ========================================

REM Check QEMU
set QEMU_PATH=C:\Program Files\qemu\qemu-system-x86_64.exe
if not exist "%QEMU_PATH%" (
    echo ERROR: QEMU not found at %QEMU_PATH%
    echo Install with: choco install qemu
    exit /b 1
)

echo QEMU found: %QEMU_PATH%

REM Check Python
python --version >nul 2>&1
if errorlevel 1 (
    echo ERROR: Python not found in PATH
    exit /b 1
)

for /f "tokens=*" %%i in ('python --version 2^>^&1') do set PY_VER=%%i
echo Python: %PY_VER%

REM Check disk image
set IMAGE_PATH=C:\rustos\images\rustos-root.qcow2
if not exist "%IMAGE_PATH%" (
    echo WARNING: RustOS disk image not found at %IMAGE_PATH%
    echo Please place rustos-root.qcow2 in C:\rustos\images\
) else (
    echo Disk image found: %IMAGE_PATH%
)

REM Build arguments
set ARGS=--config H:\rustos\tests\qemu\config\qemu-config.yaml --arch %ARCH% --firmware %FIRMWARE% --report H:\rustos\tests\qemu\artifacts\report_%ARCH%_%FIRMWARE%_%date:~-4,4%%date:~-10,2%%date:~-7,2%_%time:~0,2%%time:~3,2%.json

if not "%TESTS%"=="all" (
    set ARGS=%ARGS% --tests %TESTS%
)

if "%PARALLEL%"=="true" (
    set ARGS=%ARGS% --parallel
)

if "%UPDATE_BASELINE%"=="true" (
    set ARGS=%ARGS% --update-baseline
)

echo.
echo Starting test run...
echo Command: python H:\rustos\tests\qemu\runner\test_runner.py %ARGS%
echo.

python H:\rustos\tests\qemu\runner\test_runner.py %ARGS%
set EXIT_CODE=%ERRORLEVEL%

echo.
echo ========================================
if %EXIT_CODE%==0 (
    echo All tests PASSED
) else (
    echo Tests FAILED (exit code: %EXIT_CODE%)
)
echo ========================================

exit /b %EXIT_CODE%