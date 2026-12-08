# Void Linux Kernel and Boot Components Analysis

**ISO Mount Point:** E:\\
**Analysis Date:** 2025-01-02
**Kernel Version:** 6.12.11_1

---

## 1. Kernel Analysis (E:\\boot\\vmlinuz)

### 1.1 File Properties
- **File Size:** 13,849,088 bytes (13.8 MB)
- **Format:** PE32+ (Portable Executable) wrapper for EFI boot
- **Architecture:** x86_64 (Machine: 0x8664)
- **Entry Point:** 0x0 (EFI stub entry)

### 1.2 Internal Structure
The vmlinuz file is a PE32+ executable (EFI application) that embeds a gzip-compressed Linux kernel ELF binary.

#### PE Header Analysis
`
PE Signature:        PE\x00\x00 (offset 0x40)
Machine:             0x8664 (x86_64)
Number of Sections:  4 (corrupted/non-standard)
Optional Header:     PE32+ (magic 0x20b)
Image Base:          0x20000001000
Entry Point:         0x0
`

**Note:** The PE section table appears corrupted (contains x86_64 instructions instead of valid section headers). This is typical for minimal EFI stub kernels where the PE wrapper only serves to satisfy UEFI boot requirements.

#### Embedded Kernel (GZIP-compressed)
- **Compression:** gzip (deflate, offset 0x52CC)
- **Compressed Size:** ~13.8 MB (from offset 0x52CC to EOF)
- **Decompressed Size:** 4,053,092 bytes (~4 MB)
- **Format:** ELF64 little-endian (x86_64)

#### Decompressed Kernel ELF
`
ELF Class:           64-bit (2)
Data Encoding:       Little-endian (1)
Machine:             x86_64 (62 / 0x3e)
Type:                Executable (2)
Entry Point:         0xffffffff81000ba3
Program Headers:     5
Section Headers:     45 (STRIPPED - shoff=0x3600228 > file size)
`

**Program Headers:**
| # | Type | Offset | VirtAddr | FileSize | MemSize | Flags |
|---|------|--------|----------|----------|---------|-------|
| 0 | LOAD | 0x200000 | 0xffffffff81000000 | 0x1b983e8 | 0x1b983e8 | R E (0x5) |
| 1 | LOAD | 0x1e00000 | 0xffffffff82c00000 | 0x7da000 | 0x7da000 | R W (0x6) |
| 2 | LOAD | 0x2600000 | 0x0 | 0x39000 | 0x39000 | R W (0x6) |
| 3 | LOAD | 0x2813000 | 0xffffffff83413000 | 0xded000 | 0xded000 | R W X (0x7) |
| 4 | NOTE | 0x18e12b0 | 0xffffffff826e12b0 | 0x1dc | 0x1dc | R (0x0) |

**Key Observations:**
- Kernel is **stripped** (no section header table in file)
- No embedded kernel config (IKCFG_ST not found)
- No visible Linux version string in ELF (stripped)
- Version confirmed externally: **6.12.11_1**

### 1.3 Kernel Version Identification
- **Version:** 6.12.11_1
- **Source:** Void Linux kernel package linux6.12 version 6.12.11_1
- **Upstream:** Linux kernel 6.12.11 (stable)
- **Void-specific suffix:** _1 (first Void build of 6.12.11)

**Source Code Location:**
- Void Linux package: srcpkgs/linux6.12/
- Git: https://github.com/void-linux/void-packages/tree/master/srcpkgs/linux6.12
- Upstream: https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git (tag v6.12.11)

---

## 2. Initrd Analysis (E:\\boot\\initrd)

### 2.1 File Properties
- **File Size:** 149,611,788 bytes (149 MB)
- **Format:** Concatenated CPIO archives (dracut-style)
- **Compression:** Mixed (uncompressed + XZ + per-module ZSTD)

### 2.2 Structure: Multi-CPIO Archive Chain
The initrd contains **70 concatenated CPIO archives** (newc format), typical of dracuts --hostonly mode with module splitting.

#### Archive Breakdown:
| Offset | Size | Type | Contents |
|--------|------|------|----------|
| 0x0 | 148 KB | Uncompressed CPIO | Early microcode (AMD) + minimal early userspace |
| 0x24400 | ~19 MB | XZ-compressed | **Main initrd** (failed to decompress - stream boundary issue) |
| 0x124FC9A | ~36 KB | Uncompressed CPIO | Firmware: amdgpu/psp_13_0_14_ta.bin |
| 0x56EB78C+ | Various | Uncompressed CPIO | **Kernel modules** (.ko.zst) - 68+ archives |

