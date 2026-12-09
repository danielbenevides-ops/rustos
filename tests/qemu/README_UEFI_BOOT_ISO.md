# UEFI Boot ISO Test for RustOS

This test verifies that the RustOS ISO can boot successfully using UEFI firmware (OVMF) in QEMU.

## Features

- Boots ISO with OVMF UEFI firmware (OVMF_CODE.fd + OVMF_VARS.fd)
- Uses WHPX (Windows Hypervisor Platform) on Windows, KVM on Linux, or TCG fallback
- No admin/root privileges required
- Captures serial console output to log files
- Detects boot progress and login prompt
- Saves artifacts for debugging
- Multiple implementations: Python (recommended), Shell, Batch, PowerShell

## Prerequisites

### QEMU with OVMF

**Ubuntu/Debian:**
```bash
sudo apt-get install qemu-system-x86 ovmf
```

**Fedora/RHEL:**
```bash
sudo dnf install qemu-system-x86 edk2-ovmf
```

**Arch Linux:**
```bash
sudo pacman -S qemu-system-x86 edk2-ovmf
```

**Windows:**
```bash
choco install qemu
# OVMF is included in QEMU Windows installer at:
# C:\Program Files\qemu\share\qemu\OVMF_CODE.fd
# C:\Program Files\qemu\share\qemu\OVMF_VARS.fd
```

**macOS:**
```bash
brew install qemu
# OVMF may need manual installation
```

## Usage

### Python Script (Recommended - Cross-platform)

```bash
# Basic usage
python3 tests/qemu/uefi_boot_iso_test.py rustos.iso

# With custom timeout (default: 180s)
python3 tests/qemu/uefi_boot_iso_test.py rustos.iso --timeout 300

# With custom artifacts directory
python3 tests/qemu/uefi_boot_iso_test.py rustos.iso --artifacts ./test-results

# With custom config
python3 tests/qemu/uefi_boot_iso_test.py rustos.iso --config tests/qemu/config/qemu-config.yaml

# With custom OVMF paths
python3 tests/qemu/uefi_boot_iso_test.py rustos.iso \
  --ovmf-code /custom/OVMF_CODE.fd \
  --ovmf-vars /custom/OVMF_VARS.fd

# Verbose output
python3 tests/qemu/uefi_boot_iso_test.py rustos.iso --verbose
```

### Shell Script (Linux/macOS/WSL/Git Bash)

```bash
# Make executable
chmod +x tests/qemu/uefi_boot_iso_test.sh

# Basic usage
./tests/qemu/uefi_boot_iso_test.sh rustos.iso

# With custom timeout
./tests/qemu/uefi_boot_iso_test.sh rustos.iso 300

# With custom QEMU binary
QEMU_BIN=/usr/bin/qemu-system-x86_64 ./tests/qemu/uefi_boot_iso_test.sh rustos.iso

# With custom OVMF paths
OVMF_CODE=/custom/OVMF_CODE.fd OVMF_VARS=/custom/OVMF_VARS.fd \
  ./tests/qemu/uefi_boot_iso_test.sh rustos.iso

# With custom artifacts dir
ARTIFACTS_DIR=./test-results ./tests/qemu/uefi_boot_iso_test.sh rustos.iso
```

### Batch Script (Windows CMD)

```cmd
REM Basic usage
tests\qemu\uefi_boot_iso_test.bat rustos.iso

REM With custom timeout
tests\qemu\uefi_boot_iso_test.bat rustos.iso 300
```

### PowerShell Script (Windows PowerShell 5.1+ / PowerShell Core)

```powershell
# Basic usage
.\tests\qemu\uefi_boot_iso_test.ps1 -IsoPath rustos.iso

# With custom timeout
.\tests\qemu\uefi_boot_iso_test.ps1 -IsoPath rustos.iso -Timeout 300

# With custom artifacts directory
.\tests\qemu\uefi_boot_iso_test.ps1 -IsoPath rustos.iso -ArtifactsDir .\test-results

# Verbose output (use -VerboseOutput to avoid conflict with PowerShell common parameter)
.\tests\qemu\uefi_boot_iso_test.ps1 -IsoPath rustos.iso -VerboseOutput

# With custom OVMF paths
.\tests\qemu\uefi_boot_iso_test.ps1 -IsoPath rustos.iso -OvmfCode "C:\Custom\OVMF_CODE.fd" -OvmfVars "C:\Custom\OVMF_VARS.fd"
```

## Output

The test creates logs in the artifacts directory (default: `H:\rustos\tests\qemu\artifacts`):

- `uefi_boot_iso_serial_<timestamp>.log` - Serial console output
- `uefi_boot_iso_<timestamp>.log` - Boot log copy

On failure:
- `uefi_boot_iso_serial_FAILED_<timestamp>.log`
- `uefi_boot_iso_FAILED_<timestamp>.log`
- Screenshot (if ffmpeg available): `uefi_boot_iso_failure_<timestamp>.png`

## Expected Boot Sequence

The test looks for these patterns in the serial output:

