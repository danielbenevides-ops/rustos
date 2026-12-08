# RUSTOS QEMU Boot Testing Infrastructure - Summary

## Overview

This directory contains a complete QEMU boot testing infrastructure for RUSTOS ISO images. The infrastructure provides automated testing of ISO boot sequences with verification of kernel, initramfs, init system, services, and desktop components.

## Files Created

### Core Library (`src/`)
| File | Description |
|------|-------------|
| `lib.rs` | Main library exports, includes `boot_test` module |
| `boot_test.rs` | Boot test framework with `TestProfile`, `BootTester`, `TestSuiteResult` |
| `main.rs` | CLI binary (`rustos-qemu-test`) with subcommands |

### Test Profiles (in `boot_test.rs`)
| Profile | Packages | Verification |
|---------|----------|--------------|
| `test-minimal` | 1 | Kernel boot, initramfs, login prompt, basic commands |
| `base` | 23 | All minimal + runit stage 1, udevd, dhcpcd, service checks |
| `desktop` | 49 | All base + niri, waybar, pipewire, seatd, dbus, screenshots |

### Wrapper Scripts
| File | Platform | Description |
|------|----------|-------------|
| `run_boot_test.sh` | Linux/macOS/WSL | Full-featured bash wrapper with colors, env var support |
| `run_boot_test.bat` | Windows | Batch file wrapper for Windows CMD |
| `test_example.ps1` | Windows | PowerShell wrapper with better UX |

### Documentation
| File | Description |
|------|-------------|
| `README.md` | Comprehensive documentation with CI/CD examples |
| `SUMMARY.md` | This file |

## Key Features

### 1. QEMU Configuration
- **Memory**: 2GB default (configurable via `-m/--memory`)
- **CPUs**: 2 default (configurable via `-c/--cpus`)
- **KVM**: Auto-detected on Linux, disabled on Windows
- **CPU**: `host` passthrough for best performance
- **Machine**: `q35` with `accel=kvm:tcg` fallback

### 2. Serial Console Automation
- QMP (QEMU Machine Protocol) for monitor control
- Serial output captured to log file
- Automated key sending via `send-key` QMP command
- Pattern matching for boot verification

### 3. Boot Sequence Verification
```
1. Kernel boot (120s timeout)
2. Initramfs mount
3. runit stage 1 initialization
4. udevd daemon start
5. dhcpcd daemon start  
6. Login prompt appearance (60s timeout)
```

### 4. Command Execution
- Runs test commands via serial console
- Captures output for verification
- Supports expected output patterns
- Configurable timeouts per command

### 5. Desktop Verification (desktop profile)
- niri (Wayland compositor)
- waybar (status bar)
- pipewire (audio/video)
- seatd (seat management)
- dbus (message bus)
- Screenshots via VNC (optional)

### 6. Output Formats
- **JUnit XML** - CI/CD integration (GitHub Actions, GitLab CI, Jenkins, etc.)
- **Text logs** - Human-readable test details
- **Serial logs** - Full QEMU serial console output
- **Screenshots** - PNG format via VNC (optional)

## Usage Examples

### Linux (with KVM) - Recommended
```bash
# Build
cd tests/integration/qemu
cargo build --release --bin rustos-qemu-test

# Run minimal test
./run_boot_test.sh test-minimal rustos-test-minimal.iso

# Run base test with VNC screenshots
./run_boot_test.sh base rustos-base.iso --vnc

# Run desktop test with more resources
./run_boot_test.sh desktop rustos-desktop.iso -m 4096 -c 4 --vnc

# Run all profiles
./run_boot_test.sh all \
  --minimal-iso rustos-test-minimal.iso \
  --base-iso rustos-base.iso \
  --desktop-iso rustos-desktop.iso
```

### Windows (TCG only - slow)
```powershell
# Using PowerShell wrapper
.\test_example.ps1 -Profile test-minimal -IsoPath "C:\isos\rustos-test-minimal.iso"

# Using batch wrapper
run_boot_test.bat test-minimal rustos-test-minimal.iso

# Using binary directly
.\target\release\rustos-qemu-test.exe test-minimal --iso rustos-test-minimal.iso
```

### CI/CD Integration (GitHub Actions)
```yaml
- name: Run QEMU Boot Tests
  run: |
    chmod +x tests/integration/qemu/run_boot_test.sh
    tests/integration/qemu/run_boot_test.sh all \
      --minimal-iso artifacts/rustos-test-minimal.iso \
      --base-iso artifacts/rustos-base.iso \
      --desktop-iso artifacts/rustos-desktop.iso

- name: Upload Test Results
  if: always()
  uses: actions/upload-artifact@v4
  with:
    name: qemu-test-results
    path: test-results/
```

## Windows Limitation (Documented)

> ⚠️ **IMPORTANT**: KVM acceleration is NOT available on Windows hosts.
> 
> On Windows, QEMU falls back to **TCG (Tiny Code Generator)** - software emulation.
> This is significantly slower (10-50x) and may cause test timeouts.
> 
> **For full testing with hardware acceleration, use a Linux host with KVM.**
> 
> **Workarounds for Windows:**
> - Use WSL2 with nested virtualization enabled
> - Use a Linux VM (VirtualBox, VMware, Hyper-V with nested virt)
> - Run tests in CI/CD on Linux runners (GitHub Actions, GitLab CI, etc.)

## Test Output Structure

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

Compatible with:
- GitHub Actions
- GitLab CI
- Jenkins
- Azure DevOps
- CircleCI
- Most other CI/CD systems

## Dependencies

### Runtime
- `qemu-system-x86_64` (with KVM on Linux)
- Linux kernel with KVM module (`/dev/kvm`)

### Build (Rust)
- `qmp` - QEMU Machine Protocol client
- `tokio` - Async runtime
- `async-process` - Process management
- `clap` - CLI parsing
- `tracing` - Logging
- `image` - Screenshot processing
- `serde` - Serialization
- `chrono` - Timestamps

## Extending the Framework

### Adding New Test Commands
Edit `src/boot_test.rs` and add to profile's `test_commands`:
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

Then add CLI variant in `src/main.rs`.

## Verification

The infrastructure was verified by:
1. ✅ Library compiles (`cargo build --release`)
2. ✅ Binary builds (`cargo build --release --bin rustos-qemu-test`)
3. ✅ Unit tests pass (`cargo test --lib`)
4. ✅ CLI help works (`rustos-qemu-test --help`)
5. ✅ KVM check works (`rustos-qemu-test check-kvm`)
6. ✅ Profile listing works (`rustos-qemu-test list-profiles`)
7. ✅ Windows limitation warning displayed correctly

## Next Steps

1. **Generate test ISOs** using `mkiso-rust` for each profile
2. **Run on Linux CI** with KVM for full validation
3. **Add reference screenshots** to `tests/integration/fixtures/` for visual regression testing
4. **Integrate with CI/CD** pipeline for automated testing
5. **Add performance benchmarks** using the existing metrics infrastructure