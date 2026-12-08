# RUSTOS 1.0 — Strict 1:1 Void Linux Reconstruction

## Primary Objective

The first version of RUSTOS shall be a **functional 1:1 reconstruction of Void Linux**.

The goal is to preserve the experience, functionality, compatibility, and behavior of Void Linux, progressively replacing its implementations with equivalents developed in Rust.

**In this first version, do NOT prioritize:**
- Radical architectural changes
- Experimental features
- Optimizations that alter original behavior

**Absolute priority: Functional equivalence.**

---

## 24.1 Definition of 1:1

RUSTOS 1.0 must preserve:

| Subsystem | Requirement |
|-----------|-------------|
| Boot process | Identical initialization sequence |
| Shutdown/Reboot | Clean termination, proper ordering |
| Process Management | Same scheduler behavior, signals, IPC |
| Memory Management | Same allocator behavior, OOM handling |
| User Management | Identical UID/GID, authentication, sudo |
| Permissions | DAC, capabilities, MAC (AppArmor) identical |
| Filesystem | Same hierarchy, mount behavior, fsck |
| Device Management | udev/eudev behavior, hotplug, permissions |
| Network | Same stack, interfaces, firewall, DNS |
| Audio | PulseAudio/PipeWire, ALSA compatibility |
| Video | DRM/KMS, Wayland, X11 compatibility |
| GUI | Desktop environment parity |
| Terminal | VT, PTY, shell behavior |
| Service Management | runit supervision, dependencies, logging |
| Package Management | XBPS install/query/remove/reconfigure |
| Updates | Atomic transactions, rollback capability |
| Installation | void-installer workflow |
| System Recovery | Single-user, emergency shell |
| Linux App Compatibility | ELF, glibc, VDSO, syscall ABI |
| Hardware Compatibility | All Void-supported devices |

**Not sufficient**: Boot and show a desktop.

**Required**: Usable as a conventional Void Linux installation.

---

## 24.2 File Correspondence

Each source file selected for reconstruction must have a corresponding Rust implementation.

```
original/
├── component_a.c
├── component_b.c
├── component_c.c

rust/
├── component_a.rs
├── component_b.rs
├── component_c.rs
```

### Manifest Requirement
Every correspondence must be registered in a **reconstruction manifest**.

### Architectural Exceptions
If a file cannot be converted 1:1 due to architectural reasons:
- Document the justification
- Map responsibilities explicitly
- No forced artificial mapping

### Non-Code Assets
- Binary files, images, docs, firmware, static data → **NOT required** to convert
- Scripts & config files → Analyze individually; preserve when reimplementation offers no benefit or compromises compatibility

---

## 24.3 Kernel Preservation

**RUSTOS 1.0 continues using the Linux kernel.**

- Leverage **Rust-for-Linux** for kernel-space components
- Do NOT replace kernel with independent kernel
- Do NOT remove subsystems needed for compatibility
- Component replacements must preserve existing Linux interfaces

---

## 24.4 Void Ecosystem Preservation

Initially preserve (with Rust equivalents developed in parallel):

| Component | Preservation Strategy |
|-----------|----------------------|
| XBPS | Original available until Rust replacement approved |
| runit | Original available until Rust replacement approved |
| glibc | **DO NOT REWRITE** - preserve as-is |
| Linux ABI | Full compatibility required |
| POSIX | Full compliance required |
| Filesystem hierarchy | FHS + Void conventions |
| Directory structure | Identical |
| Config formats | Identical (INI, shell, etc.) |
| Repositories & packages | Same .xbps format, same repos |
| Boot mechanisms | GRUB2, ISOLINUX, dracut |
| Admin tools | Preserve CLI interfaces |

---

## 24.5 Substitution Strategy

For EACH component, execute this 10-step process:

1. **Inventory** the original component
2. **Obtain** exact source code (matching installed version)
3. **Analyze** all dependencies (build + runtime)
4. **Create** Rust implementation (faithful reconstruction)
5. **Execute** unit tests
6. **Execute** integration tests
7. **Compare** behavior (functional equivalence)
8. **Test** compatibility (packages, configs, scripts)
9. **Test** failure modes & recovery
10. **Approve** substitution

**Gate**: If ANY critical test fails → KEEP original implementation.

---

## 24.6 First ISO Requirements

Produce an initial ISO capable of:

