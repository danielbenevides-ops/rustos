# RUSTOS Handbook

## Introduction

**RUSTOS** is a progressive reconstruction of **Void Linux** in Rust, preserving 1:1 functional equivalence while systematically replacing C components with memory-safe Rust implementations.

---

## Project Overview

| Aspect | Details |
|--------|---------|
| **Base Distribution** | Void Linux 20250202-base (x86_64) |
| **Kernel** | Linux 6.12.11_1 (preserved, leveraging Rust-for-Linux) |
| **Init System** | runit (supervision-based, no systemd) |
| **Package Manager** | XBPS (X Binary Package System) |
| **Device Management** | eudev (Gentoo fork of udev) |
| **Libc** | glibc 2.38+ (preserved - do not rewrite) |
| **Target Architecture** | x86_64 (BIOS + UEFI) |

---

## Goals

### Primary Goal (RUSTOS 1.0)
Produce a **functional 1:1 reconstruction** of Void Linux that:
- Boots identically on BIOS and UEFI
- Runs all 27 base services correctly
- Provides full XBPS package management
- Maintains complete Linux ABI compatibility
- Supports all Void Linux hardware configurations

### Secondary Goals
- **Memory Safety**: Eliminate classes of vulnerabilities (buffer overflows, use-after-free, etc.)
- **Maintainability**: Rust's type system enables confident refactoring
- **Performance**: Match or exceed C implementations after optimization phase
- **Future Compatibility**: Build foundation for Windows compatibility layer

### Non-Goals (for 1.0)
- ❌ Radical architectural changes
- ❌ Experimental features altering behavior
- ❌ Replacing glibc, kernel core, Mesa/Vulkan
- ❌ Optimizations that compromise equivalence

---

## Architecture

```mermaid
graph TB
    subgraph APP["Applications"]
        GUI[GUI/Desktop]
        CLI[CLI Tools]
        SERV[System Services]
    end
    
    subgraph LIB["Shared Libraries"]
        GLIBC[glibc 2.38+]
        LIBSTDCPP[libstdc++]
        VULKAN[Vulkan/Mesa]
        WAYLAND[Wayland/DRM]
    end
    
    subgraph USR["Userspace (Rust Reconstruction)"]
        INIT[runit-rs]
        XBPS[xbps-rs]
        UDEV[udev-rs]
        NET[network-rs]
        LOG[logging-rs]
    end
    
    subgraph KERN["Linux Kernel 6.12+ (Rust-for-Linux)"]
        SCHED[Scheduler]
        MEM[Memory Mgmt]
        VFS[VFS]
        NETK[Network Stack]
        DRV[Drivers]
        IPC[IPC]
        SEC[Security]
    end
    
    subgraph HW["Hardware/Firmware"]
        UEFI[UEFI/BIOS]
        ACPI[ACPI]
        PCIE[PCIe]
        USB[USB]
        GPU[GPU]
        STOR[Storage]
    end
    
    APP --> LIB
    APP --> USR
    LIB --> USR
    USR --> KERN
    KERN --> HW
    
    style USR fill:#f9f,stroke:#333,stroke-width:2px
    style KERN fill:#bbf,stroke:#333,stroke-width:2px
```

### Layer Separation Principle

| Layer | Status | Strategy |
|-------|--------|----------|
| **Applications** | Unchanged | Preserve all user-facing tools |
| **Shared Libraries** | Preserved | glibc, libstdc++, Vulkan, Mesa - **do not rewrite** |
| **Userspace Core** | **Reconstruct in Rust** | runit, XBPS, udev, initrd, network tools |
| **Kernel** | Preserve + Rust-for-Linux | Progressive driver/subsystem replacement |
| **Hardware** | Unchanged | Standard firmware interfaces |

---

## Reconstruction Methodology

### Three-Stage Evolution Engine (Never Mixed)

```mermaid
graph LR
    A[Original C Code] --> B[Stage 1: RECONSTRUCTION<br/>Faithful Rust]
    B --> C[Stage 2: AUDIT<br/>5-dimension analysis]
    C --> D[Stage 3: EVOLUTION<br/>Optimized Rust]
    
    B --> E[Tests: Parity with Original]
    C --> F[Reports: Algo, Memory, Concurrency, Arch, Security]
    D --> G[Benchmarks: Must ≥ Faithful]
    
    style B fill:#f9f
    style C fill:#ff9
    style D fill:#9f9
```

| Stage | Purpose | Output Directory |
|-------|---------|------------------|
| **1. RECONSTRUCTION** | Faithful semantic reconstruction preserving all behavior | `rust_faithful/` |
| **2. AUDIT** | Critical analysis of flaws, limitations, optimization opportunities | `audit/` reports |
| **3. EVOLUTION** | Optimized implementation with measured improvements | `rust_optimized/` |

### Approval Gates

```mermaid
graph TD
    A[NOT_ANALYZED] --> B[ANALYZING]
    B --> C[ANALYZED]
    C --> D[FAITHFUL_IMPLEMENTATION]
    D --> E[FUNCTIONAL_TESTED]
    E --> F[SECURITY_AUDITED]
    F --> G[OPTIMIZATION_CANDIDATES]
    G --> H[OPTIMIZED_IMPLEMENTATION]
    H --> I[PERFORMANCE_TESTED]
    I --> J[COMPATIBILITY_TESTED]
    J --> K[APPROVED]
    K --> L[INTEGRATED]
    
    style K fill:#9f9
    style L fill:#9f9
```