1. **UEFI firmware messages**: "UEFI", "EFI", "GRUB"
2. **Bootloader**: "GRUB", "Loading"
3. **Kernel**: "kernel", "initramfs"
4. **Init system**: "systemd", "runit", "Starting", "Welcome to"
5. **Login prompt**: "login:", "rustos login:", "# ", "$ "

## Exit Codes

- `0` - Success: Login prompt reached within timeout
- `1` - Failure: Timeout, QEMU crash, or login prompt not found

## Configuration

The Python script can use the existing `qemu-config.yaml` for configuration:

```yaml
# tests/qemu/config/qemu-config.yaml
qemu:
  defaults:
    memory: "2G"
    cpus: 2
    machine: "q35"
    accelerator: "whpx"
    display: "none"
  firmware:
    uefi_code: "C:/Program Files/qemu/share/qemu/OVMF_CODE.fd"
    uefi_vars: "C:/Program Files/qemu/share/qemu/OVMF_VARS.fd"
  boot:
    uefi_kernel_cmdline: "console=ttyS0 root=/dev/vda1 rw init=/sbin/init loglevel=7"
test:
  timeouts:
    boot: 120
    login: 30
  artifacts:
    base_dir: "H:/rustos/tests/qemu/artifacts"
```

## CI Integration

### GitHub Actions

Add to your workflow:

```yaml
- name: Run UEFI Boot ISO Test
  run: |
    cd tests/qemu
    python3 uefi_boot_iso_test.py "${{ steps.iso.outputs.iso_path }}" \
      --timeout 180 \
      --artifacts ../${{ env.ARTIFACT_DIR }} \
      --verbose
```

Or use the shell script:

```yaml
- name: Run UEFI Boot ISO Test (Shell)
  run: |
    chmod +x tests/qemu/uefi_boot_iso_test.sh
    cd tests/qemu
    bash ./uefi_boot_iso_test.sh "${{ steps.iso.outputs.iso_path }}" 180
  env:
    ARTIFACTS_DIR: ${{ github.workspace }}/test-results
```

## Troubleshooting

### OVMF not found

```
ERROR: OVMF_CODE.fd not found.
```

Solution: Install `ovmf` or `edk2-ovmf` package, or set `OVMF_CODE` and `OVMF_VARS` environment variables.

### QEMU acceleration not available

```
WARN: KVM not available, using TCG
```

This is expected on systems without KVM/WHPX/HAXM. TCG (software emulation) will work but is slower.

### Boot timeout

```
ERROR: Login prompt not found within 180s
```

Check the serial log for:
- GRUB menu not appearing → ISO may not have UEFI bootloader
- Kernel panic → Kernel/initramfs issue
- Stuck at "Starting..." → Service dependency issue

### Permission denied on /dev/kvm

On Linux, add user to `kvm` group:
```bash
sudo usermod -aG kvm $USER
# Log out and back in
```

Or run test with TCG (no KVM needed) - the script automatically falls back to TCG.

## Architecture

```
uefi_boot_iso_test.py (Python - Recommended)
├── Load config from qemu-config.yaml
├── Find OVMF firmware
├── Detect accelerator (WHPX/KVM/TCG)
├── Build QEMU command
├── Start QEMU (async subprocess)
├── Monitor serial.log
├── Detect boot progress patterns
├── Detect login prompt patterns
├── Cleanup & save logs to artifacts
└── Return exit code

uefi_boot_iso_test.sh (Shell)
├── Find OVMF firmware
├── Detect accelerator (WHPX/KVM/TCG)
├── Build QEMU command
├── Start QEMU (daemonize + pidfile)
├── Monitor serial.log (polling)
├── Detect boot progress patterns
├── Detect login prompt patterns
├── Cleanup & save logs to artifacts
└── Return exit code

uefi_boot_iso_test.bat (Windows Batch)
├── Find OVMF firmware
├── Detect accelerator (WHPX/HAXM/TCG)
├── Build QEMU command
├── Start QEMU (start command)
├── Monitor serial.log (polling + findstr)
├── Detect boot progress patterns
├── Detect login prompt patterns
├── Cleanup & save logs to artifacts
└── Return exit code

uefi_boot_iso_test.ps1 (PowerShell)
├── Find OVMF firmware
├── Detect accelerator (WHPX/HAXM/TCG)
├── Build QEMU command
├── Start QEMU (Start-Process)
├── Monitor serial.log (polling + Get-Content)
├── Detect boot progress patterns
├── Detect login prompt patterns
├── Cleanup & save logs to artifacts
└── Return exit code
```

## Extending

To add more UEFI-specific checks, modify the patterns in:
- `uefi_boot_iso_test.py`: `boot_patterns` and `login_patterns`
- `uefi_boot_iso_test.sh`: `UEFI_PATTERNS` and `login_patterns`
- `uefi_boot_iso_test.ps1`: `$uefiPatterns` and `$loginPatterns`

Common additions:
- Secure Boot verification
- UEFI variable persistence
- EFI shell access test
- Multiple boot entries test