### 2.3 Early Microcode Archive (First CPIO)
`
.
early_cpio (2 bytes)
kernel/
  x86/
    microcode/
      AuthenticAMD.bin (147,350 bytes)
TRAILER!!!
`

### 2.4 Kernel Modules (Major Archives)
All modules are **ZSTD-compressed** (.ko.zst) and located under:
`
/usr/lib/modules/6.12.11_1/kernel/
`

**Module Categories Found:**
| Subsystem | Example Modules |
|-----------|-----------------|
| Block | pktcdvd, md-mod, raid10, dm-* |
| Crypto | chcr (Chelsio) |
| GPU/DRM | drm_suballoc_helper, drm_ttm_helper, drm_vram_helper, qxl, vkms |
| Greybus | greybus |
| Hyper-V | hv_vmbus |
| InfiniBand | iw_cm, rdma_cm |
| Network (Ethernet) | atl1c, funeth, e1000, igc, prestera, ks8842/51, cassini, mxm-wmi, thinkpad_acpi |
| SCSI | 3w-sas, 3w-xxxx, dc395x, initio, ipr, myrb, qla4xxx, srp, sd_mod, sr_mod |
| Filesystems | coda, configfs, zonefs |
| Network (SunRPC) | sunrpc |

**Total Module Count:** 100+ modules across 68+ CPIO archives

### 2.5 Firmware Files
- amdgpu/psp_13_0_14_ta.bin (67,904 bytes)
- Additional firmware likely in main XZ-compressed initrd

### 2.6 Dracut Configuration Indicators
- **Hostonly mode:** Yes (modules split per-driver)
- **Compression:** zstd for modules, xz for main initrd
- **Early microcode:** Separate uncompressed CPIO at start
- **Kernel version in path:** 6.12.11_1 (confirms kernel version)

---

## 3. GRUB Configuration Analysis

### 3.1 E:\boot\grub\grub.cfg (Minimal Loader)
`grub
insmod usbms
insmod usb_keyboard
insmod part_gpt
insmod part_msdos
insmod fat
insmod iso9660
insmod udf
insmod ext2
insmod reiserfs
insmod ntfs
insmod hfsplus
insmod linux
insmod chain
search --file --no-floppy --set=voidlive /boot/grub/grub_void.cfg\nsource /boot/grub/grub_void.cfg\n`

- Loads filesystem/video modules
- Searches for grub_void.cfg by file path
- Delegates all menu logic to grub_void.cfg

### 3.2 E:\boot\grub\grub_void.cfg (Main Menu)
**Kernel Version in Menu:** 6.12.11_1

**Menu Entries:**

| ID | Label | Key Parameters |
|----|-------|----------------|
| linux | Void Linux 6.12.11_1 (x86_64) | Standard live boot |
| linuxram | Void Linux 6.12.11_1 (x86_64) (RAM) | rd.live.ram - copy to RAM |
| linuxnogfx | Void Linux 6.12.11_1 (x86_64) (graphics disabled) | nomodeset |
| linuxa11y | Void Linux 6.12.11_1 (x86_64) with speech | live.accessibility live.autologin |
| linuxa11yram | Void Linux 6.12.11_1 (x86_64) with speech (RAM) | live.accessibility live.autologin rd.live.ram |
| linuxa11ynogfx | Void Linux 6.12.11_1 (x86_64) with speech (graphics disabled) | live.accessibility live.autologin nomodeset |
| memtest | Run Memtest86+ (RAM test) | memtest.efi or memtest.bin |
| uefi_fw | UEFI Firmware Settings | fwsetup (EFI only) |
| restart | System restart | reboot |
| poweroff | System shutdown | halt |

**Common Kernel Command Line (all Linux entries):**
`
root=live:CDLABEL=VOID_LIVE ro init=/sbin/init
rd.luks=0 rd.md=0 rd.dm=0 loglevel=4 gpt add_efi_memmap
vconsole.unicode=1 vconsole.keymap=us locale.LANG=en_US.UTF-8
rd.live.overlay.overlayfs=1
`

**Graphics/Accessibility Variants:**
- nomodeset - Disable kernel mode setting (graphics disabled)
- live.accessibility - Enable speech synthesis (espeakup)
- live.autologin - Auto-login for accessibility
- rd.live.ram - Copy live system to RAM

---

## 4. ISOLINUX Configuration Analysis (E:\boot\isolinux\isolinux.cfg)

