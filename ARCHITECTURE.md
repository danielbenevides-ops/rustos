# ARQUITETURA DO NULAOS

## Visão Geral da Arquitetura Alvo

O NULAOS será uma evolução Rust-first do ecossistema Linux, mantendo:
1. **Kernel Linux** - Preservado, com subsistemas/drivers progressivamente reescritos em Rust (via Rust-for-Linux)
2. **Userspace** - Componentes críticos reescritos em Rust (init, gerenciador de pacotes, serviços, ferramentas admin)
3. **Compatibilidade** - ABI Linux, POSIX, glibc, ELF, Vulkan, Wayland, Steam/Proton/Wine
4. **Futuro** - Camada de compatibilidade Windows (Win32, NT APIs, DirectX→Vulkan)

## Separação Clara de Camadas

```
┌─────────────────────────────────────────────────────────────┐
│                    APLICAÇÕES (User Apps)                   │
├─────────────────────────────────────────────────────────────┤
│  FERRAMENTAS ADMIN  │  SERVIÇOS  │  SHELL  │  GUI/DESKTOP   │
├─────────────────────────────────────────────────────────────┤
│                    BIBLIOTECAS COMPARTILHADAS               │
│  (glibc, musl, libstdc++, libgcc, vulkan, mesa, wayland)   │
├─────────────────────────────────────────────────────────────┤
│                    ESPAÇO DE USUÁRIO (Userspace)            │
│  init (runit) │ XBPS │ systemd-compat │ logging │ network  │
├─────────────────────────────────────────────────────────────┤
│                    KERNEL LINUX (v6.12+)                    │
│  Scheduler │ Memory │ VFS │ Network │ Drivers │ IPC │ Sec  │
├─────────────────────────────────────────────────────────────┤
│                    FIRMWARE / HARDWARE                      │
│  UEFI/BIOS │ ACPI │ PCIe │ USB │ GPU │ Storage │ Network   │
└─────────────────────────────────────────────────────────────┘
```

## Componentes do Void Linux (Base ISO 20250202)

### Kernel
- **Versão**: 6.12.11_1
- **Configuração**: Monolítico com módulos
- **Boot**: vmlinuz + initrd (dracut)
- **Cmdline**: `root=live:CDLABEL=VOID_LIVE ro init=/sbin/init rd.luks=0 rd.md=0 rd.dm=0 loglevel=4 gpt add_efi_memmap vconsole.unicode=1 vconsole.keymap=us locale.LANG=en_US.UTF-8 rd.live.overlay.overlayfs=1`

### Bootloader
- **GRUB2** (UEFI + BIOS)
- **ISOLINUX** (fallback BIOS)
- **Configuração**: `/boot/grub/grub_void.cfg`, `/boot/isolinux/isolinux.cfg`

### Init System
- **runit** (PID 1 = `/sbin/init`)
- **Serviços**: `/etc/runit/runsvdir/default/`
- **Sem systemd**

### Gerenciador de Pacotes
- **XBPS** (X Binary Package System)
- **Repositórios**: void-repo-nonfree, void-repo-multilib, void-repo-multilib-nonfree
- **Base**: pacotes `base-system`, `base-files`, `base-kernel`

### Sistema de Arquivos (Live)
- **squashfs.img** (877 MB) - sistema de arquivos raiz comprimido somente leitura
- **overlayfs** - camada de escrita sobre squashfs
- **initrd** (149 MB) - carrega módulos, monta squashfs, configura overlay

### Serviços Identificados (Base)
- `dhcpcd` - cliente DHCP
- `udevd` / `eudev` - gerenciamento de dispositivos
- `agetty` - login console
- `sshd` - servidor SSH (opcional)
- `rngd` - gerador de números aleatórios
- `chronyd` - sincronização de tempo (NTP)

## Mapeamento de Oportunidades Rust

### Prioridade Alta (Segurança de Memória)
| Componente | Linguagem Atual | Justificativa |
|------------|-----------------|---------------|
| XBPS (xbps-install, xbps-query, etc.) | C | Parsing de pacotes, rede, assinaturas |
| runit (runsv, runsvdir, sv) | C | Supervisão de processos, sinais |
| udev/eudev | C | Parsing de regras, hotplug, netlink |
| dracut (initrd generation) | Shell/C | Geração de initramfs |
| Ferramentas de rede (ip, ss, etc.) | C | Parsing complexo, netlink |

### Prioridade Média (Performance/Manutenibilidade)
| Componente | Linguagem Atual | Justificativa |
|------------|-----------------|---------------|
| Drivers de armazenamento (NVMe, SCSI) | C | Subsistema block, DMA |
| Drivers de rede (e1000e, igb, etc.) | C | Datapath, XDP/BPF |
| Sistema de arquivos (ext4, btrfs, xfs) | C | VFS, journaling, checksums |
| Gerenciamento de memória (slab, page alloc) | C | Hot path, mas Rust-for-Linux avança |

### Prioridade Baixa (Já em Rust ou Estável)
| Componente | Status |
|------------|--------|
| Kernel core (scheduler, VFS, IPC) | C - Rust-for-Linux em progresso |
| glibc | C - Não reescrever, manter compatibilidade |
| GCC/Clang | C++ - Ferramentas de build |
| Mesa/Vulkan | C/C++ - Drivers GPU complexos |

## Interfaces Críticas a Preservar

### ABI/Kernel
- **Syscall ABI** (x86_64): `syscall` instruction, registradores rax/rdi/rsi/rdx/r10/r8/r9
- **vDSO**: gettimeofday, clock_gettime, getcpu
- **ELF**: Executáveis, bibliotecas compartilhadas, vDSO
- **/proc, /sys, /dev**: Interfaces pseudo-fs

### Userspace
- **POSIX.1-2008**: API base
- **glibc 2.38+**: Símbolos versionados, TLS, locale
- **libstdc++ / libgcc_s**: EH, unwind
- **Wayland/DRM/KMS**: Gráficos
- **Vulkan/OpenGL**: Compute/gráficos
- **PipeWire/PulseAudio**: Áudio
- **systemd ABI** (para compat): sd-bus, sd-journal, sd-login (via libsystemd0 stub)

## Estratégia de Reconstrução

### Fase 1: Userspace (Baixo risco, alto impacto)
1. **xbps-rs**: Reimplementação do XBPS em Rust
2. **runit-rs**: Supervisão de serviços em Rust
3. **udev-rs**: Gerenciamento de dispositivos em Rust
4. **initrd-rs**: Geração de initramfs em Rust

### Fase 2: Kernel Drivers (Rust-for-Linux)
1. Drivers de sistema de arquivos (ext4, btrfs helpers)
2. Drivers de rede (datapath XDP-safe)
3. Drivers de armazenamento (NVMe, virtio-blk)
4. Subsistema GPIO/I2C/SPI

### Fase 3: Kernel Core (Alto risco, longo prazo)
1. Memory management (page alloc, slab)
2. Scheduler (fair, rt, deadline)
3. VFS layer
4. IPC (futex, mq, shm)

### Fase 4: Compatibilidade Windows
1. Wine/Proton integration
2. Win32 syscall translation layer
3. DirectX→Vulkan (DXVK/VKD3D)
4. NT kernel API shim

## Decisões Arquiteturais Registradas

Ver [DECISIONS.md](DECISIONS.md) para histórico completo.

---

*Documento vivo - atualizado conforme descobertas*