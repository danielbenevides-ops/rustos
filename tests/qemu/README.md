# QEMU Automated Test Suite for RustOS

This directory contains a comprehensive test suite for testing RustOS ISO images using QEMU on Windows hosts.

## Test Files

| File | Description |
|------|-------------|
| `boot_test.sh` | Boots ISO and waits for login prompt |
| `login_test.sh` | Auto-login as root, runs verification commands |
| `service_test.sh` | Checks runit services (runsvdir, dhcpcd, udevd, dbus) |
| `network_test.sh` | Network connectivity (ping, DNS, HTTP download) |
| `package_test.sh` | XBPS package management (install, query, remove) |
| `screenshot.py` | Capture VM screenshots on failure (ffmpeg + PIL) |
| `log_collector.sh` | Collect dmesg, journalctl, /var/log/* |
| `parallel_runner.py` | Run multiple VMs concurrently |
| `ci_integration.yml` | GitHub Actions workflow with QEMU/KVM |
| `report_generator.py` | Generate HTML/JSON test reports |

## Quick Start

### Prerequisites

**Windows (Git Bash / WSL / MSYS2):**
```bash
# Install QEMU
# Option 1: Chocolatey
choco install qemu

# Option 2: Scoop
scoop install qemu

# Option 3: Manual - download from https://qemu.weilnetz.de/w64/
```

**Linux/macOS:**
```bash
# Ubuntu/Debian
sudo apt-get install qemu-system-x86 qemu-utils ovmf

# Fedora
sudo dnf install qemu-system-x86 qemu-img edk2-ovmf

# macOS (Homebrew)
brew install qemu
```

### Running Individual Tests

```bash
# Make scripts executable
chmod +x tests/qemu/*.sh tests/qemu/*.py

# Boot test (simplest)
./tests/qemu/boot_test.sh rustos.iso 120

# Login test
./tests/qemu/login_test.sh rustos.iso 180

# Service test
./tests/qemu/service_test.sh rustos.iso 180

# Network test
./tests/qemu/network_test.sh rustos.iso 180

# Package test (requires network + storage)
./tests/qemu/package_test.sh rustos.iso 300

# Log collection
./tests/qemu/log_collector.sh rustos.iso ./logs 180
```

### Running Tests in Parallel

```bash
# Run multiple tests concurrently (max 2 VMs)
python3 tests/qemu/parallel_runner.py \
  --iso rustos.iso \
  --tests boot,login,service,network \
  --max-parallel 2 \
  --artifacts ./test-results \
  --output-json ./test-results/results.json \
  --verbose
```

### Capturing Screenshots on Failure

```bash
# Manual screenshot capture
python3 tests/qemu/screenshot.py 5900 ./screenshots --test boot_test --status FAILED

# With QEMU monitor socket (for QMP)
python3 tests/qemu/screenshot.py 5900 ./screenshots --test boot_test --status FAILED --monitor /tmp/qemu-monitor.sock
```

### Generating Reports

```bash
# HTML report
python3 tests/qemu/report_generator.py \
  --input-dir ./test-results \
  --output report.html \
  --format html \
  --title "RustOS QEMU Test Report"

# JSON report
python3 tests/qemu/report_generator.py \
  --input-dir ./test-results \
  --output summary.json \
  --format json

# Markdown report
python3 tests/qemu/report_generator.py \
  --input-dir ./test-results \
  --output report.md \
  --format markdown
```

## CI/CD Integration

### GitHub Actions

Copy `ci_integration.yml` to `.github/workflows/qemu-tests.yml`:

```bash
mkdir -p .github/workflows
cp tests/qemu/ci_integration.yml .github/workflows/qemu-tests.yml
```

The workflow includes:
- ISO detection/building
- Parallel test execution on Ubuntu (KVM)
- Windows-specific tests
- Artifact collection
- HTML/JSON report generation
- Workflow summary

### Reusable Workflow

For use in other repositories:
```yaml
jobs:
  qemu-tests:
    uses: ./.github/workflows/qemu-test-reusable.yml
    with:
      iso_path: "rustos.iso"
      tests: "boot,login,service,network"
      max_parallel: "2"
```

## Configuration

### Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `QEMU_BIN` | `qemu-system-x86_64` | QEMU binary path |
| `SSH_PORT` | `2222` | Base SSH port (incremented per VM) |
| `VNC_PORT` | `5900` | Base VNC port (incremented per VM) |
| `ARTIFACT_DIR` | `./test_artifacts` | Output directory for artifacts |

### Windows Accelerator Detection

The tests automatically detect and use the best available accelerator:
1. **WHPX** (Windows Hypervisor Platform) - preferred on Windows 10+
2. **HAXM** (Intel Hardware Accelerated Execution Manager)
3. **TCG** (Tiny Code Generator) - fallback, multi-threaded

Enable WHPX:
```powershell
# PowerShell as Administrator
Enable-WindowsOptionalFeature -Online -FeatureName "VirtualMachinePlatform"
Enable-WindowsOptionalFeature -Online -FeatureName "Microsoft-Hyper-V-All"
```

## Test Details

### boot_test.sh
- Boots ISO with QEMU
- Waits for login prompt (default 120s)
- Captures serial output
- Takes screenshot on failure

### login_test.sh
- Boots ISO and waits for SSH
- Auto-logins as root via SSH
- Runs: `uname -a`, `ls -la /`, `ps aux`, `df -h`, `free -h`, `ip addr`, `ip route`, `/etc/os-release`
- Verifies root shell access

### service_test.sh
- Checks runit services via `sv status`
- Required services: `runsvdir`, `dhcpcd`, `udevd`, `dbus`
- Optional services: `sshd`, `ntpd`, `cron`, `syslogd`, `acpid`
- Verifies service directories: `/etc/runit/runsvdir/default/`, `/var/service/`, `/etc/sv/`

### network_test.sh
- **Ping tests**: 8.8.8.8, 1.1.1.1, 9.9.9.9
- **DNS tests**: google.com, github.com, archive.org (getent/nslookup/dig)
- **HTTP tests**: httpbin.org/get, example.com, github.com (curl/wget)
- Reports pass/fail for each category

### package_test.sh
- Verifies `xbps-install`, `xbps-query`, `xbps-remove`, `xbps-reconfigure`
- Tests package installation: `hello`, `nano`, `curl`, `wget`
- Tests package removal
- Tests package hold/unhold, orphan removal, file ownership query

### log_collector.sh
Collects comprehensive logs:
- **Kernel**: dmesg (full, errors/warnings)
- **Journal**: boot, errors, per-service (dhcpcd, udevd, dbus, sshd)
- **Runit**: service status, log files
- **/var/log/***: messages, syslog, auth.log, kern.log, etc.
- **System**: uname, os-release, proc/* info, lspci, lsusb, meminfo, cpuinfo
- **Network**: ip addr/route/link, resolv.conf, netstat/ss, firewall
- **Processes**: ps aux, pstree, top
- **Services**: systemctl/rc-status/sv status
- **Packages**: xbps installed, repos, logs
- **Hardware**: dmesg hardware, DMI, lscpu
- **Boot**: grub/loader config, efibootmgr
- **Crashes**: coredumpctl, /var/crash

### parallel_runner.py
- Runs multiple test VMs concurrently
- Configurable max parallelism (default: 2)
- Port management (VNC/SSH per instance)
- Artifact collection per test
- JSON and JUnit XML output
- Graceful shutdown on Ctrl+C

### screenshot.py
Multiple capture methods (tried in order):
1. **QEMU Monitor (QMP)** - via Unix socket, highest quality
2. **ffmpeg VNC** - captures from VNC display
3. **PIL + vncdotool** - Python VNC client
- Adds metadata overlay (test name, timestamp, status, details)
- Outputs PNG with timestamp

### report_generator.py
- Parses multiple result formats:
  - parallel_runner.py JSON
  - JUnit XML
  - Raw log directories
- Output formats: HTML, JSON, Markdown
- HTML includes: summary cards, collapsible suites, status badges, artifact links
- Auto-expands failed tests

## Troubleshooting

### QEMU fails to start
```bash
# Check QEMU version
qemu-system-x86_64 --version

# Check accelerators
qemu-system-x86_64 -accel help

# Test KVM (Linux)
ls -la /dev/kvm
```

### SSH connection refused
- Ensure ISO has SSH server enabled
- Check `/etc/ssh/sshd_config` allows root login
- Verify network: `ip addr` inside VM
- Increase timeout: `./test.sh iso 300`

### Tests hang/timeout
- Check serial output for kernel panics
- Increase timeout values
- Capture screenshot to see VM state:
  ```bash
  python3 screenshot.py 5900 ./shots --test hang_test --status FAILED
  ```

### No ISO found
```bash
# Build ISO first (customize for your build system)
# cargo build --release --target x86_64-unknown-none
# ./mkiso.sh
```

## Extending Tests

### Adding a New Test

1. Create `new_test.sh` in `tests/qemu/`
2. Follow the pattern: accept ISO path and timeout as arguments
3. Use environment variables: `QEMU_BIN`, `SSH_PORT`, `VNC_PORT`
4. Add to `BUILTIN_TESTS` in `parallel_runner.py`
5. Add to CI workflow matrix

### Custom Test Script Template

```bash
#!/bin/bash
# new_test.sh - Description
set -euo pipefail

ISO_PATH="${1:-}"
TIMEOUT="${2:-180}"
QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
SSH_PORT="${SSH_PORT:-2222}"
VNC_PORT="${VNC_PORT:-5900}"

# ... accelerator detection ...

# ... start QEMU ...

# ... wait for SSH ...

# ... run test commands via SSH ...

# ... collect results ...

# Exit 0 for pass, non-zero for fail
```

## License

Part of RustOS project. See main repository for license.