# RUSTOS Security Hardening Checklist

This checklist covers all security hardening requirements for RUSTOS across six domains.

---

## 1. Kernel Hardening

| ID | Check | Description | Status |
|----|-------|-------------|--------|
| KERNEL-001 | CONFIG_HARDENED_USERCOPY=y | Validates kernel copies between kernel and user space are bounds-checked | ☐ |
| KERNEL-002 | CONFIG_FORTIFY_SOURCE=y | Enables compile-time and run-time buffer overflow detection | ☐ |
| KERNEL-003 | CONFIG_DEBUG_RODATA=y | Marks kernel read-only data as write-protected | ☐ |
| KERNEL-004 | CONFIG_DEBUG_SET_MODULE_RONX=y | Sets module text as read-only, module data as NX | ☐ |
| KERNEL-005 | CONFIG_STRICT_DEVMEM=y | Prevents userspace access to physical memory via /dev/mem | ☐ |
| KERNEL-006 | Secure Boot | Ensures only signed bootloaders and kernels can execute | ☐ |
| KERNEL-007 | KPTI (Kernel Page Table Isolation) | Isolates kernel page tables from user space (Meltdown mitigation) | ☐ |
| KERNEL-008 | Spectre/Meltdown Mitigations | All speculative execution vulnerabilities mitigated | ☐ |
| KERNEL-009 | SLUB_DEBUG and PAGE_POISONING | SLUB allocator validation and page poisoning | ☐ |
| KERNEL-010 | Hardened Usercopy, Refcount, Allocator | CONFIG_REFCOUNT_FULL, CONFIG_KMALLOC_HARDEN, INIT_ON_ALLOC/FREE | ☐ |
| KERNEL-011 | Kernel Lockdown Mode | Prevents root from modifying kernel code or extracting secrets | ☐ |
| KERNEL-012 | Module Signature Enforcement | Requires all kernel modules to be cryptographically signed | ☐ |
| KERNEL-013 | Kexec Verification | Ensures kexec only loads signed kernels | ☐ |

### Kernel Command Line Parameters (Recommended)
```
pti=on
spectre_v2=retpoline
spec_store_bypass_disable=seccomp
lockdown=integrity
module.sig_enforce=1
kernel.sig_enforce=1
kexec_verify=1
hibernate_verify=1
page_poison=1
slab_nomerge
harden_usercopy=on
stackprotector=on
bpf_jit_harden=1
```

### Sysctl Hardening (Recommended)
```
kernel.dmesg_restrict=1
kernel.kptr_restrict=2
kernel.perf_event_paranoid=3
kernel.unprivileged_bpf_disabled=1
kernel.unprivileged_userns_clone=0
kernel.yama.ptrace_scope=2
kernel.sysrq=176
kernel.panic_on_oops=1
kernel.randomize_va_space=2
vm.mmap_min_addr=65536
vm.mmap_rnd_bits=28
vm.mmap_rnd_compat_bits=8
vm.unprivileged_userfaultfd=0
fs.protected_hardlinks=1
fs.protected_symlinks=1
fs.protected_fifos=1
fs.protected_regular=1
net.ipv4.conf.all.accept_redirects=0
net.ipv4.conf.all.send_redirects=0
net.ipv4.conf.all.log_martians=1
net.ipv4.conf.all.rp_filter=1
net.ipv4.tcp_syncookies=1
net.ipv4.tcp_timestamps=0
net.ipv4.icmp_echo_ignore_broadcasts=1
net.ipv4.icmp_ignore_bogus_error_responses=1
net.ipv6.conf.all.accept_redirects=0
net.ipv6.conf.all.router_solicitations=0
net.ipv6.conf.all.forwarding=0
net.core.bpf_jit_harden=1
net.core.bpf_jit_kallsyms=0
```

---

## 2. Userspace Hardening

| ID | Check | Description | Status |
|----|-------|-------------|--------|
| USERSPACE-001 | PIE/PIC for All Binaries | Position Independent Executables enable full ASLR | ☐ |
| USERSPACE-002 | Full RELRO | Makes GOT read-only after relocation | ☐ |
| USERSPACE-003 | FORTIFY_SOURCE=2 | Runtime checks for buffer overflows in string/format functions | ☐ |
| USERSPACE-004 | Stack Protector Strong | Stack canaries to detect stack buffer overflows | ☐ |
| USERSPACE-005 | CET/Shadow Stack | Hardware shadow stack and indirect branch tracking | ☐ |
| USERSPACE-006 | Stack Clash Protection | Prevents stack-pointer manipulation to bypass guard pages | ☐ |
| USERSPACE-007 | Heap Protection | Hardened malloc (abort on corruption, guard pages, jemalloc) | ☐ |

