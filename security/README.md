# RUSTOS Security Stack

A comprehensive, defense-in-depth security stack for RUSTOS, providing Mandatory Access Control (MAC), capabilities management, compiler/kernel hardening, sandboxing, and auditing - all integrated with runit service supervision.

## Components

### 1. Mandatory Access Control (MAC)

#### SELinux (`mac/selinux/`)
- **libselinux Rust bindings** - Safe FFI wrappers around libselinux
- **Security Context Management** - Parsing, validation, and manipulation of SELinux contexts
- **Policy Compilation** - checkpolicy integration for building targeted policies
- **Targeted Policy for RUSTOS** - Complete policy modules for base, init, network, storage, security services
- **Finite State Machine** - Type-safe policy transition management
- **Runit Integration** - Service definitions with automatic SELinux context transitions

#### AppArmor (`mac/apparmor/`)
- **libapparmor Rust bindings** - Safe FFI wrappers around libapparmor
- **Profile Management** - Declarative profile creation with builder pattern
- **Profile Compilation** - apparmor_parser integration
- **Hat/Sub-profile Support** - Fine-grained compartmentalization
- **Runit Integration** - Service definitions with AppArmor profile transitions

### 2. Capabilities (`capabilities/`)
- **libcap Rust bindings** (caps-rs) - Safe capability manipulation
- **Capability Bounding Set** - Irrevocable capability restriction
- **Ambient Capabilities** - Persistent capabilities across execve()
- **Runit Integration** - Per-service capability configurations with capsh wrappers

### 3. Hardening (`hardening/`)
- **Compiler Flags** - FORTIFY_SOURCE, CFI, Shadow Stack, Stack Protector, RELRO, PIE, LTO, Sanitizers
- **Kernel Hardening** - KPTI, Spectre/Meltdown mitigations, Lockdown, Module signing, BPF hardening
- **Memory Protection** - W^X, ASLR, RELRO, Stack clash protection, CET, MTE, pkeys
- **Stack Protection** - SSP, Stack layout randomization, Guard pages, Shadow stacks, Split stacks

### 4. Sandbox (`sandbox/`)
- **Landlock** (Linux 5.13+) - Unprivileged filesystem and network access control
- **seccomp-bpf** - Syscall filtering with BPF
- **Bubblewrap Alternative** - Namespace-based sandboxing (mount, PID, network, user, cgroup)
- **Runit Integration** - Unified sandbox wrapper generation for services

### 5. Auditing (`audit/`)
- **Rust-native Audit Daemon** - Structured logging, log rotation, rate limiting
- **Kernel Audit Subsystem** - Netlink integration, rule management, watches
- **Rules Engine** - Declarative audit rules with conditions, correlation
- **Event Processing** - Enrichment, correlation, multiple output formats (JSON, CEF, Syslog, KV)

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    RUSTOS Security Stack                    │
├──────────────┬──────────────┬──────────────┬────────────────┤
│     MAC      │  Capabilities │   Hardening  │    Sandbox    │
├──────────────┼──────────────┼──────────────┼────────────────┤
│  SELinux     │  Bounding    │  Compiler    │   Landlock    │
│  AppArmor    │  Ambient     │  Kernel      │   seccomp     │
│  Policy FSM  │  Runit caps  │  Memory      │   bubblewrap  │
│  Runit MAC   │  Verification│  Stack       │   Runit sandbox│
└──────────────┴──────────────┴──────────────┴────────────────┘
                              │
                    ┌─────────┴─────────┐
                    │      Audit        │
                    │  Daemon + Kernel  │
                    │  Rules + Events   │
                    └───────────────────┘
```

## Defense in Depth

Each layer provides independent protection:

1. **MAC** - Mandatory policy enforcement (SELinux/AppArmor)
2. **Capabilities** - Least privilege via capability dropping
3. **Hardening** - Compiler/kernel/runtime exploit mitigations
4. **Sandbox** - Runtime isolation via namespaces/LSM
5. **Audit** - Detection and forensics

## Runit Integration

All components integrate with runit service supervision:
- Automatic context/profile transitions in run scripts
- Capability wrappers via capsh
- Sandbox activation before service exec
- Audit event correlation with service lifecycle

## Usage

```toml
# Cargo.toml
[dependencies]
rustos-selinux = { path = "security/mac/selinux" }
rustos-apparmor = { path = "security/mac/apparmor" }
rustos-capabilities = { path = "security/capabilities" }
rustos-hardening = { path = "security/hardening" }
rustos-sandbox = { path = "security/sandbox" }
rustos-audit = { path = "security/audit" }
```

## Building

```bash
# Build all components
cargo build --workspace --release

# Build specific component
cargo build -p rustos-selinux --release
```

## Kernel Requirements

| Component | Minimum Kernel |
|-----------|----------------|
| SELinux | 2.6+ |
| AppArmor | 2.6+ |
| Capabilities | 2.6+ |
| Landlock | 5.13+ |
| seccomp | 3.5+ |
| User namespaces | 3.8+ |
| Kernel audit | 2.6+ |
| CET (Shadow Stacks) | 5.10+ |
| MTE | 5.18+ |

## License

MIT OR Apache-2.0