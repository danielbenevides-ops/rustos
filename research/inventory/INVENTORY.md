# Void Linux 20250202-base - Complete Component Inventory

## Executive Summary
This document contains the complete inventory of components discovered in the Void Linux 20250202-base ISO (void-live-x86_64-20250202-base.iso), kernel version 6.12.11_1.

## System Identification
- **Distribution**: Void Linux
- **Release**: 20250202 (February 2, 2025)
- **Architecture**: x86_64
- **Kernel**: Linux 6.12.11_1 (GCC 13.2.0)
- **Init System**: runit (not systemd)
- **Package Manager**: XBPS (X Binary Package System)
- **Libc**: glibc 2.38+ (from /usr/lib/libc.so.6)
- **Bootloader**: GRUB2 (UEFI) + ISOLINUX (BIOS)
- **Filesystem**: squashfs (877 MB) → ext3fs.img (3.2 GB uncompressed) + overlayfs

---

## 1. KERNEL COMPONENTS

### Kernel Configuration Highlights (6.12.11_1)
| Feature | Setting | Notes |
|---------|---------|-------|
| Preemption | VOLUNTARY (CONFIG_PREEMPT_VOLUNTARY=y) | Not full PREEMPT |
| Scheduler | CFS/EEVDF (CONFIG_SCHED_CORE=y) | Core scheduling |
| RCU | Tree RCU + PREEMPT_RCU | |
| NUMA | Enabled (CONFIG_NUMA=y, CONFIG_NUMA_BALANCING=y) | |
| CGroups | Full support (v1+v2) | |
| Namespaces | All types enabled | UTS, IPC, PID, NET, USER, TIME |
| BPF | Full (JIT, syscalls, LSM) | CONFIG_BPF_JIT_ALWAYS_ON=y |
| KVM | Intel + AMD + SEV | Virtualization support |
| Rust | CONFIG_HAVE_RUST=y (but CONFIG_RUSTC_VERSION=0) | Rust support in kernel config but not built |
| Security | AppArmor + Landlock + YAMA | No SELinux/Smack |
| Module Signing | SHA512 | CONFIG_MODULE_SIG_SHA512=y |
| Initramfs | GZIP + XZ + ZSTD support | |

### Built-in vs Modular (Key Subsystems)
- **Storage**: AHCI, NVMe, VirtIO block → mostly built-in (for boot)
- **Filesystems**: ext4, squashfs, overlay, btrfs, xfs → mixed
- **Network**: Core stack built-in, drivers modular
- **Graphics**: DRM/KMS modular
- **USB**: Core built-in, controllers modular

---

## 2. BOOT COMPONENTS

### ISO Structure (E:)
```
E:\
├── boot\
│   ├── vmlinuz                 (13.8 MB) - Kernel
│   ├── initrd                  (149 MB)  - Minimal initrd (microcode only!)
│   ├── memtest.bin/.efi        - Memtest86+
│   ├── grub\                   - GRUB2 configs
│   └── isolinux\               - ISOLINUX configs
└── LiveOS\
    └── squashfs.img            (877 MB)  - Compressed rootfs
```

### Boot Process
1. **GRUB2/ISOLINUX** loads kernel + initrd
2. **Kernel** (vmlinuz) starts, loads microcode from initrd
3. **Kernel** finds squashfs by `CDLABEL=VOID_LIVE`
4. **dracut** (in kernel?) mounts squashfs + overlayfs
5. **switch_root** to real root
6. **runit** (PID 1) starts via `/sbin/init`

**Note**: The initrd in ISO is minimal (only AMD microcode). The actual dracut initramfs appears to be embedded or the kernel has built-in squashfs/overlay support.

### Kernel Command Line
```
root=live:CDLABEL=VOID_LIVE ro init=/sbin/init
rd.luks=0 rd.md=0 rd.dm=0 loglevel=4 gpt add_efi_memmap
vconsole.unicode=1 vconsole.keymap=us locale.LANG=en_US.UTF-8
rd.live.overlay.overlayfs=1
```