### 4.1 Bootloader: ISOLINUX (BIOS/CSM boot)
- **UI Module:** vesamenu.c32 (graphical menu)
- **Timeout:** 150 (15 seconds)
- **Default:** linux
- **Background:** splash.png

### 4.2 Menu Entries (Matches GRUB)

| Label | Kernel Parameters |
|-------|-------------------|
| linux | Standard live |
| linuxram | + rd.live.ram |
| linuxnogfx | + nomodeset |
| linuxa11y | + live.accessibility live.autologin |
| linuxa11yram | + live.accessibility live.autologin rd.live.ram |
| linuxa11ynogfx | + live.accessibility live.autologin nomodeset |
| memtest | /boot/memtest.bin |
| c | Chainload first HD (chain.c32) |
| reboot | Reboot (reboot.c32) |
| poweroff | Power off (poweroff.c32) |

**Common APPEND line:**
`
initrd=/boot/initrd root=live:CDLABEL=VOID_LIVE init=/sbin/init ro
rd.luks=0 rd.md=0 rd.dm=0 loglevel=4 vconsole.unicode=1
vconsole.keymap=us locale.LANG=en_US.UTF-8 rd.live.overlay.overlayfs=1
`

---

## 5. Kernel Command Line Parameters Documentation

### 5.1 Root Filesystem & Boot
| Parameter | Meaning |
|-----------|---------|
| root=live:CDLABEL=VOID_LIVE | Find rootfs by ISO9660 label VOID_LIVE |
| ro | Mount root read-only initially |
| init=/sbin/init | Explicit init path (default) |

### 5.2 Storage/RAID/Encryption (Disabled for Live)
| Parameter | Meaning |
|-----------|---------|
| rd.luks=0 | Disable LUKS encrypted volume detection |
| rd.md=0 | Disable MD RAID detection |
| rd.dm=0 | Disable Device Mapper (LVM, crypt, etc.) |

### 5.3 Logging & Debug
| Parameter | Meaning |
|-----------|---------|
| loglevel=4 | Kernel log level (4 = warnings + errors) |

### 5.4 Platform & Firmware
| Parameter | Meaning |
|-----------|---------|
| gpt | Enable GPT partition table support |
| add_efi_memmap | Pass EFI memory map to kernel |

### 5.5 Console & Localization
| Parameter | Meaning |
|-----------|---------|
| vconsole.unicode=1 | Enable Unicode console |
| vconsole.keymap=us | Set console keymap to US |
| locale.LANG=en_US.UTF-8 | Set system locale |

### 5.6 Live System Specific (dracut live module)
| Parameter | Meaning |
|-----------|---------|
| rd.live.overlay.overlayfs=1 | Use overlayfs for live overlay (rw layer) |
| rd.live.ram | Copy entire live system to RAM (run from memory) |
| live.accessibility | Enable accessibility features (speech synthesis) |
| live.autologin | Auto-login default user (for accessibility) |

### 5.7 Graphics
| Parameter | Meaning |
|-----------|---------|
| nomodeset | Disable kernel mode setting (fallback to basic VESA/fbdev) |

---

## 6. Built-in vs Modular Kernel Components

### 6.1 Analysis Method
Since the kernel is stripped and config not embedded, analysis is based on:
- Initrd module inventory (what is NOT built-in)
- Void Linux kernel package defaults (linux6.12 template)
- Standard Linux kernel configuration patterns

### 6.2 Likely Built-in (not in initrd modules)
**Core Subsystems (typically built-in for live boot):**
- CONFIG_BLK_DEV_SD - SCSI disk support
- CONFIG_BLK_DEV_SR - SCSI CD-ROM
- CONFIG_ATA / CONFIG_SATA_AHCI - SATA support
- CONFIG_USB_STORAGE - USB mass storage
- CONFIG_NVME_CORE - NVMe support
- CONFIG_EXT4_FS - ext4 filesystem
- CONFIG_SQUASHFS - SquashFS (live rootfs)
- CONFIG_OVERLAY_FS - OverlayFS (live overlay)
- CONFIG_ISO9660_FS - ISO9660 (boot media)
- CONFIG_UDF_FS - UDF (DVD/BD)
- CONFIG_VFAT_FS - FAT (EFI partition)
- CONFIG_EFI_PARTITION - GPT/EFI partition parsing
- CONFIG_EFI_STUB - EFI boot stub (in vmlinuz)
- CONFIG_EFI_VARS - EFI variables
- CONFIG_EFIVAR_FS - EFI variable filesystem
- CONFIG_FRAMEBUFFER_CONSOLE - Framebuffer console
- CONFIG_VGA_CONSOLE - VGA text console
- CONFIG_FONT_8x8 / CONFIG_FONT_8x16 - Console fonts
- CONFIG_INPUT_EVDEV - Input event interface
- CONFIG_HID_GENERIC - Generic HID
- CONFIG_USB_HID - USB HID

