# RUSTOS QEMU Boot Testing Infrastructure

This directory contains the QEMU boot testing infrastructure for RUSTOS ISO images.

## Overview

The testing infrastructure provides:

1. **Rust library** (`rustos-qemu-controller`) - QEMU control via QMP (QEMU Machine Protocol)
2. **Boot test framework** - Automated boot verification and command execution
3. **Test profiles** - Predefined test configurations for different ISO profiles
4. **JUnit XML output** - CI/CD integration support
5. **Shell wrapper** - Easy-to-use script for running tests

## Architecture

```
tests/integration/qemu/
├── Cargo.toml              # Rust package configuration
├── run_boot_test.sh        # Shell wrapper script
├── README.md               # This file
└── src/
    ├── lib.rs              # Main library exports
    ├── main.rs             # CLI binary entry point
    └── boot_test.rs        # Boot test framework
```

## Requirements

### Linux Host (Recommended)
- **QEMU** with KVM support (`qemu-system-x86_64`, `qemu-kvm`)
- **KVM kernel module** loaded (`/dev/kvm` accessible)
- **Rust** toolchain (for building the test binary)
- User in `kvm` group: `sudo usermod -aG kvm $USER`

### Windows Host (Limited)
> ⚠️ **IMPORTANT LIMITATION**: KVM acceleration is NOT available on Windows.
> 
> On Windows, QEMU falls back to **TCG (Tiny Code Generator)** - software emulation.
> This is significantly slower (10-50x) and may cause test timeouts.
> 
> For full testing with hardware acceleration, use a Linux host with KVM.
> 
> **Workarounds for Windows:**
> - Use WSL2 with nested virtualization enabled
> - Use a Linux VM (VirtualBox, VMware, Hyper-V with nested virt)
> - Run tests in CI/CD on Linux runners (GitHub Actions, GitLab CI, etc.)

## Installation

### Linux (Ubuntu/Debian)
```bash
sudo apt-get update
sudo apt-get install qemu-system-x86_64 qemu-kvm libvirt-daemon-system
sudo usermod -aG kvm $USER
# Log out and back in for group changes
```

### Linux (Fedora/RHEL)
```bash
sudo dnf install qemu-kvm libvirt
sudo usermod -aG kvm $USER
```

### Windows
```powershell
# Install QEMU via Chocolatey
choco install qemu

# Or download from https://qemu.weilnetz.de/w64/
```

### Rust Toolchain
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

## Building

```bash
cd tests/integration/qemu
cargo build --release --bin rustos-qemu-test
```

The binary will be at `target/release/rustos-qemu-test`.

## Test Profiles

### test-minimal (1 package)
Minimal verification that the ISO boots.
- Verifies: kernel boot, initramfs, login prompt
- Runs: `uname -a`, `ls /`, `xbps-query -l`

### base (23 packages)
Base RUSTOS system with runit init.
- Verifies: kernel boot, initramfs, runit stage 1, udevd, dhcpcd, login prompt
- Runs: All minimal tests + `rc-status`, process checks for udevd/dhcpcd

### desktop (49 packages)
Full desktop environment with niri, waybar, foot, yamiwall.
- Verifies: All base tests + desktop components (niri, waybar, pipewire, seatd, dbus)
- Captures screenshots via VNC (optional)

## Usage

### Using the Shell Wrapper (Recommended)

```bash
# Make executable
chmod +x run_boot_test.sh

# Run minimal test
./run_boot_test.sh test-minimal rustos-test-minimal.iso

# Run base test with VNC for screenshots
./run_boot_test.sh base rustos-base.iso --vnc

# Run desktop test with more resources
./run_boot_test.sh desktop rustos-desktop.iso -m 4096 -c 4 --vnc

# Run all profiles
./run_boot_test.sh all \
  --minimal-iso rustos-test-minimal.iso \
  --base-iso rustos-base.iso \
  --desktop-iso rustos-desktop.iso
```

### Using the Binary Directly

```bash
# Build first
cargo build --release --bin rustos-qemu-test

# Run test-minimal
./target/release/rustos-qemu-test test-minimal --iso rustos-test-minimal.iso

# Run base with custom settings
./target/release/rustos-qemu-test base --iso rustos-base.iso --memory 4096 --cpus 4 --vnc

# Run desktop
./target/release/rustos-qemu-test desktop --iso rustos-desktop.iso

# Check KVM availability
./target/release/rustos-qemu-test check-kvm

# List available profiles
./target/release/rustos-qemu-test list-profiles
```

### Environment Variables

```bash
export RUSTOS_QEMU_MEMORY=4096      # Default memory in MB
export RUSTOS_QEMU_CPUS=4           # Default CPU count
export RUSTOS_QEMU_NO_KVM=1         # Disable KVM (force TCG)
export RUSTOS_QEMU_VNC=1            # Enable VNC by default
export RUSTOS_TEST_OUTPUT=/path/to/results  # Default output directory
```

