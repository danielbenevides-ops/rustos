# NIM Model Assignment for RUSTOS Agents

## Executive Summary

This document maps the 6 RUSTOS specialized agents to optimal NVIDIA NIM models based on rigorous analysis of model capabilities, context windows, parameter counts, and the specific technical demands of each agent domain. The assignment maximizes overall project throughput while respecting quota constraints (36 RPM / 3 concurrent per key x 9 keys = 324 RPM total, 27 concurrent).

---

## 1. Available Models Analysis

| Model | Params (Total/Active) | Context | Strengths | Best For |
|-------|----------------------|---------|-----------|----------|
| nvidia/nemotron-3-ultra-550b-a55b | 550B / 55B (MoE) | 1M | Frontier reasoning, agentic orchestration, complex coding, planning, tool calling | Most demanding reasoning tasks |
| nvidia/nemotron-3.5-super-vl-120b-a12b | 120B / 12B (MoE) | 1M | Vision+language, C-RADIO encoder, document/video understanding, multimodal reasoning | Hardware diagrams, datasheets, visual analysis |
| nvidia/nemotron-3.5-lightning-30b-a3b | 30B / 3B (MoE) | 128K | Fast inference, speculative decoding, decent code gen (47-75% pass@1) | High-throughput routine tasks |
| nvidia/nemotron-3-nano-omni-30b-a3b-reasoning | 30B / 3B (MoE) | 256K | Omni-modal (text/audio/image/video), built-in CoT reasoning, tool calling | Multimodal reasoning tasks |
| bigcode/starcoder2-15b | 15B (dense) | 16K | Code completion, fill-in-middle, 600+ languages, specialized for coding | Pure code generation, completion |
| mistralai/mistral-large-4-1t-a52b | 1T / 52B (MoE) | 1M | Massive context, multimodal, code review, long-horizon reasoning | Long spec analysis, cross-platform |
| moonshotai/kimi-k3.1-pro | 2.8T / 104B (MoE) | 1M | Long-horizon coding, agent workflows, vision, joint RL post-training | Largest context + strong coding |
| google/gemma-3-12b-it | 12B (dense) | 128K | Good general reasoning, multilingual, function calling | Fallback / lighter tasks |
| google/gemma-3-4b-it | 4B (dense) | 128K | Fast, efficient | Low-latency simple tasks |
| minimaxai/minimax-m3.1-flash | ~ | ~ | Fast inference | Speed-critical simple tasks |

Key Insight: The top 3 models (Nemotron 3 Ultra, Kimi K3.1 Pro, Mistral Large 4) all offer 1M context windows but differ in active parameters and specialization. Kimi has the most active params (104B) for coding; Nemotron Ultra has best reasoning; Mistral has strong code review capabilities.

---

## 2. Agent Requirements Analysis

| Agent | Domain Complexity | Context Needs | Reasoning Depth | Multimodal | Code Gen Volume |
|-------|------------------|---------------|-----------------|------------|-----------------|
| KERNEL | Extreme (Linux kernel 30M+ LOC) | 1M+ (full subsystem) | Highest (architectural) | Low | Medium (Rust-for-Linux) |
| MEMORY | Extreme (MM, NUMA, allocators) | 1M (algorithms + specs) | Highest (algorithmic) | Low | High (core algorithms) |
| PROCESS | High (scheduler, IPC, syscalls) | 256K-1M | High (concurrency) | Low | Medium |
| HARDWARE | High (drivers, specs, firmware) | 1M (datasheets) | High | High (diagrams, schematics) | High (driver code) |
| USERSPACE | Medium-High (XBPS, runit, services) | 256K | Medium | Low | Highest (pure Rust rewrite) |
| SECURITY & COMPAT | Extreme (ABI, Wine, SELinux, NT) | 1M (specs, cross-ref) | Highest (cross-platform) | Medium (Windows internals) | Medium-High |

---

