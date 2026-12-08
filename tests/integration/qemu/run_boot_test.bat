@echo off
REM RUSTOS QEMU Boot Test Runner - Windows Batch Wrapper
REM 
REM IMPORTANT: Requires Linux host with KVM support for hardware acceleration.
REM On Windows, QEMU will fall back to TCG (software emulation) which is
REM significantly slower and may not pass all tests due to timing issues.
REM
REM Usage: run_boot_test.bat [options] <profile> <iso_path>
REM
REM Profiles:
REM   test-minimal  - Minimal test (1 package)
REM   base          - Base system (23 packages)  
REM   desktop       - Desktop environment (49 packages)
REM   all           - Run all available profiles

setlocal enabledelayedexpansion

SET SCRIPT_DIR=%~dp0
SET PROJECT_ROOT=%SCRIPT_DIR%\..\..\..
SET CARGO_BIN=%PROJECT_ROOT%\tests\integration\qemu\target\release\rustos-qemu-test.exe

REM Default values
SET MEMORY_MB=2048
SET CPUS=2
SET NO_KVM=false
SET ENABLE_VNC=false
SET OUTPUT_DIR=test-results
SET LOG_LEVEL=info
SET PROFILE=
SET ISO_PATH=
SET MINIMAL_ISO=
SET BASE_ISO=
SET DESKTOP_ISO=

