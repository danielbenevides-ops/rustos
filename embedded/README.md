# RustOS Embedded/IoT Support

Comprehensive embedded/IoT development support for RustOS, cross-compiled for ARM/ARM64/RISC-V architectures.

## Directory Structure

```
embedded/
├── yocto/              # Yocto/OpenEmbedded compatibility layer
├── buildroot/          # Buildroot integration
├── u-boot/             # U-Boot configuration
├── dtc/                # Device Tree Compiler
├── flash-tools/        # Flash tools (flashrom, dfu-util, openocd)
├── serial-console/     # Serial console tools (minicom, screen, picocom)
├── network/            # Network protocols (MQTT, CoAP, LwIP)
├── realtime-kernel/    # Real-time kernel (PREEMPT_RT)
├── watchdog/           # Watchdog support (softdog, hardware)
├── ota-updates/        # OTA updates (RAUC, swupdate)
├── toolchains/         # Cross-compilation toolchains
├── scripts/            # Build and deployment scripts
├── configs/            # Configuration files
└── docs/               # Documentation
```

## Supported Architectures

| Architecture | Toolchain | Status |
|-------------|-----------|--------|
| ARM (32-bit) | arm-linux-gnueabihf | ✅ |
| ARM64 (AArch64) | aarch64-linux-gnu | ✅ |
| RISC-V 64-bit | riscv64-linux-gnu | ✅ |
| RISC-V 32-bit | riscv32-linux-gnu | ✅ |

## Quick Start

```bash
# Build all components for ARM64
./scripts/build-all.sh --arch=aarch64

# Build Yocto layer
./scripts/build-yocto.sh --machine=qemuarm64

# Build Buildroot
./scripts/build-buildroot.sh --config=raspberrypi4_64_defconfig

# Flash firmware
./scripts/flash-firmware.sh --device=/dev/ttyUSB0 --firmware=output/images/firmware.bin
```

## Components Overview

### 1. Yocto/OpenEmbedded Compatibility Layer
- Custom meta-rustos layer
- BSP layers for common boards (Raspberry Pi, BeagleBone, etc.)
- RustOS package recipes
- Image recipes for minimal, development, and production images

### 2. Buildroot Integration
- Custom RustOS Buildroot configs
- Package definitions for RustOS components
- Toolchain generation
- Rootfs generation (ext4, squashfs, cpio)

### 3. U-Boot Configuration
- Board-specific defconfigs
- Environment configuration
- Boot scripts for RustOS
- Falcon mode support

### 4. Device Tree Compiler (DTC)
- DTC build from source
- RustOS device tree overlays
- Board-specific .dts files
- Compilation scripts

### 5. Flash Tools
- flashrom: SPI/I2C flash programming
- dfu-util: USB DFU flashing
- openocd: JTAG/SWD debugging and flashing
- Configuration for common probes (J-Link, ST-Link, FTDI)

### 6. Serial Console
- minicom configuration
- screen configuration
- picocom configuration
- Automated connection scripts

### 7. Network Protocols
- MQTT: Eclipse Mosquitto, paho.mqtt.rust
- CoAP: libcoap, rust-coap
- LwIP: Lightweight IP stack for bare metal

### 8. Real-Time Kernel
- PREEMPT_RT patch integration
- Kernel config for RT
- Latency testing tools
- Cyclictest integration

### 9. Watchdog
- Softdog kernel module
- Hardware watchdog drivers (IMX, BCM2835, etc.)
- Watchdog daemon (watchdogd)
- Health monitoring scripts

### 10. OTA Updates
- RAUC integration
- swupdate integration
- Bundle creation scripts
- Rollback mechanisms

## Cross-Compilation

All components are built using the cross-compilation toolchains in `toolchains/`. Each architecture has its own toolchain:

```bash
# Use ARM64 toolchain
export PATH=$PWD/toolchains/aarch64-linux-gnu/bin:$PATH
export CROSS_COMPILE=aarch64-linux-gnu-
export ARCH=arm64

# Build U-Boot
make -C u-boot/qemu_arm64_defconfig
make -C u-boot
```

## Board Support

| Board | Architecture | Yocto Machine | Buildroot Config | U-Boot Defconfig |
|-------|-------------|---------------|------------------|------------------|
| Raspberry Pi 4 | ARM64 | raspberrypi4-64 | raspberrypi4_64_defconfig | rpi_4_32b_defconfig |
| Raspberry Pi 3 | ARM | raspberrypi3 | raspberrypi3_defconfig | rpi_3_32b_defconfig |
| BeagleBone Black | ARM | beaglebone | beaglebone_defconfig | am335x_evm_defconfig |
| QEMU ARM64 | ARM64 | qemuarm64 | qemu_aarch64_virt_defconfig | qemu_arm64_defconfig |
| QEMU RISC-V64 | RISC-V | qemuriscv64 | qemu_riscv64_virt_defconfig | qemu-riscv64_smode_defconfig |
| SiFive HiFive Unleashed | RISC-V | hifive-unleashed | hifive_unleashed_defconfig | hifive_unleashed_defconfig |

## Documentation

- [Getting Started](docs/getting-started.md)
- [Yocto Layer](docs/yocto-layer.md)
- [Buildroot](docs/buildroot.md)
- [U-Boot](docs/u-boot.md)
- [Device Trees](docs/device-trees.md)
- [Flash Tools](docs/flash-tools.md)
- [Serial Console](docs/serial-console.md)
- [Network Protocols](docs/network-protocols.md)
- [Real-Time Kernel](docs/realtime-kernel.md)
- [Watchdog](docs/watchdog.md)
- [OTA Updates](docs/ota-updates.md)
- [Cross Compilation](docs/cross-compilation.md)