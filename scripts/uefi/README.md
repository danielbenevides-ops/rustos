# RUSTOS UEFI Boot Scripts

Complete UEFI boot setup for RUSTOS including GRUB, Secure Boot, dual-boot detection, and fallback BIOS.

## Scripts Overview

| Script | Purpose |
|--------|---------|
| `install-all.sh` | Master script - runs everything |
| `build-grub-efi.sh` | Build GRUB EFI binary (x86_64-efi) with required modules |
| `create-grub-config.sh` | Generate `/boot/grub/grub.cfg` with UEFI entries |
| `setup-efi-boot.sh` | Create BOOTX64.EFI in `/EFI/BOOT/` |
| `secure-boot-setup.sh` | Secure Boot: shim + MOK enrollment |
| `add-efi-boot-entry.sh` | UEFI boot variables via efibootmgr |
| `test-ovmf.sh` | Test with OVMF/QEMU |
| `fallback-bios.sh` | Fallback BIOS: grub-mkrescue i386-pc |
| `dual-boot-detect.sh` | os-prober for Windows/Linux detection |

## Quick Start

```bash
# Full installation (recommended)
sudo ./install-all.sh

# Minimal (no Secure Boot, no BIOS fallback)
./install-all.sh minimal

# Test with QEMU
./install-all.sh test basic
./install-all.sh test secure    # Secure Boot test
./install-all.sh test headless  # CI-friendly
```

## Detailed Usage

### 1. Build GRUB EFI Binary
```bash
./build-grub-efi.sh
```
Creates:
- `dist/boot/grub/uefi/grubx64.efi` (standalone)
- `dist/boot/grub/uefi/BOOTX64.EFI` (UEFI fallback)
- `dist/boot/grub/uefi/EFI/BOOT/BOOTX64.EFI` (standard path)
- `dist/boot/grub/uefi/modular/` (grub.efi + modules)

Modules included: `part_gpt`, `part_msdos`, `fat`, `ext2`, `normal`, `chain`, `efi_gop`, `efi_uga`, `video`, `gfxterm`, `font`, `png`, `jpeg`, `search`, `search_fs_uuid`, `search_label`, `search_fs_file`, `linux`, `linuxefi`, `configfile`, `terminal`, `echo`, `test`, `true`, `false`, `help`, `halt`, `reboot`, `sleep`, `keystatus`, `ls`, `cat`, `printf`, plus encryption, LVM, RAID, filesystems.