## Output

Each test run creates a profile-specific directory under the output directory:

```
test-results/
├── test-minimal/
│   ├── junit-test-minimal.xml    # JUnit XML for CI
│   ├── test-test-minimal.log     # Detailed test log
│   ├── serial-<uuid>.log         # QEMU serial output
│   └── <uuid>-final.png          # Screenshot (if VNC enabled)
├── base/
│   ├── junit-base.xml
│   ├── test-base.log
│   ├── serial-<uuid>.log
│   └── <uuid>-final.png
├── desktop/
│   ├── junit-desktop.xml
│   ├── test-desktop.log
│   ├── serial-<uuid>.log
│   └── <uuid>-final.png
└── junit-combined.xml            # Combined results (for 'all' profile)
```

## JUnit XML Format

The JUnit XML output is compatible with:
- GitHub Actions
- GitLab CI
- Jenkins
- Azure DevOps
- CircleCI
- Most other CI/CD systems

Example integration with GitHub Actions:

```yaml
- name: Run RUSTOS Boot Tests
  run: |
    chmod +x tests/integration/qemu/run_boot_test.sh
    tests/integration/qemu/run_boot_test.sh all \
      --minimal-iso artifacts/rustos-test-minimal.iso \
      --base-iso artifacts/rustos-base.iso \
      --desktop-iso artifacts/rustos-desktop.iso

- name: Publish Test Results
  uses: actions/upload-artifact@v4
  if: always()
  with:
    name: qemu-test-results
    path: test-results/
```

## Test Verification Details

The test framework verifies the following boot sequence:

1. **Kernel Boot** - QEMU starts, kernel loads
2. **Initramfs** - Initial ramdisk mounts root filesystem
3. **runit Stage 1** - Init system starts (`runit stage 1` message)
4. **udevd** - Device manager daemon starts
5. **dhcpcd** - DHCP client daemon starts
6. **Login Prompt** - Console login appears (`login:` or `RUSTOS login:`)

For desktop profile, additionally verifies:
- niri (Wayland compositor)
- waybar (status bar)
- pipewire (audio/video)
- seatd (seat management)
- dbus (message bus)

## Troubleshooting

### "KVM not available" / "Permission denied"
```bash
# Check KVM
ls -la /dev/kvm

# Add user to kvm group
sudo usermod -aG kvm $USER
# Log out and back in

# Or run with sudo (not recommended for CI)
sudo ./run_boot_test.sh ...
```

### Test timeouts
- Increase timeout in test profile (default 120s for boot)
- Use more memory/CPUs: `-m 4096 -c 4`
- Ensure host isn't under heavy load

### "QEMU: command not found"
```bash
# Install QEMU
sudo apt-get install qemu-system-x86_64

# Verify
qemu-system-x86_64 --version
```

### Windows: Very slow / tests fail
- This is expected without KVM
- Use WSL2 with: `wsl --set-version Ubuntu 2` (requires Windows 10 2004+)
- Enable nested virtualization in Hyper-V VM settings
- Best: Run on Linux CI runners

## CI/CD Integration

### GitHub Actions Example

```yaml
name: RUSTOS QEMU Boot Tests

on: [push, pull_request]

jobs:
  qemu-test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Install QEMU
        run: |
          sudo apt-get update
          sudo apt-get install -y qemu-system-x86_64 qemu-kvm
          
      - name: Setup Rust
        uses: actions/setup-rust@v1
        
      - name: Build test binary
        run: |
          cd tests/integration/qemu
          cargo build --release --bin rustos-qemu-test
          
      - name: Download ISO artifacts
        uses: actions/download-artifact@v4
        with:
          path: artifacts
          
      - name: Run boot tests
        run: |
          chmod +x tests/integration/qemu/run_boot_test.sh
          tests/integration/qemu/run_boot_test.sh all \
            --minimal-iso artifacts/rustos-test-minimal.iso \
            --base-iso artifacts/rustos-base.iso \
            --desktop-iso artifacts/rustos-desktop.iso
            
      - name: Upload test results
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: qemu-test-results
          path: test-results/
```

## Development

### Adding New Test Commands

Edit `src/boot_test.rs` and add commands to the profile's `test_commands`:

```rust
TestCommand {
    command: "your-command".to_string(),
    expected_output: Some("expected-pattern"),
    timeout_secs: 30,
}
```

### Adding New Profiles

Add a new constructor to `TestProfile` in `src/boot_test.rs`:

```rust
pub fn my_profile(iso_path: PathBuf) -> Self {
    Self {
        name: "my-profile".to_string(),
        description: "My custom profile".to_string(),
        iso_path,
        expected_packages: 10,
        verify_desktop: false,
        test_commands: vec![...],
    }
}
```

Then add a CLI variant in `src/main.rs`.

## License

Part of RUSTOS project. See root LICENSE file.