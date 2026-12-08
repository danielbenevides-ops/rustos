# RUSTOS Performance Benchmark Suite

A comprehensive performance benchmark suite for RUSTOS that measures boot time, package management, memory usage, and disk I/O across different ISO profiles.

## Features

- **Boot Time Benchmarks**: Kernel boot, initramfs, runit stage 1, service startup, login prompt, desktop environment
- **Package Management Benchmarks**: xbps-install (cold/warm cache), xbps-query, xbps-pkgdb, repository sync
- **Memory Usage Benchmarks**: Base system, per-service, desktop environment
- **Disk I/O Benchmarks**: ISO size, install rate, sequential read/write, squashfs compression
- **Network Benchmarks**: dhcpcd lease time, DNS resolution, download/upload throughput
- **CPU Benchmarks**: Build times, compression ratios, SHA256, sysbench
- **Statistical Analysis**: Mean, median, min, max, standard deviation (5 iterations default)
- **Multiple Output Formats**: JSON, CSV, Markdown reports with SVG charts
- **Multi-Profile Testing**: test-minimal, base, desktop, dev profiles
- **Automated Regression Detection**: Compare against Void Linux baselines
- **Void Linux Baseline Comparison**: Pre-defined baseline data for comparison

## Installation

```bash
cd /h/rustos/benchmarks
cargo build --release
```

## Usage

### Run All Benchmarks

```bash
./target/release/rustos-benchmarks.exe all
```

### Run Specific Benchmark Category

```bash
# Boot time benchmarks
./target/release/rustos-benchmarks.exe boot-time

# Package management benchmarks
./target/release/rustos-benchmarks.exe package-mgmt

# Memory usage benchmarks
./target/release/rustos-benchmarks.exe memory-usage

# Disk I/O benchmarks
./target/release/rustos-benchmarks.exe disk-io

# Network benchmarks
./target/release/rustos-benchmarks.exe network

# CPU benchmarks
./target/release/rustos-benchmarks.exe cpu
```

### Run on Specific Profile

```bash
./target/release/rustos-benchmarks.exe all --profile desktop
```

### Custom Configuration

```bash
./target/release/rustos-benchmarks.exe all --config config.toml
```

### Generate Report from Existing Results

```bash
./target/release/rustos-benchmarks.exe report --results-dir /h/rustos/benchmarks/results
```

### List Available Profiles

```bash
./target/release/rustos-benchmarks.exe list-profiles
```

### Regression Detection

```bash
# Run regression detection with default Void Linux baselines (10% tolerance)
./target/release/rustos-benchmarks.exe regression

# Run with custom baseline file and tolerance
./target/release/rustos-benchmarks.exe regression --baseline-file ./baselines.json --tolerance 5.0
```

### Generate Baseline File

```bash
# Generate Void Linux baseline file for customization
./target/release/rustos-benchmarks.exe generate-baselines --output ./void_baselines.json
```

## Configuration

Create a `config.toml` file or use the default:

```toml
[output]
directory = "/h/rustos/benchmarks/results"
json = true
csv = true
markdown = true
charts = true

[qemu]
memory_mb = 4096
cpus = 4
kvm = true
timeout_secs = 300

[benchmarks]
iterations = 5
boot_time = true
package_mgmt = true
memory_usage = true
disk_io = true
```

## Benchmark Details

### Boot Time Benchmarks

Measures time from QEMU start to various milestones:

| Metric | Description |
|--------|-------------|
| `boot_grub` | GRUB bootloader appearance |
| `boot_kernel` | Linux kernel start |
| `boot_initramfs` | Initramfs execution |
| `boot_runit_stage1` | Runit stage 1 init |
| `boot_service_*` | Individual service startup (udevd, dhcpcd, dbus, etc.) |
| `boot_login_prompt` | Login prompt appearance |
| `boot_desktop` | Desktop environment (niri, waybar, foot) |
| `boot_total` | Total boot time |

### Package Management Benchmarks

| Metric | Description |
|--------|-------------|
| `xbps_install_cold_cache` | Install packages with cold repository cache |
| `xbps_install_warm_cache` | Install packages with warm repository cache |
| `xbps_query_list` | List installed packages (`xbps-query -l`) |
| `xbps_query_deps` | Show dependencies (`xbps-query -x`) |
| `xbps_query_search` | Search packages (`xbps-query -s`) |
| `xbps_query_files` | List package files (`xbps-query -f`) |
| `xbps_pkgdb_checks` | Database integrity checks (`xbps-pkgdb -a --checks`) |
| `xbps_pkgdb_fix` | Database fix (`xbps-pkgdb -a -f`) |
| `repo_sync` | Repository synchronization (`xbps-install -S`) |

### Memory Usage Benchmarks

