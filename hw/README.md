# RUSTOS Hardware Enablement Packages

This directory contains xbps packages for comprehensive hardware enablement on RUSTOS.

## Package Structure

```
hw/
├── gpu/                 # GPU drivers
│   ├── template         # Meta-package
│   ├── amdgpu/          # AMD GPU (amdgpu)
│   ├── nouveau/         # NVIDIA GPU (nouveau)
│   ├── i915/            # Intel GPU (i915)
│   └── virtio-gpu/      # VirtIO GPU
├── wifi/                # WiFi firmware
│   ├── template         # Meta-package
│   ├── ath9k/           # Atheros 802.11n
│   ├── ath10k/          # Atheros 802.11ac
│   ├── iwlwifi/         # Intel Wireless
│   └── rtl88xx/         # Realtek 802.11ac
├── audio/               # Audio stack
│   ├── template         # Meta-package
│   ├── pipewire/        # PipeWire
│   ├── wireplumber/     # WirePlumber
│   └── alsa-ucm/        # ALSA UCM
├── input/               # Input devices
│   ├── template         # Meta-package
│   ├── libinput/        # libinput
│   ├── xorg-xinput/     # X.org xinput
│   └── udev-rules/      # udev rules for input
├── power/               # Power management
│   ├── template         # Meta-package
│   ├── tlp/             # TLP
│   ├── upower/          # UPower
│   ├── acpi/            # ACPI utilities
│   └── acpid/           # ACPI daemon
├── thermal/             # Thermal management
│   ├── template         # Meta-package
│   ├── thermal-zone/    # Thermal zones
│   ├── fan-control/     # Fan control
│   └── thermald/        # Thermal daemon
├── sensors/             # Hardware sensors
│   ├── template         # Meta-package
│   ├── lm-sensors/      # lm-sensors
│   ├── nvme-cli/        # NVMe CLI
│   └── smartmontools/   # SMART monitoring
├── usb/                 # USB support
│   ├── template         # Meta-package
│   ├── usbutils/        # USB utilities
│   ├── udev-rules/      # udev rules for USB
│   └── hidraw/          # HID raw devices
├── storage/             # Storage management
│   ├── template         # Meta-package
│   ├── nvme-cli/        # NVMe CLI (also in sensors/)
│   ├── hdparm/          # hdparm
│   ├── smartmontools/   # SMART (also in sensors/)
│   └── fstrim/          # fstrim
└── virtualization/      # Virtualization
    ├── template         # Meta-package
    ├── virtio/          # VirtIO modules
    ├── vfio/            # VFIO modules
    ├── kvm/             # KVM modules
    └── vhost/           # VHOST modules
```

## Installation

To install all hardware enablement packages:

```bash
# Install meta-package (pulls all dependencies)
xbps-install -S rustos-hardware-enablement

# Or install individual categories
xbps-install -S rustos-gpu-drivers rustos-wifi-firmware rustos-audio \
    rustos-input rustos-power-management rustos-thermal rustos-sensors \
    rustos-usb rustos-storage rustos-virtualization
```

## Features

Each package includes:
- **udev rules** for automatic device detection and permissions
- **systemd services** for systemd-based systems
- **runit services** for runit-based systems
- **modprobe configurations** for kernel module options
- **Default configurations** tuned for RUSTOS

## Kernel Module Loading

Modules are loaded via:
1. `/usr/lib/modules-load.d/` (systemd)
2. systemd services (ordered dependencies)
3. runit services (for runit systems)
4. Manual `modprobe` commands

## Groups

Packages create and use these groups:
- `video` - GPU/DRM devices
- `audio` - Audio devices
- `input` - Input devices (keyboard, mouse, touchpad, etc.)
- `disk` - Storage devices
- `dialout` - Serial/modem devices
- `kvm` - Virtualization devices
- `thermal` - Thermal/fan devices
- `sensors` - Hardware monitoring
- `usb` - USB devices
- `bluetooth` - Bluetooth devices
- `network` - Network devices
- `lp` - Printer devices
- `smartcard` - Smart card readers

## Configuration Files

Key configuration locations:
- `/etc/modprobe.d/` - Kernel module options
- `/etc/udev/rules.d/` - udev rules (symlinked from `/usr/lib/udev/rules.d/`)
- `/etc/tlp.d/` - TLP power management
- `/etc/fancontrol/` - Fan control
- `/etc/thermald/` - Thermal daemon
- `/etc/sensors3.conf` - lm-sensors
- `/etc/smartmontools/` - SMART monitoring
- `/etc/hdparm/` - Disk parameters

## Building Packages

```bash
# Build all packages
cd hw
for dir in */; do
    xbps-src pkg "$dir"
done

# Build specific category
xbps-src pkg gpu/
xbps-src pkg wifi/
# etc.
```

## Dependencies

All packages depend on:
- `linux` - Kernel (provides modules)
- `linux-firmware` - Firmware blobs
- `udev` - Device management
- `systemd` or `runit` - Init system

## Testing

After installation, verify hardware support:

```bash
# GPU
lspci -k | grep -A3 -i vga
dmesg | grep -i -e amdgpu -e nouveau -e i915 -e virtio

# WiFi
ip link show
dmesg | grep -i -e ath9k -e ath10k -e iwlwifi -e rtl

# Audio
pipewire --version
wireplumber --version
pactl info

# Input
libinput list-devices
xinput list

# Power
tlp-stat -s
upower -i /org/freedesktop/UPower/devices/battery_BAT0

# Thermal
sensors
cat /sys/class/thermal/thermal_zone*/temp

# Sensors
nvme smart-log /dev/nvme0
smartctl -a /dev/sda

# USB
lsusb -t
lsusb -v

# Storage
hdparm -I /dev/sda
fstrim -v /

# Virtualization
kvm-ok
lsmod | grep -E "kvm|vfio|vhost|virtio"
```