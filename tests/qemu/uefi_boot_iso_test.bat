@echo off
REM uefi_boot_iso_test.bat - Boots RustOS ISO with OVMF UEFI firmware and verifies boot to prompt
REM Usage: uefi_boot_iso_test.bat <iso_path> [timeout_seconds]
REM Runs without admin/root privileges using WHPX/TCG acceleration

setlocal enabledelayedexpansion

set "ISO_PATH=%~1"
set "TIMEOUT=%~2"
if "%TIMEOUT%"=="" set "TIMEOUT=180"

set "QEMU_BIN=qemu-system-x86_64.exe"
set "CONFIG_FILE=H:\rustos\tests\qemu\config\qemu-config.yaml"
set "ARTIFACTS_DIR=H:\rustos\tests\qemu\artifacts"

REM OVMF firmware paths - Windows defaults
set "OVMF_CODE=C:\Program Files\qemu\share\qemu\OVMF_CODE.fd"
set "OVMF_VARS=C:\Program Files\qemu\share\qemu\OVMF_VARS.fd"

echo [INFO] UEFI Boot ISO Test for RustOS
echo [INFO] ISO: %ISO_PATH%
echo [INFO] Timeout: %TIMEOUT%s

REM Validate ISO path
if "%ISO_PATH%"=="" (
    echo [ERROR] ISO path not provided
    echo Usage: %0 ^<iso_path^> [timeout_seconds]
    exit /b 1
)

if not exist "%ISO_PATH%" (
    echo [ERROR] ISO file not found: %ISO_PATH%
    exit /b 1
)

REM Find OVMF firmware
if not exist "%OVMF_CODE%" (
    echo [WARN] OVMF_CODE.fd not found at default location: %OVMF_CODE%
    REM Try alternative locations
    if exist "C:\Program Files\qemu\share\OVMF_CODE.fd" set "OVMF_CODE=C:\Program Files\qemu\share\OVMF_CODE.fd"
    if exist "C:\QEMU\share\qemu\OVMF_CODE.fd" set "OVMF_CODE=C:\QEMU\share\qemu\OVMF_CODE.fd"
    if exist "%USERPROFILE%\scoop\apps\qemu\current\share\qemu\OVMF_CODE.fd" set "OVMF_CODE=%USERPROFILE%\scoop\apps\qemu\current\share\qemu\OVMF_CODE.fd"
)

if not exist "%OVMF_VARS%" (
    echo [WARN] OVMF_VARS.fd not found at default location: %OVMF_VARS%
    if exist "C:\Program Files\qemu\share\OVMF_VARS.fd" set "OVMF_VARS=C:\Program Files\qemu\share\OVMF_VARS.fd"
    if exist "C:\QEMU\share\qemu\OVMF_VARS.fd" set "OVMF_VARS=C:\QEMU\share\qemu\OVMF_VARS.fd"
    if exist "%USERPROFILE%\scoop\apps\qemu\current\share\qemu\OVMF_VARS.fd" set "OVMF_VARS=%USERPROFILE%\scoop\apps\qemu\current\share\qemu\OVMF_VARS.fd"
)

if not exist "%OVMF_CODE%" (
    echo [ERROR] OVMF_CODE.fd not found. Please install QEMU with OVMF or set OVMF_CODE environment variable.
    exit /b 1
)

if not exist "%OVMF_VARS%" (
    echo [ERROR] OVMF_VARS.fd not found. Please install QEMU with OVMF or set OVMF_VARS environment variable.
    exit /b 1
)

echo [INFO] Using OVMF_CODE: %OVMF_CODE%
echo [INFO] Using OVMF_VARS: %OVMF_VARS%

REM Detect accelerator (WHPX on Windows, no admin required)
set "KVM_FLAG="
"%QEMU_BIN%" -accel help 2>nul | findstr /i "whpx" >nul
if not errorlevel 1 (
    set "KVM_FLAG=-accel whpx"
    echo [INFO] Using WHPX accelerator (Windows Hypervisor Platform)
) else (
    "%QEMU_BIN%" -accel help 2>nul | findstr /i "haxm" >nul
    if not errorlevel 1 (
        set "KVM_FLAG=-accel haxm"
        echo [INFO] Using HAXM accelerator
    ) else (
        set "KVM_FLAG=-accel tcg,thread=multi"
        echo [WARN] No hardware accelerator found, using TCG (software emulation)
    )
)