| Metric | Description |
|--------|-------------|
| `memory_base` | Base system memory (runit + udevd + dhcpcd + sshd) |
| `memory_service_*` | Per-service memory usage |
| `memory_desktop` | Desktop environment memory (niri + waybar + foot + pipewire) |

### Disk I/O Benchmarks

| Metric | Description |
|--------|-------------|
| `disk_iso_size` | ISO image size (MB) |
| `disk_install_rate` | Package installation rate (pkgs/sec) |
| `disk_seq_write` | Sequential write time (ms) |
| `disk_seq_read` | Sequential read time (ms) |
| `disk_squashfs_ratio` | SquashFS compression ratio |
| `disk_squashfs_time` | SquashFS creation time (ms) |

### Network Benchmarks

| Metric | Description |
|--------|-------------|
| `network_dhcpcd_lease` | dhcpcd DHCP lease acquisition time (ms) |
| `network_dns_resolution` | DNS resolution time (ms) |
| `network_download_throughput` | Download throughput (Mbps) |
| `network_upload_throughput` | Upload throughput (Mbps) |

### CPU Benchmarks

| Metric | Description |
|--------|-------------|
| `cpu_build_time` | Rust program build time (ms) |
| `cpu_compression_ratio` | zstd compression ratio |
| `cpu_compression_time` | zstd compression time (ms) |
| `cpu_decompression_time` | zstd decompression time (ms) |
| `cpu_sha256_time` | SHA256 hash computation time (ms) |

## Output

Results are saved to the output directory (default: `/h/rustos/benchmarks/results/`):

- `benchmarks_YYYYMMDD_HHMMSS.json` - Complete results with raw data
- `benchmarks.csv` - CSV format for spreadsheet analysis
- `benchmark_report.md` - Human-readable Markdown report
- `charts/` - SVG charts comparing profiles and benchmarks

## Example Report

The Markdown report includes:

1. **Summary Table** - All benchmarks with statistical metrics
2. **Detailed Results** - Per-category, per-profile breakdown
3. **Analysis** - Automated analysis of boot time, package mgmt, memory, disk I/O
4. **Recommendations** - Performance optimization suggestions

## Requirements

- Rust 1.70+
- QEMU with KVM support (Linux) or TCG (Windows/macOS)
- RUSTOS ISO images for test-minimal, base, and desktop profiles
- At least 8GB RAM recommended for desktop profile

## Profiles

| Profile | Description | Packages |
|---------|-------------|----------|
| test-minimal | Minimal test with fixture packages | testpkg |
| base | Base RUSTOS with runit | ~80 packages |
| desktop | Full desktop with niri/waybar/foot | ~150 packages |
| dev | Development profile with build tools | ~250 packages |

## Statistical Rigor

- Each benchmark runs **5 iterations** by default (configurable)
- Reports: mean, median, min, max, standard deviation
- Outlier detection via min/max comparison
- Warm/cold cache separation for package benchmarks

## Integration with CI

```bash
# Run in CI with reduced iterations
./target/release/rustos-benchmarks.exe all --iterations 3 --output-dir ./ci-results

# Check if results meet thresholds (example)
cat ./ci-results/benchmarks.csv | awk -F',' '$4 > 30000 {print "BOOT TIME REGRESSION: " $1}'

# Regression detection in CI
./target/release/rustos-benchmarks.exe regression --tolerance 10.0 --output-dir ./ci-results
```

## Regression Detection

The benchmark suite includes automated regression detection that compares current results against Void Linux baselines:

- **Severity Levels**: Critical (>50%), Major (>20%), Minor (>10%), Tolerable (≤10%)
- **Baseline Sources**: Built-in Void Linux baselines or custom baseline files
- **Output**: JSON report with detailed regression/improvement analysis
- **CI Integration**: Exit code 1 on critical regressions

### Baseline File Format

```json
{
  "profile-name": {
    "profile": "profile-name",
    "benchmarks": {
      "benchmark-name": {
        "name": "benchmark-name",
        "mean": 1000.0,
        "median": 990.0,
        "std_dev": 50.0,
        "unit": "ms"
      }
    }
  }
}
```

## Troubleshooting

### KVM Not Available
```bash
./target/release/rustos-benchmarks.exe all --no-kvm
```

### ISO Not Found
Ensure ISO images exist at the paths specified in config.toml or use `--profile` to select a specific profile.

### Permission Issues
On Windows, run as Administrator for KVM access. On Linux, ensure user is in `kvm` group.

## Extending Benchmarks

Add new benchmark categories by:

1. Create a new module in `src/` (e.g., `src/network.rs`)
2. Implement `run_network_benchmarks()` function
3. Add to `main.rs` command dispatch
4. Update config and CLI options

## License

MIT License - Part of RUSTOS project.