# RustOS Security Audit Framework

A comprehensive security auditing framework for Linux systems, designed to assess kernel hardening, userspace hardening, memory protection, network security, container security, and supply chain security.

## Features

### 1. Kernel Hardening Checks
- CONFIG_HARDENED_USERCOPY
- KPTI (Kernel Page Table Isolation)
- Kernel Lockdown Mode
- CONFIG_DEBUG_RODATA
- CONFIG_DEBUG_SET_MODULE_RONX
- CONFIG_STRICT_DEVMEM
- CONFIG_SECURITY_DMESG_RESTRICT
- CONFIG_FORTIFY_SOURCE (kernel)
- CONFIG_STACKPROTECTOR_STRONG
- CONFIG_REFCOUNT_FULL
- CONFIG_DEBUG_CREDENTIALS
- SELinux/AppArmor/Landlock/Seccomp enabled
- Module signature verification
- KASLR (Kernel ASLR)

### 2. Userspace Hardening Checks
- PIE (Position Independent Executable)
- RELRO (Full/Partial)
- FORTIFY_SOURCE
- Stack Smashing Protector (SSP)
- CET (Control-flow Enforcement Technology)
- BIND_NOW
- NX Bit enforcement
- ASLR configuration
- Hardened memory allocators
- Binary hardening summary (checksec)

### 3. Memory Protection Checks
- W^X (Write XOR Execute) enforcement
- ASLR comprehensive verification
- SELinux status and configuration
- AppArmor status and profiles
- Landlock LSM support
- Seccomp-bpf support and usage
- Memory Protection Keys (pkeys)
- KPTI runtime verification
- Spectre/Meltdown mitigations
- User namespace restrictions
- vm.mmap_min_addr
- CPU memory protection features (SMEP, SMAP, UMIP, PKU)
- Hardware memory encryption (SME/SEV/TME)
- Slab allocator hardening

### 4. Network Security Checks
- nftables firewall configuration
- WireGuard VPN configuration
- DNS over HTTPS/TLS (DoH/DoT)
- Certificate pinning and validation
- SSH hardening
- TLS configuration
- Open ports and services
- Network namespace isolation
- IPv6 security settings
- Network Time Security (NTS)
- TCP/IP stack hardening
- Firewall default deny policy

### 5. Container Security Checks
- Rootless container runtime
- Container seccomp profiles
- Container Landlock support
- Cgroups v2 unified hierarchy
- Container user namespace mapping
- Container image verification
- Container runtime security (Docker, containerd, CRI-O, Podman)
- Container capabilities
- Container network policies
- Read-only root filesystem
- Container resource limits
- Container security scanning

### 6. Supply Chain Security Checks
- Reproducible builds verification
- Software Bill of Materials (SBOM) generation
- Package signing and verification
- Dependency pinning and integrity
- Build environment isolation
- Provenance and attestation (SLSA, in-toto, sigstore)
- Registry and repository security
- CI/CD pipeline security
- Artifact integrity verification
- Dependency vulnerability scanning

### 7. Automated Scanner
- Parallel check execution
- JSON, Markdown, HTML, CSV, SARIF, JUnit output
- Configurable severity thresholds
- Category filtering
- Check inclusion/exclusion

### 8. Remediation Suggestions
- Step-by-step remediation for each finding
- Configuration changes with current/recommended values
- Command templates
- Risk level and effort estimation
- Reboot requirements

### 9. CVE Database Integration
- NVD (National Vulnerability Database) sync
- OSV (Open Source Vulnerabilities) sync
- Local SQLite database
- CVE matching to findings
- Package-based CVE lookup

### 10. Compliance Reporting
- CIS Benchmarks
- STIG (Security Technical Implementation Guides)
- NIST 800-53
- Automated control mapping
- Compliance score calculation
- Detailed control reports

## Installation

```bash
# From source
cargo install --path .

# Or build locally
cargo build --release
./target/release/rustos-audit
```

## Quick Start

```bash
# Run full audit
rustos-audit run

# Run with specific categories
rustos-audit run --category kernel_hardening --category network_security

# Run with compliance reporting
rustos-audit run --compliance cis --compliance stig

# Generate specific output formats
rustos-audit run --format json --format markdown --format html

# Update CVE database
rustos-audit update-cve

# Generate compliance report for specific framework
rustos-audit compliance cis

# List available checks
rustos-audit list-checks --by-category
```

## Configuration

Create a `config.toml` file:

```toml
categories = [
    "kernel_hardening",
    "userspace_hardening",
    "memory_protection",
    "network_security",
    "container_security",
    "supply_chain",
    "compliance",
]

severity_threshold = "info"
output_formats = ["json", "markdown", "html"]
output_dir = "./audit-reports"
parallel = true
compliance_frameworks = ["cis", "stig"]
timeout_secs = 300
```

Or generate default config:
```bash
rustos-audit config generate --output config.toml
```

## Output Formats

### JSON
Structured data for programmatic processing and SIEM integration.

### Markdown
Human-readable report with detailed findings, evidence, and remediation.

### HTML
Interactive web report with color-coded severity and collapsible sections.

### CSV
Spreadsheet-compatible format for tracking and analysis.

### SARIF
Static Analysis Results Interchange Format for IDE and CI/CD integration.

### JUnit
Test results format for CI/CD pipelines.

## Daemon Mode

Run continuous auditing with scheduled intervals:

```bash
rustos-audit-daemon
```

Configures:
- Audit interval: 1 hour (default)
- CVE database update: 6 hours (default)
- Automatic alerting on critical/high findings

## Requirements

- Linux kernel 4.15+
- Root privileges (for most checks)
- Rust 1.70+ (for building)
- Optional: `checksec`, `diffoscope`, `syft`, `cosign`, `trivy` for enhanced checks

## Compliance Frameworks

| Framework | Controls | Description |
|-----------|----------|-------------|
| CIS | 50+ | Center for Internet Security Benchmarks |
| STIG | 50+ | DoD Security Technical Implementation Guides |
| NIST 800-53 | 25+ | NIST Security and Privacy Controls |

## Extending Checks

Add new checks in `src/checks/`:

```rust
Check {
    id: "CUSTOM-001",
    name: "Custom Check",
    category: CheckCategory::KernelHardening,
    severity: Severity::High,
    description: "Description of check",
    references: vec![],
    compliance_refs: vec![],
    run: my_check_function,
}
```

Register in `src/checks/mod.rs`.

## CI/CD Integration

### GitHub Actions
```yaml
- name: Security Audit
  run: |
    cargo install rustos-audit
    rustos-audit run --format sarif --output-dir ./reports
    
- name: Upload SARIF
  uses: github/codeql-action/upload-sarif@v2
  with:
    sarif_file: ./reports/audit.sarif
```

### GitLab CI
```yaml
security_audit:
  script:
    - cargo install rustos-audit
    - rustos-audit run --format junit --output-dir ./reports
  artifacts:
    reports:
      junit: reports/audit.xml
```

## License

MIT OR Apache-2.0

## Contributing

1. Fork the repository
2. Create a feature branch
3. Add your checks/tests
4. Submit a pull request

## Support

- Issues: https://github.com/rustos/security-audit/issues
- Documentation: https://github.com/rustos/security-audit/wiki