REM Create test directory
set "TEST_DIR=%TEMP%\uefi_boot_iso_%RANDOM%"
mkdir "%TEST_DIR%" 2>nul

set "SERIAL_LOG=%TEST_DIR%\serial.log"
set "PID_FILE=%TEST_DIR%\qemu.pid"
set "BOOT_LOG=%TEST_DIR%\boot.log"
set "SCREENSHOT_DIR=%TEST_DIR%\screenshots"
mkdir "%SCREENSHOT_DIR%" 2>nul

REM Generate random MAC, SSH port, VNC port
set /a "MAC1=%RANDOM% %% 256"
set /a "MAC2=%RANDOM% %% 256"
set /a "MAC3=%RANDOM% %% 256"
set "MAC_ADDR=52:54:00:%MAC1%:%MAC2%:%MAC3%"
set /a "SSH_PORT=2222 + %RANDOM% %% 1000"
set /a "VNC_PORT=5900 + %RANDOM% %% 100"

echo [INFO] Starting QEMU with UEFI firmware...
echo [INFO] QEMU: %QEMU_BIN% %KVM_FLAG%
echo [INFO] SSH port: %SSH_PORT%, VNC port: %VNC_PORT%

REM Start QEMU
start "" "%QEMU_BIN%" ^
    %KVM_FLAG% ^
    -m 2G ^
    -smp 2 ^
    -machine q35 ^
    -cpu host ^
    -bios "%OVMF_CODE%" ^
    -drive if=pflash,format=raw,file="%OVMF_VARS%" ^
    -cdrom "%ISO_PATH%" ^
    -boot d ^
    -netdev user,id=net0,hostfwd=tcp::%SSH_PORT%-:22 ^
    -device virtio-net-pci,netdev=net0,mac="%MAC_ADDR%" ^
    -serial file:"%SERIAL_LOG%" ^
    -display vnc=:%VNC_PORT% ^
    -pidfile "%PID_FILE%" ^
    -name "rustos-uefi-iso-boot-test"

REM Wait for PID file
set "QEMU_PID="
for /l %%i in (1,1,10) do (
    if exist "%PID_FILE%" (
        for /f "usebackq delims=" %%p in ("%PID_FILE%") do set "QEMU_PID=%%p"
        if defined QEMU_PID goto :pid_found
    )
    timeout /t 1 /nobreak >nul
)
:pid_found

if not defined QEMU_PID (
    echo [ERROR] Failed to get QEMU PID
    goto :cleanup_fail
)

echo [INFO] QEMU started with PID: %QEMU_PID%
echo [INFO] Serial log: %SERIAL_LOG%

REM Wait for boot and login prompt
echo [INFO] Waiting for UEFI boot and login prompt (timeout: %TIMEOUT%s)...

set "START_TIME="
for /f "tokens=*" %%t in ('powershell -command "Get-Date -UFormat %%s"') do set "START_TIME=%%t"

set "LOGIN_FOUND=0"
set "BOOT_DETECTED=0"
set "ELAPSED=0"

:wait_loop
    REM Calculate elapsed time
    for /f "tokens=*" %%t in ('powershell -command "Get-Date -UFormat %%s"') do set "NOW=%%t"
    set /a "ELAPSED=NOW - START_TIME"
    
    if %ELAPSED% geq %TIMEOUT% (
        echo [ERROR] Timeout reached (%TIMEOUT%s)
        goto :check_result
    )
    
    REM Check serial log
    if exist "%SERIAL_LOG%" (
        REM Check for boot progress
        if %BOOT_DETECTED% equ 0 (
            findstr /i "UEFI" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (UEFI) at %ELAPSED%s
            findstr /i "EFI" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (EFI) at %ELAPSED%s
            findstr /i "GRUB" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (GRUB) at %ELAPSED%s
            findstr /i "Loading" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (Loading) at %ELAPSED%s
            findstr /i "Welcome to" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (Welcome) at %ELAPSED%s
            findstr /i "Starting" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (Starting) at %ELAPSED%s
            findstr /i "kernel" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (kernel) at %ELAPSED%s
            findstr /i "initramfs" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (initramfs) at %ELAPSED%s
            findstr /i "systemd" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (systemd) at %ELAPSED%s
            findstr /i "runit" "%SERIAL_LOG%" >nul 2>&1 && set "BOOT_DETECTED=1" && echo [INFO] Boot progress detected (runit) at %ELAPSED%s
        )
        
        REM Check for login prompt
        findstr /c:"login:" "%SERIAL_LOG%" >nul 2>&1 && set "LOGIN_FOUND=1" && echo [INFO] Login prompt detected at %ELAPSED%s
        findstr /c:"Welcome to" "%SERIAL_LOG%" >nul 2>&1 && set "LOGIN_FOUND=1" && echo [INFO] Welcome message detected at %ELAPSED%s
        findstr /c:"rustos login:" "%SERIAL_LOG%" >nul 2>&1 && set "LOGIN_FOUND=1" && echo [INFO] RustOS login prompt detected at %ELAPSED%s
        findstr /c:"# " "%SERIAL_LOG%" >nul 2>&1 && set "LOGIN_FOUND=1" && echo [INFO] Root shell prompt detected at %ELAPSED%s
        findstr /c:"$ " "%SERIAL_LOG%" >nul 2>&1 && set "LOGIN_FOUND=1" && echo [INFO] User shell prompt detected at %ELAPSED%s
        
        if %LOGIN_FOUND% equ 1 goto :check_result
    )
    
    REM Check if QEMU process died
    tasklist /FI "PID eq %QEMU_PID%" 2>nul | findstr /i "%QEMU_PID%" >nul
    if errorlevel 1 (
        echo [ERROR] QEMU process died unexpectedly
        goto :check_result
    )
    
    timeout /t 1 /nobreak >nul
    goto :wait_loop