---

## 3. INIT SYSTEM (runit)

### Core Binaries (from /usr/bin)
| Binary | Size | Description |
|--------|------|-------------|
| runit | 699 KB | Main init (PID 1) |
| runit-init | 691 KB | Init binary |
| runsvdir | 27 KB | Service directory supervisor |
| runsv | 31 KB | Individual service supervisor |
| sv | 27 KB | Service control CLI |
| runsvchdir | 27 KB | Runlevel changer |
| chpst | 35 KB | Process state changer |
| utmpset | 23 KB | UTMP/wtmp management |
| svlogd | 47 KB | Service logger |

### Stage Scripts (/etc/runit/)
- **1** - Stage 1: Core services, pseudofs, modules, udev, filesystems
- **2** - Stage 2: Runlevel selection, runsvdir startup
- **3** - Stage 3: Shutdown

### Core Services (/etc/runit/core-services/)
- 00-pseudofs.sh - /proc, /sys, /dev, /run
- 01-static-devnodes.sh - Static device nodes
- 02-kmods.sh - Kernel module loading
- 02-udev.sh - udevd startup
- 03-console-setup.sh - Console/keymap
- 03-filesystems.sh - Filesystem mounting
- 04-swap.sh - Swap activation
- 05-misc.sh - Misc setup
- 08-sysctl.sh - Sysctl settings
- 98-sbin-merge.sh - /sbin → /usr/sbin symlinks
- 99-cleanup.sh - Cleanup
- 99-live-audio.sh - Live audio setup

---

## 4. SERVICES (27 in /etc/sv/)

| Service | Type | Run Script |
|---------|------|------------|
| agetty-console | Console | agetty |
| agetty-generic | Template | agetty |
| agetty-hvc0 | Hypervisor | agetty |
| agetty-hvsi0 | HVSI | agetty |
| agetty-serial | Serial | agetty |
| agetty-tty1..6 | Virtual consoles | agetty |
| agetty-ttyAMA0 | ARM UART | agetty |
| agetty-ttyS0 | Serial port | agetty |
| agetty-ttyUSB0 | USB serial | agetty |
| alsa | Audio state | alsactl |
| acpid | ACPI events | acpid |
| brltty | Braille | brltty |
| chronyd | NTP | chronyd |
| dhcpcd | DHCP client | dhcpcd -B |
| dhcpcd-eth0 | DHCP eth0 | dhcpcd -B |
| dmeventd | Device-mapper | dmeventd |
| espeakup | Speech | espeakup |
| iptables | IPv4 firewall | iptables-restore |
| ip6tables | IPv6 firewall | ip6tables-restore |
| mdadm | RAID | mdadm --monitor |
| ntpd | NTP (alt) | ntpd |
| sshd | SSH server | sshd -D |
| sulogin | Single user | sulogin |
| udevd | Device manager | udevd |
| uuidd | UUID daemon | uuidd |
| wpa_supplicant | WiFi | wpa_supplicant |

---

## 5. PACKAGE MANAGER (XBPS)

### XBPS Binaries (/usr/bin)
| Binary | Size | Description |
|--------|------|-------------|
| xbps-install | 36 KB | Install packages |
| xbps-query | 40 KB | Query packages |
| xbps-remove | 31 KB | Remove packages |
| xbps-reconfigure | 15 KB | Reconfigure |
| xbps-pkgdb | 27 KB | Package DB tools |
| xbps-rindex | 40 KB | Repository index |
| xbps-uhelper | 19 KB | User helpers |
| xbps-uchroot | 23 KB | Chroot helper |
| xbps-create | 40 KB | Create packages |
| xbps-dgraph | 24 KB | Dependency graph |
| xbps-digest | 14 KB | Package digests |
| xbps-fbulk | 14 KB | Bulk fetch |
| xbps-fetch | 36 KB | Fetch packages |
| xbps-alternatives | 15 KB | Alternatives |
| xbps-checkvers | 31 KB | Check versions |

