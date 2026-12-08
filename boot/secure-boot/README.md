# RUSTOS Secure Boot Setup

This directory contains scripts and configuration for Secure Boot support in RUSTOS.

## Overview

Secure Boot ensures only signed bootloaders and kernels can execute. RUSTOS supports:

- **Shim** - Microsoft-signed first-stage bootloader
- **MOK (Machine Owner Key)** - User-enrolled keys for custom kernels
- **Kernel/Module Signing** - All kernel modules must be signed
- **systemd-boot/GRUB2** - Both bootloaders supported with Secure Boot

## Quick Start

### 1. Generate MOK Keys

```bash
cd /h/rustos/boot/secure-boot
./generate-mok.sh
```

This creates:
- `MOK.priv` - Private key (KEEP SECURE!)
- `MOK.pem` - Certificate (PEM)
- `MOK.der` - Certificate (DER) for enrollment
- `MOK.pub` - Public key for kernel signing

### 2. Enroll MOK in Firmware

```bash
./enroll-mok.sh --import
```

Reboot and complete enrollment in MokManager (blue screen):
1. Select "Enroll MOK"
2. Select "Continue" → "Yes"
3. Enter the one-time password
4. Select "Reboot"

### 3. Verify Enrollment

```bash
./enroll-mok.sh --test
```

### 4. Sign Kernel and Bootloaders

```bash
./sign-kernel.sh --all
```

Or sign individual files:
```bash
./sign-kernel.sh --kernel /boot/vmlinuz-rustos --initrd /boot/initramfs-rustos.img
```

## File Structure

```
secure-boot/
├── generate-mok.sh      # Generate MOK key pair
├── enroll-mok.sh        # Enroll MOK in UEFI firmware
├── sign-kernel.sh       # Sign kernel/initramfs/bootloaders
├── shim.cfg             # Shim configuration
├── MOK.der              # Certificate for enrollment (generated)
├── MOK.priv             # Private key (generated, KEEP SECURE!)
├── MOK.pem              # Certificate PEM (generated)
├── MOK.pub              # Public key for verification (generated)
└── README.md            # This file
```

## Secure Boot Flow

```
UEFI Firmware
    │
    ▼
Shim (Microsoft-signed)
    │
    ├── Verifies GRUB2 signature against db/MOK
    │
    ▼
GRUB2 / systemd-boot (signed with MOK)
    │
    ├── Loads kernel (verified against MOK)
    │
    ▼
Kernel (signed with MOK)
    │
    ├── Verifies module signatures
    │
    ▼
Initramfs / Root FS
```

## Key Management

### Backup Keys

```bash
# Backup to encrypted storage
tar -czf mok-backup.tar.gz MOK.priv MOK.pem
gpg --encrypt --recipient your@email.com mok-backup.tar.gz
```

### Rotate Keys

1. Generate new keys: `./generate-mok.sh --force`
2. Sign new artifacts: `./sign-kernel.sh --all`
3. Enroll new MOK: `./enroll-mok.sh --import`
4. Remove old MOK after verification: `./enroll-mok.sh --delete -f old-MOK.der`

### Hardware Security Module (HSM)

For production, use HSM-backed keys:

```bash
# With PKCS#11 (e.g., YubiKey, Nitrokey)
sbsign --key pkcs11:token=MyToken --cert MOK.pem --output kernel.signed vmlinuz
```

## Shim Configuration

The `shim.cfg` file configures shim behavior:

- `ALLOW_UNSIGNED=0` - Disable in production!
- `VERIFY_KERNEL=1` - Require signed kernels
- `LOADER_PATH_1` - Primary bootloader (GRUB2)

To embed in shim:
```bash
# Rebuild shim with custom config
make VENDOR_CERT_FILE=MOK.der VENDOR_DB_FILE=db.esl
```

## Kernel Signing Integration

### Dracut (initramfs generator)

Add to `/etc/dracut.conf.d/rustos-secureboot.conf`:
```bash
install_items+=" /etc/secureboot/MOK.priv /etc/secureboot/MOK.pem "
```

### systemd-stub (Unified Kernel Images)

```ini
# /etc/kernel/install.d/50-rustos-uki.install
[UKI]
output=/efi/EFI/RUSTOS/rustos.efi
linux=/boot/vmlinuz-rustos
initrd=/boot/initramfs-rustos.img
cmdline=root=UUID=... rw quiet
sign_key=/etc/secureboot/MOK.priv
sign_cert=/etc/secureboot/MOK.pem
```

### GRUB2 Verification

GRUB2 will verify kernel signatures when:
- `check_signatures=enforce` is set
- `trust pubkey` is loaded with MOK public key

## Troubleshooting

### "Secure Boot not enabled"
- Enable Secure Boot in UEFI firmware settings
- Ensure UEFI mode (not CSM/Legacy)

### "MOK enrollment failed"
- Check mokutil is installed: `apt install mokutil` / `dnf install mokutil`
- Ensure running as root
- Try with explicit password: `./enroll-mok.sh --import --password "temp123"`

### "Signature verification failed"
- Verify correct certificate: `sbverify --cert MOK.pem file.efi`
- Check file wasn't corrupted: `sha256sum file.efi`
- Re-sign: `./sign-kernel.sh --clean --all`

### "Shim not found"
- Install shim: `apt install shim-signed` / `dnf install shim-x64`
- Or download from: https://github.com/rhboot/shim/releases

### Dual-boot with Windows
- Windows uses Microsoft keys in `db`
- Add RUSTOS MOK to `MokList` (not `db`)
- Shim will fallback to MOK for GRUB2

## References

- [UEFI Secure Boot](https://uefi.org/specs/UEFI/2.10/32_Secure_Boot.html)
- [Shim Documentation](https://github.com/rhboot/shim)
- [mokutil](https://github.com/lcp/mokutil)
- [sbsigntools](https://git.kernel.org/pub/scm/linux/kernel/git/jejb/sbsigntools.git/)
- [Kernel Module Signing](https://www.kernel.org/doc/html/latest/admin-guide/module-signing.html)

## Security Checklist

- [ ] MOK.priv stored offline/encrypted
- [ ] ALLOW_UNSIGNED=0 in production shim.cfg
- [ ] Kernel modules signed (CONFIG_MODULE_SIG=y)
- [ ] Kernel lockdown mode enabled (CONFIG_LOCK_DOWN_KERNEL=y)
- [ ] UEFI firmware password set
- [ ] Secure Boot enabled in firmware
- [ ] Regular key rotation schedule
- [ ] Audit enrolled MOKs periodically