:check_result
REM Save boot log
if exist "%SERIAL_LOG%" (
    copy "%SERIAL_LOG%" "%BOOT_LOG%" >nul
    echo [INFO] Boot log saved to: %BOOT_LOG%
)

REM Create timestamp for artifacts
for /f "tokens=*" %%t in ('powershell -command "Get-Date -Format yyyyMMdd_HHmmss"') do set "TIMESTAMP=%%t"

if not exist "%ARTIFACTS_DIR%" mkdir "%ARTIFACTS_DIR%"

if %LOGIN_FOUND% equ 1 (
    echo.
    echo [SUCCESS] UEFI Boot ISO Test PASSED - Login prompt reached!
    echo [INFO] Boot time: %ELAPSED%s
    echo.
    echo === Last 30 lines of boot log ===
    powershell -command "Get-Content '%SERIAL_LOG%' -Tail 30"
    echo === End of boot log ===
    
    REM Copy logs to artifacts
    copy "%SERIAL_LOG%" "%ARTIFACTS_DIR%\uefi_boot_iso_serial_%TIMESTAMP%.log" >nul
    copy "%BOOT_LOG%" "%ARTIFACTS_DIR%\uefi_boot_iso_%TIMESTAMP%.log" >nul
    echo [INFO] Logs copied to %ARTIFACTS_DIR%
    
    REM Cleanup
    taskkill /PID %QEMU_PID% /F >nul 2>&1
    rmdir /s /q "%TEST_DIR%" >nul 2>&1
    exit /b 0
) else (
    echo.
    echo [FAILURE] UEFI Boot ISO Test FAILED - Login prompt not found within %TIMEOUT%s
    echo [INFO] Serial log content:
    type "%SERIAL_LOG%" 2>nul
    
    REM Try to capture screenshot
    where ffmpeg >nul 2>&1
    if not errorlevel 1 (
        echo [INFO] Attempting to capture screenshot...
        ffmpeg -y -vnc "localhost:%VNC_PORT%" -vframes 1 "%SCREENSHOT_DIR%\failure_%TIMESTAMP%.png" 2>nul
        if exist "%SCREENSHOT_DIR%\failure_%TIMESTAMP%.png" (
            copy "%SCREENSHOT_DIR%\failure_%TIMESTAMP%.png" "%ARTIFACTS_DIR%\uefi_boot_iso_failure_%TIMESTAMP%.png" >nul
        )
    )
    
    REM Save failure logs
    copy "%SERIAL_LOG%" "%ARTIFACTS_DIR%\uefi_boot_iso_serial_FAILED_%TIMESTAMP%.log" >nul 2>&1
    copy "%BOOT_LOG%" "%ARTIFACTS_DIR%\uefi_boot_iso_FAILED_%TIMESTAMP%.log" >nul 2>&1
    
    REM Cleanup
    taskkill /PID %QEMU_PID% /F >nul 2>&1
    rmdir /s /q "%TEST_DIR%" >nul 2>&1
    exit /b 1
)

:cleanup_fail
if exist "%TEST_DIR%" rmdir /s /q "%TEST_DIR%" >nul 2>&1
exit /b 1