### Core Library
- **libxbps.so.5.0.0** (311 KB) - Core XBPS library

### XBPS Dependencies (from libxbps)
- libarchive (package extraction)
- libcurl (HTTP/FTP/HTTPS)
- openssl (TLS, signatures)
- libz / liblzma (compression)
- sqlite3 (package database)
- libfetch (optional fetcher)

---

## 6. DEVICE MANAGEMENT (eudev)

### Binaries
- **udevd** (338 KB) - Device daemon
- **udevadm** (363 KB) - Control utility

### Library
- **libudev.so.1.6.3** (162 KB)

### Rules Location
- /etc/udev/rules.d/
- /usr/lib/udev/rules.d/

---

## 7. NETWORK STACK

### Key Binaries
| Binary | Size | Package |
|--------|------|---------|
| ip | 709 KB | iproute2 |
| ss | 208 KB | iproute2 |
| tc | 589 KB | iproute2 |
| dhcpcd | 351 KB | dhcpcd |
| wpa_supplicant | 3.1 MB | wpa_supplicant |
| wpa_cli | 164 KB | wpa_supplicant |
| wpa_passphrase | 92 KB | wpa_supplicant |
| chronyd | 314 KB | chrony |
| chronyc | 114 KB | chrony |
| sshd | 548 KB | openssh |
| ssh | 994 KB | openssh |
| iptables/nftables | symlinks | iptables |

### Libraries
- libnl-3, libnl-genl, libnl-route (netlink)
- libmnl (minimal netlink)
- libnftnl (nftables)
- libnetfilter_conntrack

---

## 8. STORAGE / FILESYSTEM TOOLS

### Key Binaries
| Binary | Size | Package |
|--------|------|---------|
| mount/umount | 64/19 KB | util-linux |
| blkid | 137 KB | util-linux |
| lsblk | 240 KB | util-linux |
| fdisk | 166 KB | util-linux |
| sfdisk | 158 KB | util-linux |
| cfdisk | 113 KB | util-linux |
| mkfs.* | various | e2fsprogs, btrfs-progs, xfsprogs |
| fsck.* | various | e2fsprogs, btrfs-progs, xfsprogs |
| lvm | 2.5 MB | lvm2 |
| dmsetup | 154 KB | device-mapper |
| cryptsetup | 239 KB | cryptsetup |
| mdadm | 629 KB | mdadm |

### Libraries
- libblkid, libmount, libfdisk, libsmartcols (util-linux)
- libdevmapper, liblvm2cmd (LVM)
- libext2fs, libe2p (ext2/3/4)
- libbtrfs (btrfs)

---

## 9. CORE LIBRARIES (/usr/lib)

### Critical System Libraries (DO NOT REWRITE)
| Library | Version | Size | Notes |
|---------|---------|------|-------|
| libc.so.6 | glibc 2.38+ | 12.6 MB | **CRITICAL** |
| libpthread.so.0 | glibc | - | **CRITICAL** |
| libdl.so.2 | glibc | - | **CRITICAL** |
| librt.so.1 | glibc | - | **CRITICAL** |
| libm.so.6 | glibc | 3.5 MB | **CRITICAL** |
| libresolv.so.2 | glibc | 242 KB | **CRITICAL** |
| libgcc_s.so.1 | GCC 13.2 | 142 KB | **CRITICAL** |
| libstdc++.so.6 | GCC 13.2 | 3.1 MB | **CRITICAL** |
| ld-linux-x86-64.so.2 | glibc | 1.3 MB | **CRITICAL** |

### Security/Crypto Libraries
| Library | Version | Size |
|---------|---------|------|
| libcrypto.so.3 | OpenSSL 3.x | 5.5 MB |
| libssl.so.3 | OpenSSL 3.x | 1.0 MB |
| libgcrypt.so.26 | libgcrypt | - |
| libgpg-error.so.0 | libgpg-error | - |

