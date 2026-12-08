# RUSTOS Integration Tests

This directory contains the integration testing framework for RUSTOS, including:

- **QEMU Controller** (`qemu/`) - Rust library for controlling QEMU VMs via QMP
- **Test Runner** (`src/`) - Main test binary with multiple test suites
- **Benchmarks** (`benchmarks/`) - Performance benchmarking tools
- **GitHub Actions** (`.github/workflows/`) - CI/CD pipelines

## Structure

```
tests/integration/
├── qemu/                    # QEMU controller library
│   ├── Cargo.toml
│   └── src/
│       └── lib.rs           # QemuInstance, QemuConfig, VM lifecycle
├── benchmarks/              # Performance benchmarks
│   ├── Cargo.toml
│   └── src/
│       └── main.rs          # Benchmark runner (boot time, package install, memory, disk I/O)
├── src/                     # Main test runner
│   ├── main.rs              # CLI entry point
│   ├── lib.rs               # Public exports
│   ├── types.rs             # TestContext, TestResult
│   ├── boot.rs              # Boot tests (kernel → initramfs → runit → login)
│   ├── xbps.rs              # XBPS package manager tests
│   ├── network.rs           # Network tests (DHCP, DNS, HTTP/HTTPS)
│   └── desktop.rs           # Desktop tests (niri, waybar, foot, yamiwall)
├── fixtures/                # Test fixtures (reference screenshots, etc.)
├── Cargo.toml               # Workspace configuration
└── README.md                # This file
```

## Building

```bash
# Build test runner
cd tests/integration
cargo build --release

# Build benchmarks
cd tests/integration/benchmarks
cargo build --release
```

## Running Tests

```bash
# Run all integration tests
./target/release/rustos-integration-tests \
  --iso-path /path/to/rustos.iso \
  --output-dir /tmp/test-results \
  all

# Run specific test suite
./target/release/rustos-integration-tests \
  --iso-path /path/to/rustos.iso \
  boot

# List available tests
./target/release/rustos-integration-tests list
```

### Test Suites

| Suite | Description |
|-------|-------------|
| `boot` | Kernel → initramfs → runit → login prompt |
| `xbps` | Install, remove, query, reconfigure packages |
| `desktop` | niri, waybar, foot, yamiwall |
| `network` | DHCP, DNS, HTTP/HTTPS |
| `persistence` | Reboot, verify state |

### Options

- `--iso-path` - Path to RUSTOS ISO (required)
- `--output-dir` - Output directory for logs, screenshots, JUnit XML
- `--kvm` - Enable KVM acceleration (default: true)
- `--memory-mb` - VM memory in MB (default: 2048)
- `--cpus` - Number of vCPUs (default: 2)
- `--boot-timeout-secs` - Boot timeout (default: 120)
- `--test-timeout-secs` - Test timeout (default: 300)

## Running Benchmarks

```bash
# Run all benchmarks (5 iterations each)
./target/release/rustos-benchmarks \
  --iso-path /path/to/rustos.iso \
  --output-dir /tmp/benchmarks \
  --iterations 5 \
  all

# Run specific benchmark
./target/release/rustos-benchmarks \
  --iso-path /path/to/rustos.iso \
  boot-time
```

### Benchmarks

| Benchmark | Description |
|-----------|-------------|
| `boot-time` | Time from QEMU start to login prompt |
| `package-install` | Time to sync repos and install a package |
| `memory-usage` | VM memory consumption at idle |
| `disk-io` | Disk read/write throughput (dd) |

Results are saved as JSON and CSV in the output directory.

## CI/CD

GitHub Actions workflows are in `.github/workflows/`:

- `integration-tests.yml` - Runs on push/PR/schedule, executes all test suites
- `benchmarks.yml` - Runs weekly, executes performance benchmarks

Artifacts uploaded:
- JUnit XML test reports
- Serial console logs
- Screenshots (desktop tests)
- Benchmark results (JSON, CSV, markdown report)

## QEMU Controller Library

The `rustos-qemu-controller` crate provides:

- `QemuInstance` - High-level VM lifecycle management
- `QemuConfig` - VM configuration (memory, CPUs, disks, network)
- QMP monitor connection for VM control
- Serial console capture
- Screenshot capture (PPM/PNG) with comparison
- Performance metrics collection

### Example Usage

```rust
use rustos_qemu_controller::{QemuConfig, QemuInstance};
use std::path::PathBuf;

let config = QemuConfig {
    memory_mb: 2048,
    cpus: 2,
    kvm: true,
    ..Default::default()
};

let mut qemu = QemuInstance::spawn(
    &PathBuf::from("/path/to/rustos.iso"),
    config,
    PathBuf::from("/tmp/screenshots"),
).await?;

qemu.wait_for_boot(120).await?;
qemu.wait_for_login_prompt(60).await?;

// Execute commands via serial console
let output = qemu.execute_command("root\n", 10).await?;
let output = qemu.execute_command("xbps-install -S\n", 60).await?;

// Take screenshot
let screenshot = qemu.screenshot_png("desktop").await?;

// Compare with reference
let matches = qemu.compare_screenshot("desktop", &PathBuf::from("fixtures/desktop.png"), 0.05).await?;

qemu.shutdown().await?;
```

## Test Output

Each test produces:
- **JUnit XML** - `junit-results.xml` for CI integration
- **Serial logs** - Full console output in `serial-<uuid>.log`
- **Screenshots** - PNG files for desktop tests
- **Console summary** - Pass/fail table with timings

## Requirements

- QEMU (qemu-system-x86_64) with KVM support
- Linux host (for KVM)
- RUSTOS ISO image
- Network access (for network tests)

## License

Part of RUSTOS project.