**Gate Requirements:**
| Gate | Requirement | Artifact |
|------|-------------|----------|
| Faithful → Tested | Functional parity + error semantics | Test report |
| Tested → Audited | 5-dimension audit complete | Audit reports |
| Audited → Optimized | Hypotheses documented + approved | Hypothesis registry |
| Optimized → Approved | Performance ≥ Faithful + Compatibility ≡ Original | Benchmark + Test matrix |

---

## Component Rewrite Tiers

| Tier | Priority | Components | Rationale |
|------|----------|------------|-----------|
| **1** | High | xbps-rindex, xbps-uhelper, xbps-dgraph, runit, dracut | Small, well-defined, security-critical |
| **2** | Medium | udevd, dhcpcd, iproute2, nftables | Moderate complexity, clear interfaces |
| **3** | Low | shells, coreutils, util-linux | Existing Rust alternatives exist |
| **4** | None | glibc, OpenSSL, Mesa, kernel core | ABI-critical, use upstream |

---

## Current Progress (as of 2026-12-07)

### Completed (Build + Smoke Tested)
| Component | Status | Notes |
|-----------|--------|-------|
| xbps-rindex | ✅ Built | Repository index manager |
| xbps-uhelper | ✅ Built | User helper utilities |
| xbps-create | ✅ Built | Package creation |
| xbps-remove | ✅ Built | Package removal |
| xbps-alternatives | ✅ Built | Alternatives system |
| xbps-checkvers | ✅ Built | Version checking |
| xbps-pkgdb | ✅ Built | Package database tools |
| xbps-reconfigure | ✅ Built | Reconfiguration |

### In Progress
| Component | Status | Progress |
|-----------|--------|----------|
| xbps-install | 🔄 In Progress | ~640 LOC (obj/util layer) |
| xbps-query | 🔄 Started | Main.rs only |

### Queued
| Component | Status |
|-----------|--------|
| xbps-dgraph | ⏳ Queued |
| xbps-fetch | ⏳ Queued |
| runit (runsvdir, runsv, sv, chpst) | ⏳ Queued |
| udevd | ⏳ Queued |
| dhcpcd | ⏳ Queued |
| initramfs (dracut) | ⏳ Queued |

---

## NVIDIA NIM Infrastructure

| Resource | Status |
|----------|--------|
| **NIM Keys** | 9 Active (6 primary + 3 spare) |
| **NIM Proxy** | http://127.0.0.1:8787/v1 |
| **Aggregate Quota** | 324 RPM / 27 concurrent |
| **Models Available** | 28 (including vision, 1M context) |

### Agent Assignments

| Agent | Model | Specialization |
|-------|-------|----------------|
| KERNEL | Kimi K3.1 Pro | 1M context - kernel subsystems |
| MEMORY | Nemotron 3 Ultra | 55B MoE reasoning - MM algorithms |
| PROCESS | Nemotron 3.5 Lightning | Fast - scheduler/IPC/syscalls |
| HARDWARE | Nemotron 3.5 Super VL | Vision - PCIe/USB/GPU specs |
| USERSPACE | StarCoder2-15B | Code completion - XBPS/runit/udev |
| SECURITY | Mistral Large 4 | 1M context - ABI/Wine/Windows |

---

## Documentation Structure

```
documentation/handbook/
├── INTRODUCTION.md          # This file
├── INSTALLATION.md          # ISO creation, installation methods
├── PACKAGE_MANAGEMENT.md    # xbps usage, repositories, templates
├── SYSTEM_ADMINISTRATION.md # runit services, udevd, dhcpcd, networking
├── DESKTOP_ENVIRONMENT.md   # niri configuration, waybar, theming, yamiwall
├── DEVELOPMENT.md           # Building from source, contributing, xbps-src
├── KERNEL_DEVELOPMENT.md    # Rust-for-Linux, kernel modules, config
├── API_REFERENCE.md         # XBPS library API, internal interfaces
├── TROUBLESHOOTING.md       # Common issues, debug procedures
└── MIGRATION.md             # From Void Linux, from other distros
```

---

## Key References

- [RUSTOS 1.0 Specification](../RUSTOS_1.0_SPEC.md) - Binding requirements
- [Architecture Document](../ARCHITECTURE.md) - Technical architecture
- [Methodology](../METHODOLOGY.md) - Evolution Engine process
- [Reconstruction Status](../RECONSTRUCTION_STATUS.md) - Live component tracking
- [Inventory](../research/inventory/INVENTORY.md) - Complete Void component inventory

---

## Quick Start for Developers

### Prerequisites
```bash
# Rust toolchain
rustup install stable
rustup default stable

# OpenSSL (Windows)
winget install ShiningLight.OpenSSL.Dev

# NIM Proxy (for AI delegation)
python ~/.claude/opencode-agent/nim-proxy.py
```

### Build First Component
```bash
cd /h/rustos/reconstruction/xbps-rindex/rust_faithful
cargo check
cargo build --release
./target/release/xbps-rindex.exe --help
```

### Run Tests
```bash
# Create test fixture
mkdir -p analysis/fixture/var/db/xbps

# Test with --rootdir (never touch host!)
xbps-rindex --rootdir analysis/fixture -a test-repo/*.xbps
```

---

## Contributing

1. **Read** [METHODOLOGY.md](../METHODOLOGY.md) - understand the three-stage process
2. **Read** [RUSTOS_1.0_SPEC.md](../RUSTOS_1.0_SPEC.md) - understand 1:1 requirements
3. **Pick** a component from [RECONSTRUCTION_STATUS.md](../RECONSTRUCTION_STATUS.md)
4. **Follow** the reconstruction pattern in `reconstruction/<component>/`
5. **Test** only with `--rootdir` fixtures, never on host
6. **Document** in `analysis/NOTES.md` and update `RECONSTRUCTION_STATUS.md`

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*