### Network/Archive Libraries (XBPS Dependencies)
| Library | Version | Size |
|---------|---------|------|
| libarchive.so.13.7.7 | libarchive | 776 KB |
| libcurl.so.4 | libcurl | - |
| libz.so.1.3.1 | zlib | 100 KB |
| liblzma.so.5.6.2 | xz | 195 KB |
| libzstd.so.1.5.6 | zstd | 809 KB |

### Device/System Libraries
| Library | Version | Size |
|---------|---------|------|
| libudev.so.1.6.3 | eudev | 162 KB |
| libblkid.so.1.1.0 | util-linux | 388 KB |
| libmount.so.1.1.0 | util-linux | 457 KB |
| libkmod.so.2.4.1 | kmod | 105 KB |
| libcap.so.2.71 | libcap | 47 KB |
| libseccomp.so.2.5.5 | libseccomp | 129 KB |
| libselinux.so.1 | SELinux | - |
| libapparmor.so.1 | AppArmor | - |

### Other Notable Libraries
- libsqlite3.so.0.8.6 (1.4 MB) - XBPS database
- libsystemd.so.0 (elogind) - systemd compat
- libdbus-1.so.3 - D-Bus
- libglib-2.0.so.0 - GLib
- libgmp.so.10 - GNU MP
- libnettle.so.8 / libhogweed.so.6 - Crypto primitives

---

## 10. SHELL / SCRIPTING

| Binary | Version | Size | Notes |
|--------|---------|------|-------|
| bash | 5.2+ | 1.4 MB | Interactive shell |
| dash | 0.5.12+ | 126 KB | /bin/sh (POSIX) |
| gawk | 5.3.0 | 682 KB | awk implementation |
| sed | 4.9+ | 126 KB | |
| grep | 3.11+ | 170 KB | |
| coreutils | 9.4+ | various | ls, cp, mv, etc. |

---

## 11. KERNEL MODULES

**Location**: Not in rootfs (loaded from ISO or built-in)

Key modules expected (from kernel config):
- Storage: ahci, nvme, virtio_blk, sd_mod, usb_storage
- Filesystems: squashfs, overlay, ext4, btrfs, xfs, f2fs
- Network: e1000e, igb, ixgbe, r8169, iwlwifi, btusb
- Graphics: amdgpu, i915, nouveau, radeon
- USB: xhci_hcd, ehci_hcd, ohci_hcd, usbhid
- Input: atkbd, psmouse, evdev

---

## 12. XBPS Package Database (Runtime)

**Location**: /var/db/xbps/ (empty in live ISO, populated on install)

Base packages expected (from void-packages repo):
- base-system (meta-package)
- base-files (filesystem hierarchy)
- base-kernel (kernel + modules)
- void-repo-main / nonfree / multilib
- runit
- xbps
- eudev
- dhcpcd
- chrony
- openssh
- sudo
- bash
- glibc
- linux6.12 (kernel)

---

## 13. RUST REWRITE CANDIDATES

### Tier 1: High Priority (Clear boundaries, memory safety critical)
| Component | Language | Size | Dependencies | Effort |
|-----------|----------|------|--------------|--------|
| xbps-install/query/remove | C | ~150 KB total | libarchive, libcurl, openssl, glibc | Medium |
| xbps-rindex | C | 40 KB | libarchive, openssl, glibc | Low |
| runit (runsvdir, runsv, sv, chpst) | C | ~800 KB total | glibc, kernel syscalls | Low |
| udevd | C | 338 KB | libudev, libblkid, libkmod, netlink | Medium |
| dracut (initrd gen) | Shell/C | Various | kernel modules, shell | Medium |

### Tier 2: Medium Priority
| Component | Language | Notes |
|-----------|----------|-------|
| dhcpcd | C | Netlink, privileges |
| iptables/nftables tools | C | libnftnl, kernel netlink |
| chronyd | C | NTP, crypto, network |

### Tier 3: Kernel Space (Rust-for-Linux)
| Subsystem | Status |
|-----------|--------|
| Filesystem helpers | In progress |
| Network drivers (XDP) | In progress |
| Block drivers (NVMe, virtio) | In progress |
| Memory management | Experimental |
| Scheduler | Experimental |