- [ ] Boot on BIOS and UEFI (per Void reference support)
- [ ] Run in virtual machines (QEMU, VirtualBox, VMware)
- [ ] Hardware detection (PCI, USB, CPU, GPU, storage, network)
- [ ] Terminal access (VT, serial, SSH)
- [ ] Network configuration (DHCP, static, WiFi)
- [ ] Filesystem mounting (ext4, btrfs, xfs, f2fs, vfat, etc.)
- [ ] System installation (void-installer workflow)
- [ ] Service initialization (runit supervision tree)
- [ ] Linux application execution (ELF binaries, glibc)
- [ ] Clean shutdown and reboot

**Preserve expected behavior of original Void Linux ISO.**

**Reference**: Use a specific Void ISO version as reference, record exact version.

**Rule**: Never replace the original ISO during development.

---

## 24.7 Approval Criteria

Version 1.0 is "equivalent" only when passing comprehensive test matrix:

| Test Category | Scope |
|---------------|-------|
| Boot | Cold, warm, UEFI, BIOS, VM, bare metal |
| Installation | Guided, manual, partitioning, encryption, LVM |
| Login | root, user, SSH, console, graphical |
| Users | Creation, modification, deletion, groups |
| Permissions | DAC, capabilities, sudo, MAC |
| Network | Ethernet, WiFi, VPN, firewall, DNS, NTP |
| Audio | Playback, capture, multiple devices, mixing |
| Video | KMS, Wayland, X11, GPU acceleration |
| USB | Storage, input, serial, audio, networking |
| Storage | SATA, NVMe, RAID, LVM, encryption, ZFS/Btrfs |
| Services | All 27 base services + user services |
| Packages | Install, query, remove, reconfigure, update |
| Updates | Atomic, rollback, kernel updates |
| Recovery | Single-user, emergency, chroot repair |
| Applications | Steam, browsers, dev tools, containers |
| Performance | Boot time, memory, CPU, latency, I/O, energy |
| Security | Hardening, sandboxing, audit, SELinux/AppArmor |

**Methodology**: Compare original ISO vs reconstructed ISO under equivalent conditions.

---

## 24.8 Performance

Resource reduction is desirable but **cannot compromise functional equivalence**.

### Mandatory Measurements
| Metric | Condition |
|--------|-----------|
| RAM after boot | Idle, no user login |
| CPU at idle | 5-min average, no load |
| Boot time | Firmware to login prompt |
| Service init time | Per-service, parallelizable |
| Latency | Scheduling, I/O, network |
| I/O throughput | Sequential, random, mixed |
| Energy consumption | Idle, typical, load |

**Rule**: Never claim "Rust made it more efficient" without reproducible measurements.

---

## 24.9 Completion Definition

RUSTOS 1.0 is complete when:

1. [ ] ISO installs and operates normally
2. [ ] Reference Void functionality preserved
3. [ ] Reconstructed Rust components pass tests
4. [ ] Substitutions maintain compatibility
5. [ ] No known critical regressions
6. [ ] Reconstruction coverage documented
7. [ ] Performance results published

### Pending Components
Components not yet reconstructed must be **explicitly identified** in the coverage report.

**Never declare full reconstruction while components remain pending.**

---

## Reconstruction Tracking Template

For each component, maintain:

```markdown
## Component: [name]

| Aspect | Status | Evidence |
|--------|--------|----------|
| Source obtained | [ ] | [commit/hash] |
| Dependencies mapped | [ ] | [dependency_graph.md] |
| Faithful impl complete | [ ] | [rust_faithful/] |
| Unit tests passing | [ ] | [test_report] |
| Integration tests | [ ] | [test_report] |
| Behavior parity verified | [ ] | [comparison.md] |
| Compatibility verified | [ ] | [compat_matrix] |
| Failure modes tested | [ ] | [failure_test.md] |
| Security audit done | [ ] | [audit_reports] |
| Optimization candidates | [ ] | [hypotheses.md] |
| Optimized impl | [ ] | [rust_optimized/] |
| Performance tested | [ ] | [benchmarks/] |
| Approved for substitution | [ ] | [approval_record] |
| Integrated | [ ] | [ISO build log] |

**Original**: [path to original source]
**Faithful Rust**: [path]
**Optimized Rust**: [path]
**Notes**: [any deviations, limitations, decisions]
```

---

**RUSTOS 1.0: Void Linux, reconstructed progressively in Rust, without losing what makes it Void Linux.**

---

*Specification Version: 1.0*
*Date: 2026-12-06*
*Status: BINDING - All RUSTOS development must comply*