# RUSTOS Architecture Support

This directory contains architecture-specific configurations for RUSTOS, supporting ARM64 (aarch64) and RISC-V (riscv64) architectures.

## Directory Structure

```
arch/
├── aarch64/                    # ARM64 architecture support
│   ├── xbps/                   # xbps target definitions
│   │   ├── target.json         # Target metadata (JSON)
│   │   └── target.conf         # xbps-src configuration
│   ├── toolchain/              # Cross-compilation toolchains
│   │   ├── aarch64-linux-musl.cmake    # CMake toolchain
│   │   ├── rust-toolchain.toml         # Rust toolchain
│   │   └── cross-compile.sh            # Environment setup script
│   ├── kernel/                 # Kernel configurations
│   │   └── defconfig           # Linux kernel defconfig
│   ├── bootloader/             # Bootloader configurations
│   │   └── grub.cfg            # GRUB2 UEFI configuration
│   ├── dtb/                    # Device tree blobs
│   │   ├── qemu-virt.dts       # QEMU virt machine
│   │   └── bcm2711-rpi-4-b.dts # Raspberry Pi 4
│   ├── firmware/               # Firmware configurations
│   │   ├── atf-config.mk       # ARM Trusted Firmware
│   │   └── edk2-config.txt     # EDK2 UEFI
│   ├── qemu/                   # QEMU test scripts
│   │   └── run-qemu.sh         # QEMU launch script
│   ├── packages/               # Package bootstrap
│   │   └── bootstrap.sh        # Base system bootstrap
│   ├── mkiso/                  # ISO build profiles
│   │   └── profiles.toml       # mkiso profiles
│   └── ci/                     # CI integration
│       └── cross-build.yml     # GitHub Actions workflow
│
└── riscv64/                    # RISC-V architecture support
    ├── xbps/                   # xbps target definitions
    │   ├── target.json         # Target metadata (JSON)
    │   └── target.conf         # xbps-src configuration
    ├── toolchain/              # Cross-compilation toolchains
    │   ├── riscv64-linux-musl.cmake    # CMake toolchain
    │   ├── rust-toolchain.toml         # Rust toolchain
    │   └── cross-compile.sh            # Environment setup script
    ├── kernel/                 # Kernel configurations
    │   └── defconfig           # Linux kernel defconfig
    ├── bootloader/             # Bootloader configurations
    │   ├── grub.cfg            # GRUB2 UEFI configuration
    │   └── u-boot.cfg          # U-Boot configuration
    ├── dtb/                    # Device tree blobs
    │   ├── qemu-virt.dts       # QEMU virt machine
    │   ├── sifive-hifive-unmatched.dts # SiFive HiFive Unmatched
    │   └── starfive-jh7100.dts # StarFive JH7100 (VisionFive 2)
    ├── firmware/               # Firmware configurations
    │   ├── opensbi-config.mk   # OpenSBI configuration
    │   └── u-boot-config.mk    # U-Boot configuration
    ├── qemu/                   # QEMU test scripts
    │   └── run-qemu.sh         # QEMU launch script
    ├── packages/               # Package bootstrap
    │   └── bootstrap.sh        # Base system bootstrap
    ├── mkiso/                  # ISO build profiles
    │   └── profiles.toml       # mkiso profiles
    └── ci/                     # CI integration
        └── cross-build.yml     # GitHub Actions workflow
```

## Quick Start

### Cross-Compilation Environment

```bash
# ARM64
source arch/aarch64/toolchain/cross-compile.sh

# RISC-V
source arch/riscv64/toolchain/cross-compile.sh
```

### Build Bootstrap Packages

```bash
# ARM64
./arch/aarch64/packages/bootstrap.sh

# RISC-V
./arch/riscv64/packages/bootstrap.sh
```

### Build Kernel

```bash
# ARM64
cd /h/rustos/kernel/rust
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- defconfig
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- -j$(nproc)

# RISC-V
cd /h/rustos/kernel/rust
make ARCH=riscv CROSS_COMPILE=riscv64-linux-gnu- defconfig
make ARCH=riscv CROSS_COMPILE=riscv64-linux-gnu- -j$(nproc)
```

### Build ISO

```bash
# ARM64
cd /h/rustos/mkiso-rust/rust_faithful
./target/release/rustos-mkiso.exe build \
  --arch aarch64 \
  --profile arm64-uefi \
  --config /h/rustos/arch/aarch64/mkiso/profiles.toml \
  --output /h/rustos/iso

# RISC-V
cd /h/rustos/mkiso-rust/rust_faithful
./target/release/rustos-mkiso.exe build \
  --arch riscv64 \
  --profile riscv64-uefi \
  --config /h/rustos/arch/riscv64/mkiso/profiles.toml \
  --output /h/rustos/iso
```

### Run QEMU Tests