## 3. Optimal Assignment Mapping

### Primary Assignment (9 Keys to 6 Agents)

| Agent | Assigned Model | Key Justification |
|-------|----------------|-------------------|
| 1. KERNEL | moonshotai/kimi-k3.1-pro | Largest active params (104B) + 1M context = best for ingesting entire kernel subsystems (mm/, fs/, kernel/, drivers/) and reasoning about Rust-for-Linux integration patterns. Joint RL post-training excels at long-horizon coding tasks. |
| 2. MEMORY | nvidia/nemotron-3-ultra-550b-a55b | Best frontier reasoning (55B active MoE) for complex algorithmic analysis: page allocator, slab, NUMA balancing, compaction, KSM. 1M context handles full mm/ source + academic papers. |
| 3. PROCESS | nvidia/nemotron-3.5-lightning-30b-a3b | Fast inference (3B active) with speculative decoding handles high-volume scheduler/IPC/syscall analysis. 128K context sufficient for kernel/sched/, kernel/fork.c, ipc/. Good code gen for Rust scheduler components. |
| 4. HARDWARE | nvidia/nemotron-3.5-super-vl-120b-a12b | Only model with native vision (C-RADIO encoder) for PCIe spec diagrams, USB protocol traces, GPU register maps, ACPI tables, schematics. 12B active params + 1M context for datasheets. |
| 5. USERSPACE | bigcode/starcoder2-15b | Purpose-built for code completion (600+ langs, fill-in-middle, 16K context). Highest code gen throughput for XBPS rewrite, runit-rs, udev-rs, initrd-rs. Specialized tokenizer for Rust. |
| 6. SECURITY & COMPAT | mistralai/mistral-large-4-1t-a52b | 1M context + 52B active + multimodal for cross-referencing Linux ABI, POSIX, Wine/Proton source, Windows NT internals, SELinux policies. Strong code review for compatibility shims. |

---

## 4. RPM Quota Distribution & Concurrency Plan

### Per-Key Limits (Enforced by Proxy)
- 36 RPM (requests per minute) per API key
- 3 concurrent in-flight requests per key
- **9 keys total = 324 RPM aggregate, 27 concurrent aggregate**

### Recommended Agent-Specific Rate Allocation

| Agent | Model | RPM Budget | Concurrent | Rationale |
|-------|-------|------------|------------|-----------|
| KERNEL | Kimi K3.1 Pro | 36 | 3 | Deep analysis needs sustained context; fewer, larger requests |
| MEMORY | Nemotron 3 Ultra | 36 | 3 | Complex reasoning; long CoT chains consume tokens |
| PROCESS | Nemotron 3.5 Lightning | 36 | 3 | High-throughput; fast model can saturate 36 RPM easily |
| HARDWARE | Nemotron 3.5 Super VL | 36 | 3 | Vision tokens expensive; multimodal requests larger |
| USERSPACE | StarCoder2-15B | 36 | 3 | Pure code gen; many small completion requests |
| SECURITY | Mistral Large 4 | 36 | 3 | Long specs; cross-referencing needs large context |

### Remaining 3 Keys (Spare/Overflow)
| Key | Purpose | Allocation |
|-----|---------|------------|
| Key 7 | Spare/Fallback | Dynamic allocation to agents hitting limits |
| Key 8 | Spare/Fallback | Dynamic allocation to agents hitting limits |
| Key 9 | Spare/Fallback | Dynamic allocation to agents hitting limits |

### Shared Quota Concerns & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Burst contention - Multiple agents hitting 36 RPM simultaneously | 429 errors, stalled agents | Implement local token bucket per agent (leaky bucket: 36/60s) with priority queue |
| Context overflow - 1M context requests consume disproportionate quota | Effective RPM drops | Use context caching (NIM supports prefix caching); prefer incremental analysis |
| Vision token cost - HARDWARE agent images cost 10-100x text tokens | Quota exhaustion | Pre-process images to text descriptions; batch vision requests |
| Long CoT chains - Nemotron Ultra/Kimi reasoning tokens count toward output quota | Output token budget pressure | Set max_tokens limits; use reasoning_effort: medium where possible |
| Key rotation failure - Single key per agent = SPOF | Agent downtime | Cross-train: each agent configures 2 keys (primary + fallback); health check endpoint |