REM Colors (using ANSI codes if supported)
SET RED=\033[0;31m
SET GREEN=\033[0;32m
SET YELLOW=\033[1;33m
SET BLUE=\033[0;34m
SET NC=\033[0m

:PRINT_HELP
echo.
echo RUSTOS QEMU Boot Test Runner
echo.
echo IMPORTANT: Requires Linux host with KVM support for hardware acceleration.
echo On Windows, QEMU will fall back to TCG (software emulation) which is
echo significantly slower and may cause test timeouts.
echo.
echo Usage: %~nx0 [options] ^<profile^> [iso_path]
echo.
echo Profiles:
echo   test-minimal  - Minimal test (1 package)
echo   base          - Base system (23 packages)  
echo   desktop       - Desktop environment (49 packages)
echo   all           - Run all available profiles (requires --minimal-iso, --base-iso, --desktop-iso)
echo.
echo Options:
echo   -m, --memory MB       Memory in MB (default: 2048)
echo   -c, --cpus N          Number of CPUs (default: 2)
echo   --no-kvm              Disable KVM acceleration
echo   --vnc                 Enable VNC for screenshots (port 5900)
echo   -o, --output DIR      Output directory (default: test-results)
echo   -l, --log-level LEVEL Log level: trace, debug, info, warn, error (default: info)
echo       --minimal-iso     Path to minimal ISO (for 'all' profile)
echo       --base-iso        Path to base ISO (for 'all' profile)
echo       --desktop-iso     Path to desktop ISO (for 'all' profile)
echo   -h, --help            Show this help
echo.
echo Examples:
echo   %~nx0 test-minimal rustos-test-minimal.iso
echo   %~nx0 base rustos-base.iso --vnc
echo   %~nx0 desktop rustos-desktop.iso -m 4096 -c 4
echo   %~nx0 all --minimal-iso rustos-test-minimal.iso --base-iso rustos-base.iso --desktop-iso rustos-desktop.iso
echo.
echo Environment Variables:
echo   RUSTOS_QEMU_MEMORY    Default memory in MB
echo   RUSTOS_QEMU_CPUS      Default CPU count
echo   RUSTOS_QEMU_NO_KVM    Set to 1 to disable KVM
echo   RUSTOS_QEMU_VNC       Set to 1 to enable VNC
echo   RUSTOS_TEST_OUTPUT    Default output directory
echo.
exit /b 0

:LOG_INFO
echo [INFO] %*
goto :EOF

:LOG_WARN
echo [WARN] %*
goto :EOF

:LOG_ERROR
echo [ERROR] %*
goto :EOF

:LOG_SUCCESS
echo [SUCCESS] %*
goto :EOF

:CHECK_KVM
if exist /dev/kvm (
    call :LOG_INFO KVM device found: /dev/kvm
    exit /b 0
) else (
    call :LOG_WARN Running on Windows - KVM acceleration NOT available
    call :LOG_WARN QEMU will use TCG (software emulation) - significantly slower
    exit /b 1
)

:BUILD_BINARY
call :LOG_INFO Building test binary...
cd /d "%PROJECT_ROOT%\tests\integration\qemu"
cargo build --release --bin rustos-qemu-test 2>&1 | findstr /R /C:"^.*" | tail -20
if not exist "%CARGO_BIN%" (
    call :LOG_ERROR Build failed - binary not found at %CARGO_BIN%
    exit /b 1
)
call :LOG_SUCCESS Build complete: %CARGO_BIN%
goto :EOF

:RUN_TEST
set "profile=%~1"
set "iso=%~2"
set "profile_dir=%OUTPUT_DIR%\%profile%"

if not exist "%iso%" (
    call :LOG_ERROR ISO not found: %iso%
    exit /b 1
)

if not exist "%profile_dir%" mkdir "%profile_dir%"

set "ARGS=--memory %MEMORY_MB% --cpus %CPUS% --log-level %LOG_LEVEL% --output "%profile_dir%""

if "%NO_KVM%"=="true" set "ARGS=%ARGS% --no-kvm"
if "%ENABLE_VNC%"=="true" set "ARGS=%ARGS% --vnc"

call :LOG_INFO Running %profile% test with ISO: %iso%
call :LOG_INFO Output directory: %profile_dir%
call :LOG_INFO QEMU args: memory=%MEMORY_MB%MB cpus=%CPUS% kvm=%NO_KVM% vnc=%ENABLE_VNC%

"%CARGO_BIN%" %profile% --iso "%iso%" %ARGS%
set "RESULT=%ERRORLEVEL%"

if %RESULT% equ 0 (
    call :LOG_SUCCESS %profile% test PASSED
    call :LOG_INFO JUnit XML: %profile_dir%\junit-%profile%.xml
) else (
    call :LOG_ERROR %profile% test FAILED (exit code: %RESULT%)
    call :LOG_INFO Check logs: %profile_dir%\
)

exit /b %RESULT%

:RUN_ALL_TESTS
set "FAILED=0"

if not "%MINIMAL_ISO%"=="" if exist "%MINIMAL_ISO%" (
    call :RUN_TEST test-minimal "%MINIMAL_ISO%" || set "FAILED=1"
) else (
    call :LOG_WARN Skipping test-minimal: ISO not provided or not found
)

if not "%BASE_ISO%"=="" if exist "%BASE_ISO%" (
    call :RUN_TEST base "%BASE_ISO%" || set "FAILED=1"
) else (
    call :LOG_WARN Skipping base: ISO not provided or not found
)

if not "%DESKTOP_ISO%"=="" if exist "%DESKTOP_ISO%" (
    call :RUN_TEST desktop "%DESKTOP_ISO%" || set "FAILED=1"
) else (
    call :LOG_WARN Skipping desktop: ISO not provided or not found
)

if exist "%OUTPUT_DIR%\junit-combined.xml" (
    call :LOG_INFO Combined JUnit XML: %OUTPUT_DIR%\junit-combined.xml
)

exit /b %FAILED%

REM Parse arguments
:PARSE_ARGS
if "%~1"=="" goto :CHECK_PROFILE

set "ARG=%~1"
shift

if "%ARG%"=="-h" goto :PRINT_HELP
if "%ARG%"=="--help" goto :PRINT_HELP

if "%ARG%"=="-m" (
    set "MEMORY_MB=%~1"
    shift
    goto :PARSE_ARGS
)
if "%ARG%"=="--memory" (
    set "MEMORY_MB=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="-c" (
    set "CPUS=%~1"
    shift
    goto :PARSE_ARGS
)
if "%ARG%"=="--cpus" (
    set "CPUS=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="--no-kvm" (
    set "NO_KVM=true"
    goto :PARSE_ARGS
)

if "%ARG%"=="--vnc" (
    set "ENABLE_VNC=true"
    goto :PARSE_ARGS
)

if "%ARG%"=="-o" (
    set "OUTPUT_DIR=%~1"
    shift
    goto :PARSE_ARGS
)
if "%ARG%"=="--output" (
    set "OUTPUT_DIR=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="-l" (
    set "LOG_LEVEL=%~1"
    shift
    goto :PARSE_ARGS
)
if "%ARG%"=="--log-level" (
    set "LOG_LEVEL=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="--minimal-iso" (
    set "MINIMAL_ISO=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="--base-iso" (
    set "BASE_ISO=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="--desktop-iso" (
    set "DESKTOP_ISO=%~1"
    shift
    goto :PARSE_ARGS
)

if "%ARG%"=="test-minimal" (
    set "PROFILE=test-minimal"
    if not "%~1"=="" if not "%~1"=="-*" (
        set "ISO_PATH=%~1"
        shift
    )
    goto :PARSE_ARGS
)
if "%ARG%"=="base" (
    set "PROFILE=base"
    if not "%~1"=="" if not "%~1"=="-*" (
        set "ISO_PATH=%~1"
        shift
    )
    goto :PARSE_ARGS
)
if "%ARG%"=="desktop" (
    set "PROFILE=desktop"
    if not "%~1"=="" if not "%~1"=="-*" (
        set "ISO_PATH=%~1"
        shift
    )
    goto :PARSE_ARGS
)
if "%ARG%"=="all" (
    set "PROFILE=all"
    goto :PARSE_ARGS
)

call :LOG_ERROR Unknown option: %ARG%
goto :PRINT_HELP

:CHECK_PROFILE
if "%PROFILE%"=="" (
    call :LOG_ERROR No profile specified
    goto :PRINT_HELP
)

REM Override from environment
if not "%RUSTOS_QEMU_MEMORY%"=="" set "MEMORY_MB=%RUSTOS_QEMU_MEMORY%"
if not "%RUSTOS_QEMU_CPUS%"=="" set "CPUS=%RUSTOS_QEMU_CPUS%"
if not "%RUSTOS_QEMU_NO_KVM%"=="" set "NO_KVM=%RUSTOS_QEMU_NO_KVM%"
if not "%RUSTOS_QEMU_VNC%"=="" set "ENABLE_VNC=%RUSTOS_QEMU_VNC%"
if not "%RUSTOS_TEST_OUTPUT%"=="" set "OUTPUT_DIR=%RUSTOS_TEST_OUTPUT%"

call :LOG_INFO RUSTOS QEMU Boot Test Runner
call :LOG_INFO Profile: %PROFILE%
call :LOG_INFO Host OS: Windows
call :CHECK_KVM

call :BUILD_BINARY

if "%PROFILE%"=="test-minimal" (
    if "%ISO_PATH%"=="" (
        call :LOG_ERROR ISO path required for test-minimal profile
        exit /b 1
    )
    call :RUN_TEST test-minimal "%ISO_PATH%"
    exit /b %ERRORLEVEL%
)

if "%PROFILE%"=="base" (
    if "%ISO_PATH%"=="" (
        call :LOG_ERROR ISO path required for base profile
        exit /b 1
    )
    call :RUN_TEST base "%ISO_PATH%"
    exit /b %ERRORLEVEL%
)

if "%PROFILE%"=="desktop" (
    if "%ISO_PATH%"=="" (
        call :LOG_ERROR ISO path required for desktop profile
        exit /b 1
    )
    call :RUN_TEST desktop "%ISO_PATH%"
    exit /b %ERRORLEVEL%
)

if "%PROFILE%"=="all" (
    call :RUN_ALL_TESTS
    exit /b %ERRORLEVEL%
)

call :LOG_ERROR Unknown profile: %PROFILE%
exit /b 1