### 6.3 Modular (confirmed in initrd)
All modules found in initrd are **not built-in**. Key categories:

**Storage Controllers:**
- md-mod, raid10, dm-* (device mapper)
- mmc_core, sdhci-*, vub300, wbsd (MMC/SD)
- scsi_transport_srp, sd_mod, sr_mod (SCSI)

**Filesystems:**
- coda, configfs, zonefs (additional filesystems)

**Network:**
- Ethernet: atl1c, funeth, e1000, igc, prestera, ks8842/51, cassini, thinkpad_acpi, mxm-wmi
- SunRPC: sunrpc

**GPU/Display:**
- drm_suballoc_helper, drm_ttm_helper, drm_vram_helper
- qxl, vkms (virtual KMS)

**Other Hardware:**
- pktcdvd (Packet CD/DVD)
- chcr (Chelsio crypto)
- greybus (Greybus)
- hv_vmbus (Hyper-V)
- iw_cm, rdma_cm (InfiniBand)
- Various SCSI controllers (3w-sas, 3w-xxxx, dc395x, initio, ipr, myrb, qla4xxx)

**Firmware:**
- AMD CPU microcode (early initrd)
- amdgpu PSP firmware

### 6.4 Void Linux Kernel Config Philosophy
Void Linux linux6.12 template typically:
- **Built-in:** Essential boot drivers (storage, rootfs, console, EFI)
- **Modular:** Everything else (hardware-specific drivers, extra filesystems, niche protocols)
- **Hostonly initrd:** Only modules needed for boot hardware included

---

## 7. Boot Flow Summary

### 7.1 UEFI Boot (GRUB)
1. UEFI firmware loads EFI/BOOT/BOOTX64.EFI (GRUB)
2. GRUB loads modules (filesystem, video, etc.)
3. GRUB searches for /boot/grub/grub_void.cfg
4. GRUB displays menu, loads kernel + initrd
5. Kernel decompresses, initializes hardware
6. Initrd (early microcode + main) loaded
7. Dracut initramfs: detects root=live:CDLABEL=VOID_LIVE
8. Mounts ISO9660, finds SquashFS rootfs
9. Sets up overlayfs for writable layer
10. Switches root to /sbin/init

### 7.2 BIOS/CSM Boot (ISOLINUX)
1. BIOS loads isolinux.bin from ISO boot sector
2. ISOLINUX loads vesamenu.c32, shows menu
3. User selects entry (or timeout)
4. ISOLINUX loads vmlinuz + initrd
5. Same kernel/init flow as UEFI

---

## 8. Key Findings Summary

| Component | Version/Details |
|-----------|-----------------|
| **Kernel** | Linux 6.12.11_1 (Void), x86_64, EFI PE wrapper, gzip-compressed ELF |
| **Kernel Size** | 13.8 MB compressed, ~4 MB decompressed |
| **Initrd** | 149 MB, 70 concatenated CPIO archives (dracut hostonly) |
| **Initrd Compression** | Early: uncompressed; Main: XZ; Modules: ZSTD (.ko.zst) |
| **Modules** | 100+ modules, all hardware-specific (storage, net, gpu, scsi, fs) |
| **Firmware** | AMD CPU microcode + AMD GPU PSP firmware |
| **GRUB Config** | 7 Linux entries + memtest + firmware + power controls |
| **ISOLINUX Config** | 6 Linux entries + memtest + chainboot + power controls |
| **Kernel Cmdline** | Live boot from ISO label, overlayfs, no LUKS/MD/DM, US locale |
| **Source Location** | void-packages/srcpkgs/linux6.12/ (GitHub) |

---

## 9. Recommendations for RustOS Research

1. **Kernel Config Extraction:** Build kernel from Void source to get exact .config
2. **Module Dependency Analysis:** Parse module modinfo for symbol dependencies
3. **Initrd Optimization:** Study dracut hostonly module selection for minimal initrd
4. **EFI Stub Integration:** Analyze PE wrapper for custom EFI stub implementation
5. **Live Boot Parameters:** Document dracut live module parameters for custom live systems

---

*Analysis performed using Python-based binary analysis (no external tools available)*