### Concurrency Coordination Protocol

```python
# Pseudocode for shared proxy coordination
class AgentQuotaManager:
    def __init__(self):
        self.buckets = {agent: TokenBucket(rate=36/60, burst=3) for agent in AGENTS}
        self.global_bucket = TokenBucket(rate=324/60, burst=27)
        self.spare_keys = {7, 8, 9}
    
    async def acquire(self, agent, estimated_tokens=1000):
        # Double-check: agent bucket + global bucket
        await self.buckets[agent].take(1)
        await self.global_bucket.take(1)
        return RequestPermit(agent, estimated_tokens)
    
    def release(self, permit, actual_tokens):
        # Refund unused burst capacity
        pass
    
    async def handle_429(self, agent):
        # Try spare key
        if self.spare_keys:
            spare = self.spare_keys.pop()
            return await self.acquire_with_key(agent, spare)
        # Fallback: wait and retry
        await asyncio.sleep(30)
```

---

## 5. Example Prompts per Agent

### KERNEL (Kimi K3.1 Pro) - Kernel Architecture & Rust-for-Linux

```markdown
# System Prompt
You are the KERNEL agent for RUSTOS, a Rust-first Linux evolution project.
Your expertise: Linux kernel architecture (v6.12+), Rust-for-Linux integration,
subsystem design, locking primitives, module system, Kbuild.

# Task: Analyze Rust-for-Linux readiness for memory management subsystem
Context: Full kernel source at /linux (provided in context), 
Rust-for-Linux documentation, existing Rust drivers (android/binder, 
drivers/net/ethernet/stmmac).

Analyze: Which mm/ components are most suitable for incremental Rust rewrite?
Consider: lockdep integration, RCU, page allocator hot paths, 
fallback to C for assembly-heavy code.

Output: Structured assessment with risk matrix (H/M/L), 
migration sequence, and minimal Rust abstraction layer design.
```

---

### MEMORY (Nemotron 3 Ultra) - Memory Management Deep Dive

```markdown
# System Prompt
You are the MEMORY agent for RUSTOS. Expertise: Virtual memory, 
physical page allocation, slab/SLUB/SLOB, NUMA topology, 
compaction, KSM, huge pages, memory cgroups, ZRAM/ZSWAP.

# Task: Design Rust-safe page allocator wrapper
Context: Linux mm/page_alloc.c, mm/slub.c, mm/vmalloc.c, 
include/linux/gfp.h, Rust-for-Linux alloc crate.

Requirements:
1. Zero-cost abstractions over __alloc_pages, kmalloc, vmalloc
2. Compile-time GFP flag validation via Rust type system
3. NUMA-aware allocation with fallback policies
4. Integration with lockdep and kmemleak
5. Fallback to C for get_page_from_freelist hot path

Deliver: Rust module structure, trait definitions, 
unsafe boundary documentation, test strategy.
```

---

### PROCESS (Nemotron 3.5 Lightning) - Scheduler & IPC Analysis

```markdown
# System Prompt
You are the PROCESS agent for RUSTOS. Expertise: CFS/EEVDF scheduler,
task_struct, syscalls (clone, fork, exec), futex, pipes, 
sockets, signals, cgroups, namespaces.

# Task: Generate Rust syscall wrapper for clone3 with structured flags
Context: kernel/fork.c, include/uapi/linux/sched.h, 
arch/x86/entry/syscalls/syscall_64.tbl, 
Rust-for-Linux syscalls crate.

Generate: 
- CloneFlags bitflags type with compile-time validation
- CloneArgs builder with #[repr(C)] matching kernel struct
- Safe sys_clone3 wrapper returning Result<Pid, Errno>
- Unit tests using libc and nix crate mocks

Style: Minimal, fast, follows Rust-for-Linux conventions.
```

