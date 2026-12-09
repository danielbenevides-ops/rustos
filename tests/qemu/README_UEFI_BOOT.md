# UEFI Boot Test for RustOS

This test verifies that the RustOS ISO can boot successfully using UEFI firmware (OVMF) in QEMU.

## Features

- Boots ISO with OVMF UEFI firmware (OVMF_CODE.fd + OVMF_VARS.fd)
- Uses WHPX (Windows Hypervisor Platform) on Windows, KVM on Linux, or TCG fallback
- No admin/root privileges required
- Captures serial console output to log files
- Detects boot progress and login prompt
- Saves artifacts for debugging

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

### Shell Script (Recommended for CI)

```bash
# Basic usage
./tests/qemu/uefi_boot_test.sh /path/to/rustos.iso

# With custom timeout (default: 180s)
./tests/qemu/uefi_boot_test.sh /path/to/rustos.iso 300

# With custom QEMU binary
QEMU_BIN=/usr/bin/qemu-system-x86_64 ./tests/qemu/uefi_boot_test.sh /path/to/rustos.iso

# With custom OVMF paths
OVMF_CODE=/custom/path/OVMF_CODE.fd OVMF_VARS=/custom/path/OVMF_VARS.fd \
  ./tests/qemu/uefi_boot_test.sh /path/to/rustos.iso
```

### Python Script (More Features)

```bash
# Basic usage
python3 tests/qemu/scripts/boot/uefi_boot.py /path/to/rustos.iso

# With options
python3 tests/qemu/scripts/boot/uefi_boot.py /path/to/rustos.iso \
  --timeout 300 \
  --artifacts ./test-results \
  --ovmf-code /custom/OVMF_CODE.fd \
  --ovmf-vars /custom/OVMF_VARS.fd \
  --verbose
```

### Via Parallel Runner

```bash
# Run UEFI boot test with other tests
python3 tests/qemu/parallel_runner.py --iso rustos.iso --tests uefi-boot,login,service

# Run all tests including UEFI boot
python3 tests/qemu/parallel_runner.py --iso rustos.iso --tests all
```

## Output

The test creates logs in:
- `tests/qemu/artifacts/uefi_boot_serial_<timestamp>.log` - Serial console output
- `tests/qemu/artifacts/uefi_boot_<timestamp>.log` - Boot log copy

On failure:
- `tests/qemu/artifacts/uefi_boot_serial_FAILED_<timestamp>.log`
- `tests/qemu/artifacts/uefi_boot_FAILED_<timestamp>.log`
- Screenshot (if ffmpeg available): `screenshots/failure_<timestamp>.png`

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

## CI Integration

### GitHub Actions

Use the provided workflow: `tests/qemu/ci/uefi-boot.yml`

```yaml
# .github/workflows/uefi-boot.yml
# Copy from tests/qemu/ci/uefi-boot.yml
```

### Reusable Workflow

```yaml
jobs:
  uefi-boot:
    uses: ./.github/workflows/uefi-boot-reusable.yml
    with:
      iso_path: rustos.iso
      timeout: '180'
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

Or run test with TCG (no KVM needed):
```bash
# The script automatically falls back to TCG
```

## Architecture

```
uefi_boot_test.sh (shell)          uefi_boot.py (Python)
├── Find OVMF firmware              ├── UefiBootTester class
├── Detect accelerator              │   ├── _detect_accelerator()
├── Build QEMU cmd                  │   ├── build_qemu_cmd()
├── Start QEMU (daemon)             │   ├── run() -> UefiBootResult
├── Monitor serial.log              │   └── _wait_for_boot()
├── Detect login prompt             └── asyncio-based monitoring
└── Cleanup & save logs
```

## Extending

To add more UEFI-specific checks, modify the patterns in:
- `uefi_boot_test.sh`: `UEFI_PATTERNS` and `login_patterns` 
- `uefi_boot.py`: `boot_patterns` and `login_patterns`

Common additions:
- Secure Boot verification
- UEFI variable persistence
- EFI shell access test
- Multiple boot entries test