```bash
# ARM64 (QEMU virt)
./arch/aarch64/qemu/run-qemu.sh \
  --machine virt \
  --kernel /h/rustos/kernel/rust/arch/arm64/boot/Image \
  --initrd /h/rustos/iso/boot/initramfs-*.img \
  --dtb /usr/share/qemu/dtb/qemu-virt.dtb \
  --drive /h/rustos/iso/rustos-arm64-uefi.iso \
  --bios /usr/share/qemu/efi-aarch64/QEMU_EFI.fd

# RISC-V (QEMU virt)
./arch/riscv64/qemu/run-qemu.sh \
  --machine virt \
  --kernel /h/rustos/kernel/rust/arch/riscv/boot/Image \
  --initrd /h/rustos/iso/boot/initramfs-*.img \
  --dtb /usr/share/qemu/dtb/qemu-virt.dtb \
  --drive /h/rustos/iso/rustos-riscv64-uefi.iso \
  --bios /usr/lib/riscv64-linux-gnu/opensbi/generic/fw_jump.bin
```

## Supported Platforms

### ARM64 (aarch64)

| Platform | Machine Type | Firmware | Status |
|----------|-------------|----------|--------|
| QEMU virt | `virt` | ATF + EDK2 | ✅ Supported |
| Raspberry Pi 4 | `raspi4b` | ATF + EDK2 | ✅ Supported |

### RISC-V (riscv64)

| Platform | Machine Type | Firmware | Status |
|----------|-------------|----------|--------|
| QEMU virt | `virt` | OpenSBI + U-Boot | ✅ Supported |
| SiFive HiFive Unmatched | `sifive-hifive-unmatched` | OpenSBI + U-Boot | ✅ Supported |
| StarFive JH7100 (VisionFive 2) | `starfive-jh7100` | OpenSBI + U-Boot | ✅ Supported |

## Build Profiles

### ARM64 Profiles
- `arm64-uefi` - Minimal UEFI live system
- `arm64-uefi-desktop` - Full desktop environment (niri, waybar, foot)
- `arm64-uefi-dev` - Desktop + development tools (rust, gcc, llvm)
- `raspi4` - Raspberry Pi 4 optimized

### RISC-V Profiles
- `riscv64-uefi` - Minimal UEFI live system
- `riscv64-uefi-desktop` - Full desktop environment
- `riscv64-uefi-dev` - Desktop + development tools
- `sifive-hifive-unmatched` - SiFive HiFive Unmatched optimized
- `starfive-jh7100` - StarFive JH7100 (VisionFive 2) optimized

## CI/CD Integration

Both architectures include GitHub Actions workflows (`.github/workflows/cross-build.yml`) that:

1. Set up cross-compilation environment
2. Build xbps-src package builder
3. Bootstrap base system packages
4. Build kernel
5. Build mkiso tool
6. Build ISO images for all profiles
7. Run QEMU tests on multiple platforms
8. Run unit and integration tests
9. Deploy releases on main branch

## Toolchain Requirements

### ARM64
- `gcc-aarch64-linux-gnu`
- `g++-aarch64-linux-gnu`
- `binutils-aarch64-linux-gnu`
- `libc6-dev-arm64-cross`
- `qemu-user-static` (qemu-aarch64-static)
- `qemu-system-arm`
- `qemu-efi-aarch64`
- Rust target: `aarch64-unknown-linux-musl`

### RISC-V
- `gcc-riscv64-linux-gnu`
- `g++-riscv64-linux-gnu`
- `binutils-riscv64-linux-gnu`
- `libc6-dev-riscv64-cross`
- `qemu-user-static` (qemu-riscv64-static)
- `qemu-system-misc`
- `opensbi`
- `u-boot-tools`
- Rust target: `riscv64gc-unknown-linux-musl`

## Device Tree Compilation

```bash
# ARM64
dtc -I dts -O dtb -o qemu-virt.dtb arch/aarch64/dtb/qemu-virt.dts
dtc -I dts -O dtb -o bcm2711-rpi-4-b.dtb arch/aarch64/dtb/bcm2711-rpi-4-b.dts

# RISC-V
dtc -I dts -O dtb -o qemu-virt.dtb arch/riscv64/dtb/qemu-virt.dts
dtc -I dts -O dtb -o sifive-hifive-unmatched.dtb arch/riscv64/dtb/sifive-hifive-unmatched.dts
dtc -I dts -O dtb -o starfive-jh7100.dtb arch/riscv64/dtb/starfive-jh7100.dts
```

## Firmware Building

### ARM Trusted Firmware (ATF)
```bash
cd arm-trusted-firmware
make PLAT=qemu DEBUG=0 bl1 bl2 bl31
```

### EDK2
```bash
cd edk2
source edksetup.sh
build -p ArmPlatformPkg/ArmVirtQemu/ArmVirtQemu.dsc -a AARCH64 -t GCC5
```

### OpenSBI
```bash
cd opensbi
make PLATFORM=generic FW_PAYLOAD_PATH=/path/to/u-boot.bin
```

### U-Boot
```bash
cd u-boot
make qemu-riscv64_defconfig
make CROSS_COMPILE=riscv64-linux-gnu-
```

## License

All configuration files in this directory are part of RUSTOS and licensed under the same terms as the main project.