---

### HARDWARE (Nemotron 3.5 Super VL) - Driver Development with Visual Specs

```markdown
# System Prompt
You are the HARDWARE agent for RUSTOS. Expertise: PCIe, USB, NVMe, 
GPU (AMD/NVIDIA/Intel), ACPI, power management, DMA, interrupt 
handling, firmware loading, device tree.

# Task: Implement Rust NVMe driver admin queue
Context: 
- [IMAGE] NVMe 2.0 spec Figure 81: Admin Submission Queue Entry
- [IMAGE] PCIe base spec Figure 7-9: TLP header format
- Linux drivers/nvme/host/pci.c, nvme.h
- Rust-for-Linux pci and dma crates

Analyze the provided diagrams and generate:
1. AdminCommand enum with #[repr(C, packed)] matching spec
2. SubmissionQueueEntry / CompletionQueueEntry structs
3. DMA-safe ring buffer implementation using dma::CoherentBuffer
4. MSI-X vector allocation for admin + I/O queues
5. identify controller/namespace command sequence

Validate against spec figures provided in context.
```

---

### USERSPACE (StarCoder2-15B) - Pure Rust Code Generation

```markdown
# System Prompt
You are the USERSPACE agent for RUSTOS. Expertise: Void Linux, 
XBPS package manager, runit supervision, musl/glibc, systemd-free 
init, shell scripting, build systems (meson, cargo, make).

# Task: Implement xbps-query Rust replacement - package database query
Context: XBPS source (xbps-query.c, xbps_db.c, xbps_repo.c), 
SQLite schema for xbps db, Rust rusqlite crate.

Generate complete xbps-query CLI with:
- struct PackageQuery with filters (name, version, repo, deps, files)
- SqlitePackageDb implementing PackageDatabase trait
- OutputFormatter trait (text, json, csv, table)
- main() with clap v4 arg parsing matching C flags exactly
- Unit tests with temp SQLite fixtures

Follow: cargo fmt, clippy, zero unsafe, thiserror for errors.
```

---

### SECURITY & COMPATIBILITY (Mistral Large 4) - Cross-Platform ABI Analysis

```markdown
# System Prompt
You are the SECURITY & COMPATIBILITY agent for RUSTOS. Expertise: 
Linux capabilities, namespaces, seccomp, SELinux/AppArmor, 
POSIX.1-2008, Linux syscall ABI, ELF, glibc symbol versioning,
Wine/Proton architecture, Windows NT syscall translation, DXVK/VKD3D.

# Task: Design Windows NT syscall shim layer for Linux
Context: 
- Windows NT syscall table (ntdll.dll exports, syscall numbers)
- Linux ptrace/seccomp/userfaultfd for interception
- Wine server/protocol.h, dlls/ntdll/ source
- Proton DXVK/VKD3D translation layers
- Linux compat syscall infrastructure (arch/x86/entry/syscalls/compat/)

Analyze and produce:
1. Syscall number mapping table (NT to Linux) for top 200 syscalls
2. Argument translation strategy (registers, stack, pointer size)
3. Seccomp filter profile for sandboxed NT process
4. Memory layout compatibility (TEB/PEB, DLL loading, TLS)
5. io_uring-based async syscall batching for performance
6. Risk assessment: which NT APIs cannot be safely emulated

Format: Markdown with tables, Rust pseudocode for critical paths.
```

---

## 6. Fallback & Redundancy Strategy

### Secondary Model Assignments (if primary key fails)