### Compiler Flags (Recommended)
```bash
# Rust
RUSTFLAGS="-C force-frame-pointers=yes -C link-arg=-zrelro -C link-arg=-znow -C link-arg=-znoexecstack -C target-cpu=native"

# GCC/Clang
CFLAGS="-fPIE -fPIC -fstack-protector-strong -D_FORTIFY_SOURCE=2 -O2 -fstack-clash-protection -fcf-protection=full -Wformat -Wformat-security"
CXXFLAGS="${CFLAGS}"
LDFLAGS="-Wl,-z,relro,-z,now,-z,noexecstack,-z,separate-code"
```

---

## 3. Memory Protection

| ID | Check | Description | Status |
|----|-------|-------------|--------|
| MEMORY-001 | W^X Enforcement | Write XOR Execute - no memory pages both writable and executable | ☐ |
| MEMORY-002 | Full ASLR | kernel.randomize_va_space=2, mmap_rnd_bits>=28 | ☐ |
| MEMORY-003 | SELinux/AppArmor Profiles | MAC policies confine services to least privilege | ☐ |
| MEMORY-004 | Landlock Sandboxing | Unprivileged sandboxing for applications | ☐ |
| MEMORY-005 | seccomp-bpf Filters | Restrict system calls available to processes | ☐ |

---

## 4. Network Security

| ID | Check | Description | Status |
|----|-------|-------------|--------|
| NETWORK-001 | nftables Default Deny | Default deny firewall policy blocks all except explicitly allowed | ☐ |
| NETWORK-002 | WireGuard VPN | Modern, fast, secure VPN configured | ☐ |
| NETWORK-003 | DNS over HTTPS/TLS | Encrypted DNS queries (systemd-resolved, unbound, dnscrypt-proxy) | ☐ |
| NETWORK-004 | Certificate Pinning | Prevents MITM via pinned certificates (Expect-CT, CT monitoring) | ☐ |
| NETWORK-005 | Firewall Rules for Services | Explicit allow rules for each listening service port | ☐ |

### nftables Default Deny Example
```bash
table inet filter {
    chain input {
        type filter hook input priority 0; policy drop;
        iif "lo" accept
        ct state established,related accept
        tcp dport { 22, 80, 443 } accept
        ip6 nexthdr icmpv6 icmpv6 type { nd-neighbor-solicit, nd-router-advert, nd-neighbor-advert } accept
    }
    chain forward {
        type filter hook forward priority 0; policy drop;
    }
    chain output {
        type filter hook output priority 0; policy accept;
    }
}
```

---

## 5. Container Security

| ID | Check | Description | Status |
|----|-------|-------------|--------|
| CONTAINER-001 | Rootless Containers | Containers run without root privileges | ☐ |
| CONTAINER-002 | seccomp Profiles | Custom seccomp profiles for all containers | ☐ |
| CONTAINER-003 | Landlock LSM | Unprivileged filesystem sandboxing for containers | ☐ |
| CONTAINER-004 | Cgroup v2 Delegation | Unified hierarchy with proper delegation | ☐ |

### Rootless Container Requirements
```bash
# Kernel
kernel.unprivileged_userns_clone=1

# User namespace ranges
echo "user.max_user_namespaces=28633" > /etc/sysctl.d/99-userns.conf
echo "user.max_pid_namespaces=28633" >> /etc/sysctl.d/99-userns.conf

# Subuid/subgid
echo "root:100000:65536" > /etc/subuid
echo "root:100000:65536" > /etc/subgid
```

---

## 6. Supply Chain Security

| ID | Check | Description | Status |
|----|-------|-------------|--------|
| SUPPLY-001 | Reproducible Builds (SOURCE_DATE_EPOCH) | Identical output from same source | ☐ |
| SUPPLY-002 | Package Signing (GPG) | Cryptographic package signing and verification | ☐ |
| SUPPLY-003 | SBOM Generation (SPDX/CycloneDX) | Software Bill of Materials for all artifacts | ☐ |
| SUPPLY-004 | Reproducible ISO Builds | Verifiable installation media | ☐ |