### 2. Create GRUB Configuration
```bash
./create-grub-config.sh
```
Generates `/boot/grub/grub.cfg` with:
- UEFI platform detection
- Secure Boot detection
- Serial console: `console=ttyS0,115200 console=tty0`
- Kernel params: `root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img`
- LUKS/LVM/RAID support
- Recovery, debug, fallback entries
- Minimal text mode theme (yamiwall #d9577c)

Environment variables:
```bash
ROOT_LABEL=RUSTOS_ROOT ROOT_UUID=xxx LUKS_UUID=yyy ./create-grub-config.sh
```

### 3. Set Up EFI Boot Entry
```bash
# Prepare dist structure
./setup-efi-boot.sh

# Deploy to ESP (requires root)
ESP_MOUNT=/boot/efi ./setup-efi-boot.sh
```
Creates standard UEFI structure:
```
/EFI/BOOT/BOOTX64.EFI      # Fallback bootloader
/EFI/BOOT/grubx64.efi      # GRUB direct
/EFI/BOOT/shimx64.efi      # Secure Boot shim
/EFI/BOOT/mmx64.efi        # MokManager
/EFI/BOOT/shim.cfg         # Chainload config
/EFI/BOOT/MOK.der          # For enrollment
/EFI/BOOT/startup.nsh      # Auto-boot script
```

### 4. Secure Boot Setup
```bash
# Full setup (generate keys, build shim, sign, deploy)
./secure-boot-setup.sh

# Or step by step:
./secure-boot-setup.sh --generate-keys   # Generate MOK keys
./secure-boot-setup.sh --build-shim      # Prepare shim
./secure-boot-setup.sh --sign-bootloader # Sign GRUB
./secure-boot-setup.sh --sign-kernel     # Sign kernel/initramfs
./secure-boot-setup.sh --deploy          # Deploy to dist

# Enroll in firmware (requires reboot)
sudo ./secure-boot-setup.sh --enroll-mok

# Verify enrollment
./secure-boot-setup.sh --verify-mok
```

### 5. Add UEFI Boot Entries
```bash
# Auto-detect ESP and add all entries
sudo ./add-efi-boot-entry.sh

# Specific actions:
./add-efi-boot-entry.sh --list        # List current entries
./add-efi-boot-entry.sh --clean       # Remove old RUSTOS entries
./add-efi-boot-entry.sh --grub        # Add GRUB entry only
./add-efi-boot-entry.sh --shim        # Add Secure Boot entry
./add-efi-boot-entry.sh --fallback    # Add BOOTX64.EFI entry
./add-efi-boot-entry.sh --order       # Set boot order
./add-efi-boot-entry.sh --next "RUSTOS (Secure Boot)"  # One-time boot
./add-efi-boot-entry.sh --backup      # Backup NVRAM
```

### 6. Test with OVMF/QEMU
```bash
# Basic UEFI test
./test-ovmf.sh basic

# Secure Boot test
./test-ovmf.sh secure

# Headless (serial console, CI-friendly)
./test-ovmf.sh headless

# GRUB shell debugging
./test-ovmf.sh grub-shell
```

Requirements:
- `qemu-system-x86_64`
- `ovmf` package (OVMF_CODE.fd, OVMF_VARS.fd)
- `ovmf` with Secure Boot variant for secure test

### 7. Fallback BIOS (i386-pc)
```bash
# Build everything
./fallback-bios.sh

# Specific:
./fallback-bios.sh --core       # core.img only
./fallback-bios.sh --standalone # grub-bios.img
./fallback-bios.sh --iso        # BIOS-only ISO
./fallback-bios.sh --hybrid     # UEFI+BIOS hybrid ISO
./fallback-bios.sh --test       # Test BIOS ISO in QEMU
```

Creates:
- `target/iso/rustos-bios.iso` (BIOS-only)
- `target/iso/rustos-hybrid.iso` (UEFI + BIOS)

### 8. Dual-Boot Detection
```bash
# Full detection (best with root)
sudo ./dual-boot-detect.sh

# List detected OSes
./dual-boot-detect.sh --list

# Verify generated entries
./dual-boot-detect.sh --verify
```

Generates `custom.cfg` with entries for detected Windows/Linux systems, included automatically in GRUB menu under "Other Operating Systems".

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `PROJECT_ROOT` | Auto | Project root directory |
| `BUILD_DIR` | `target/bootloader` | Build directory |
| `DIST_DIR` | `dist/boot` | Distribution output |
| `ISO_DIR` | `target/iso` | ISO output |
| `WORK_DIR` | `target/bootloader/work` | Work directory |
| `ESP_MOUNT` | `/boot/efi` | ESP mount point |
| `ESP_DEVICE` | Auto | ESP block device |
| `ESP_PARTITION` | `1` | ESP partition number |
| `ROOT_LABEL` | `RUSTOS_ROOT` | Root filesystem label |
| `ROOT_UUID` | | Root filesystem UUID |
| `LUKS_UUID` | | LUKS UUID |
| `LUKS_NAME` | `rustos` | LUKS mapper name |
| `LVM_VG` | `rustos` | LVM volume group |
| `LVM_LV` | `root` | LVM logical volume |
| `KERNEL_PARAMS` | | Extra kernel parameters |
| `RUSTOS_VERSION` | `dev` | Version string |

## Prerequisites

### Required Packages (Ubuntu/Debian)
```bash
sudo apt install grub-efi-amd64 grub-efi-amd64-signed \
    efibootmgr os-prober mokutil sbsigntool \
    qemu-system-x86_64 ovmf xorriso
```

### Required Packages (Fedora)
```bash
sudo dnf install grub2-efi-x64 grub2-efi-x64-modules \
    efibootmgr os-prober mokutil sbsigntools \
    qemu-system-x86_64 edk2-ovmf xorriso
```

### Required Packages (Arch)
```bash
sudo pacman -S grub efibootmgr os-prober mokutil sbsigntools \
    qemu-system-x86_64 edk2-ovmf xorriso
```

## Secure Boot Notes

1. **MOK Enrollment Process:**
   - Run `./secure-boot-setup.sh --enroll-mok`
   - Set a one-time password
   - Reboot
   - MokManager (blue screen) appears
   - Select "Enroll MOK" → "Continue" → "Yes"
   - Enter password
   - Select "Reboot"

2. **Verification:**
   - `mokutil --sb-state` should show "SecureBoot enabled"
   - `./secure-boot-setup.sh --verify-mok` confirms enrollment

3. **Key Management:**
   - Private key: `target/bootloader/work/mok/MOK.priv` (keep secure!)
   - Public cert: `target/bootloader/work/mok/MOK.der` (for enrollment)
   - Backup keys to offline storage

## Troubleshooting

### GRUB doesn't appear
- Check `efibootmgr -v` for boot entries
- Verify ESP has `/EFI/BOOT/BOOTX64.EFI`
- Try `./add-efi-boot-entry.sh --verify`

### Secure Boot fails
- Ensure MOK is enrolled: `mokutil --list-enrolled`
- Check shim is signed: `sbverify --list /EFI/BOOT/shimx64.efi`
- Verify kernel signatures: `sbverify --list /boot/vmlinuz-rustos`

### Dual-boot not detected
- Run with root: `sudo ./dual-boot-detect.sh`
- Check os-prober output: `sudo os-prober`
- Manually add entries to `custom.cfg`

### QEMU test fails
- Install OVMF: `ls /usr/share/ovmf/`
- Enable KVM: ensure user in `kvm` group
- Use headless mode for CI: `QEMU_DISPLAY=none ./test-ovmf.sh headless`

## File Structure After Installation

```
dist/boot/grub/uefi/
├── grubx64.efi                    # Standalone GRUB
├── BOOTX64.EFI                    # Fallback copy
├── EFI/BOOT/
│   ├── BOOTX64.EFI                # Standard UEFI fallback
│   ├── grubx64.efi                # GRUB direct
│   ├── shimx64.efi                # Secure Boot shim
│   ├── mmx64.efi                  # MokManager
│   ├── fbx64.efi                  # Fallback bootloader
│   ├── shim.cfg                   # Chainload config
│   ├── MOK.der                    # MOK certificate
│   └── startup.nsh                # Auto-boot script
├── modular/
│   ├── boot/grub/grub.efi         # Modular GRUB core
│   ├── boot/grub/grub.cfg         # Full config
│   └── boot/grub/*.mod            # GRUB modules
└── boot/grub/
    ├── grub.cfg                   # Embedded config
    └── themes/rustos/             # Theme assets

target/iso/
├── rustos-bios.iso                # BIOS-only ISO
└── rustos-hybrid.iso              # UEFI+BIOS hybrid ISO

target/bootloader/work/mok/
├── MOK.priv                       # Private key (600)
├── MOK.pem                        # Certificate
├── MOK.der                        # DER for enrollment
├── MOK.pub                        # Public key
├── MOK.esl                        # EFI Signature List
└── MOK.auth                       # Authenticated variable
```

## Integration with ISO Builder

The `build.sh` in `boot/` directory integrates these components for ISO creation. See `../boot/build.sh` for full ISO build process.