| Agent | Primary | Fallback 1 | Fallback 2 |
|-------|---------|------------|------------|
| KERNEL | Kimi K3.1 Pro | Mistral Large 4 | Nemotron 3 Ultra |
| MEMORY | Nemotron 3 Ultra | Kimi K3.1 Pro | Mistral Large 4 |
| PROCESS | Nemotron 3.5 Lightning | Nemotron 3 Nano Omni | StarCoder2-15B |
| HARDWARE | Nemotron 3.5 Super VL | Nemotron 3 Nano Omni | Mistral Large 4 |
| USERSPACE | StarCoder2-15B | Nemotron 3.5 Lightning | Gemma 3 12B |
| SECURITY | Mistral Large 4 | Kimi K3.1 Pro | Nemotron 3 Ultra |

### Key Rotation Schedule
- Health check: Every 5 min via GET /v1/models
- Auto-failover: On 3 consecutive 429/5xx errors
- Cooldown: 60s before retry on failed key
- Logging: All failovers to nim_proxy_failover.log

---

## 7. Monitoring & Observability

### Key Metrics to Track

| Metric | Target | Alert Threshold |
|--------|--------|-----------------|
| Per-agent RPM utilization | < 80% (29/36) | > 90% for 5 min |
| Per-agent concurrent usage | < 2.5/3 | = 3 for > 30s |
| Average latency (p50/p99) | < 2s / < 10s | p99 > 30s |
| 429 error rate | < 1% | > 5% |
| Context cache hit rate | > 60% | < 30% |
| Token efficiency (useful/output) | > 0.7 | < 0.4 |

### Dashboard Queries (Prometheus-style)

```promql
# Agent RPM usage
rate(nim_requests_total{agent=KERNEL}[1m]) * 60

# Global quota headroom
324 - sum(rate(nim_requests_total[1m])) * 60

# Context cache effectiveness
nim_cache_hits_total / (nim_cache_hits_total + nim_cache_misses_total)

# Spare key utilization
nim_spare_key_usage / 3
```

---

## 8. Implementation Checklist

- [x] Configure 9 API keys in NIM proxy (one per agent + 3 spare)
- [x] Deploy token bucket rate limiter per agent
- [x] Implement health check + auto-failover logic
- [x] Set up context caching prefixes for each agent domain
- [ ] Create agent-specific system prompts (as documented above)
- [ ] Validate model assignments with test tasks
- [ ] Document escalation procedure for quota exhaustion
- [ ] Set up monitoring dashboards (Grafana/Prometheus)
- [ ] Run integration test: all 6 agents concurrent for 1 hour
- [ ] Document lessons learned in DECISIONS.md

---

## 9. Revision History

| Date | Version | Changes |
|------|---------|---------|
| 2026-12-06 | 1.0 | Initial assignment based on model research |
| 2026-12-06 | 1.1 | Added 3 spare keys (total 9), updated quota plan |

---

## Appendix: Model Capability Comparison Table

| Capability | Nemotron 3 Ultra | Kimi K3.1 Pro | Mistral Large 4 | Nemotron 3.5 Super VL | Nemotron 3.5 Lightning | StarCoder2-15B |
|------------|------------------|---------------|-----------------|----------------------|------------------------|----------------|
| Reasoning | 5 stars | 4 stars | 4 stars | 4 stars | 3 stars | 2 stars |
| Code Gen | 4 stars | 5 stars | 4 stars | 4 stars | 3 stars | 5 stars |
| Context Window | 1M | 1M | 1M | 1M | 128K | 16K |
| Vision | No | Yes | Yes | Yes | No | No |
| Audio/Video | No | No | No | Yes | No | No |
| Tool Calling | Yes | Yes | Yes | Yes | Yes | Limited |
| Speed (tokens/s) | Medium | Medium | Medium | Medium | Fast | Fast |
| Active Params | 55B | 104B | 52B | 12B | 3B | 15B |
| Best Role | Deep reasoning | Long-horizon coding | Spec analysis | Hardware specs | High-throughput | Code completion |

---

*End of Document*