### Reproducible Build Environment
```bash
# Set deterministic build timestamp
export SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)

# For Rust
export CARGO_BUILD_RUSTFLAGS="--remap-path-prefix=${PWD}=/src"
export RUSTFLAGS="-C force-frame-pointers=yes"

# For C/C++
export CFLAGS="-fdebug-prefix-map=${PWD}=/src -fmacro-prefix-map=${PWD}=/src"
```

---

## Running the Security Audit

### Using the Rust Audit Framework

```rust
use rustos_audit::{SecurityAuditor, AuditorConfig, AuditDomain};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Run full audit
    let config = AuditorConfig::default();
    let auditor = SecurityAuditor::new(config);
    let report = auditor.run()?;
    
    // Print markdown report
    println!("{}", report.to_markdown());
    
    // Save JSON report
    std::fs::write("security-audit-report.json", report.to_json()?)?;
    
    // Check for critical failures
    if !report.critical_findings().is_empty() {
        eprintln!("CRITICAL FAILURES DETECTED!");
        std::process::exit(1);
    }
    
    Ok(())
}
```

### Running Specific Domain Checks

```rust
// Run only kernel hardening checks
let kernel_report = auditor.run_domain(AuditDomain::KernelHardening)?;

// Run only network security checks
let network_report = auditor.run_domain(AuditDomain::NetworkSecurity)?;
```

### CLI Usage (when binary is built)

```bash
# Full audit
rustos-audit --format markdown --output report.md

# Specific domain
rustos-audit --domain kernel --format json

# Verbose output
rustos-audit --verbose

# Fail on high severity
rustos-audit --fail-on-high
```

---

## Compliance Mapping

| Standard | Coverage |
|----------|----------|
| CIS Linux Benchmark | ✅ Kernel, Userspace, Network |
| NIST 800-53 | ✅ All domains |
| NIST 800-190 (Container) | ✅ Container Security |
| SLSA Level 3 | ✅ Supply Chain |
| PCI-DSS | ✅ Network, Memory, Kernel |

---

## Remediation Priority

1. **Critical** (Fix Immediately): KERNEL-001, KERNEL-006, KERNEL-007, KERNEL-008, MEMORY-001, MEMORY-002, SUPPLY-002
2. **High** (Fix Within 24h): KERNEL-002, KERNEL-003, KERNEL-004, KERNEL-005, KERNEL-010, KERNEL-011, KERNEL-012, USERSPACE-001, USERSPACE-002, USERSPACE-003, USERSPACE-004, MEMORY-003, MEMORY-005, NETWORK-001, NETWORK-005, CONTAINER-001, CONTAINER-002, CONTAINER-004, SUPPLY-001, SUPPLY-003
3. **Medium** (Fix Within 1 Week): KERNEL-009, KERNEL-013, USERSPACE-005, USERSPACE-006, USERSPACE-007, MEMORY-004, NETWORK-002, NETWORK-003, NETWORK-004, CONTAINER-003, SUPPLY-004

---

## Verification Commands

```bash
# Kernel config
zcat /proc/config.gz | grep -E "HARDENED_USERCOPY|FORTIFY_SOURCE|DEBUG_RODATA|DEBUG_SET_MODULE_RONX|STRICT_DEVMEM|MODULE_SIG|KEXEC_VERIFY|SLUB_DEBUG|PAGE_POISONING|REFCOUNT_FULL|KMALLOC_HARDEN|INIT_ON_ALLOC|INIT_ON_FREE|ZEROIZE_ON_FREE"

# Sysctl
sysctl -a | grep -E "kernel.dmesg_restrict|kernel.kptr_restrict|kernel.perf_event_paranoid|kernel.unprivileged_bpf_disabled|kernel.unprivileged_userns_clone|kernel.yama.ptrace_scope|kernel.randomize_va_space|vm.mmap_rnd_bits|vm.mmap_rnd_compat_bits|net.ipv4.conf.all.rp_filter|net.ipv4.tcp_syncookies"

# Binary hardening
checksec --file=/usr/bin/sshd
hardening-check /usr/bin/sshd

# ASLR
cat /proc/sys/kernel/randomize_va_space

# Seccomp
grep Seccomp /proc/self/status

# Firewall
nft list ruleset

# Containers
podman info --format "{{.Host.Rootless}}"
podman ps --format "{{.ID}}\t{{.SecurityOpt}}"
```

---

*Generated by RUSTOS Security Audit Framework*