### Tier 4: Do Not Rewrite
- glibc, libstdc++, libgcc_s (ABI critical)
- OpenSSL/libcrypto (FIPS, audit)
- Mesa/Vulkan (GPU complexity)
- Linux kernel core (use upstream Rust-for-Linux)

---

## 14. COMPATIBILITY REQUIREMENTS

### Must Preserve
1. **Linux Syscall ABI** (x86_64)
2. **ELF binary format** (executables, shared libs)
3. **glibc symbol versioning** (GLIBC_2.2.5 through 2.38+)
4. **POSIX.1-2008** API
5. **libstdc++/libgcc_s** C++ ABI
6. **vDSO** (gettimeofday, clock_gettime, getcpu)
7. **/proc, /sys, /dev** interfaces
8. **netlink** protocol (udev, iproute2, etc.)
9. **D-Bus** system bus (for desktop)
10. **Wayland/DRM/KMS** graphics stack
11. **Vulkan/OpenGL** (via Mesa/ICD)
12. **PipeWire/PulseAudio** audio
13. **XBPS repository format** (.xbps packages)
14. **runit service directory** structure

### Future: Windows Compatibility
- Win32 API subset
- NT syscall translation
- DirectX → Vulkan (DXVK/VKD3D)
- Wine/Proton integration

---

## 15. STATE TRACKING

| Component | Analysis State | Reconstruction State |
|-----------|---------------|---------------------|
| Kernel config | [ANALYZED] | [NOT_INSPECTED] |
| Kernel source | [NOT_INSPECTED] | [NOT_INSPECTED] |
| runit | [ANALYZED] | [NOT_INSPECTED] |
| XBPS | [ANALYZED] | [NOT_INSPECTED] |
| eudev | [ANALYZED] | [NOT_INSPECTED] |
| Network stack | [INSPECTING] | [NOT_INSPECTED] |
| Storage tools | [INSPECTING] | [NOT_INSPECTED] |
| Core libraries | [ANALYZED] | [NOT_INSPECTED] |
| Shell/utils | [INSPECTING] | [NOT_INSPECTED] |
| Graphics stack | [NOT_INSPECTED] | [NOT_INSPECTED] |

---

## 16. KEY FINDINGS & UNKNOWNs

### Confirmed
- Void Linux uses **runit** (not systemd) - simpler supervision model
- **XBPS** is the package manager - C implementation with libarchive/curl/ssl deps
- **eudev** (Gentoo fork of udev) for device management
- **glibc 2.38+** as libc - do not rewrite
- Kernel **6.12.11_1** with PREEMPT_VOLUNTARY, AppArmor, BPF, KVM
- **No Rust in kernel** yet (CONFIG_RUSTC_VERSION=0)
- squashfs + overlayfs for live system

### Unknown / Needs Investigation
- Exact kernel module list (not in extracted rootfs)
- Complete XBPS package list with versions
- Rust-for-Linux integration status for 6.12
- Performance baselines for benchmarks
- Full dependency graph with version constraints
- Secure Boot / module signing workflow

---

## 17. NEXT STEPS

1. ✅ Extract and analyze squashfs/ext3fs.img
2. ✅ Map filesystem structure and binaries
3. ✅ Identify kernel config and boot process
4. ✅ Document runit services and XBPS
5. ⏳ Obtain kernel source (void-linux/linux or kernel.org 6.12.11)
6. ⏳ Obtain XBPS source (void-linux/xbps)
7. ⏳ Obtain runit source (smarden.org/runit)
8. ⏳ Obtain eudev source (gentoo/eudev)
9. ⏳ Build complete dependency graph with versions
10. ⏳ Define Rust rewrite priorities with technical justification
11. ⏳ Set up benchmark infrastructure
12. ⏳ Assign NIM models to agents (DONE - see nim_model_assignment.md)

---

*Generated: 2026-12-06*
*Source: void-live-x86_64-20250202-base.iso analysis*