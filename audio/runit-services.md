# RustOS Audio Stack - runit Service Integration

This document describes how to integrate the RustOS audio stack with runit service supervision.

## Service Structure

```
/etc/runit/
├── 1/                    # Stage 1: Early boot
│   └── alsa-restore      # Restore ALSA mixer levels
├── 2/                    # Stage 2: Normal services
│   ├── pipewire/         # PipeWire daemon
│   │   ├── run
│   │   ├── finish
│   │   └── supervise/
│   ├── wireplumber/      # WirePlumber session manager
│   │   ├── run
│   │   ├── finish
│   │   └── supervise/
│   ├── pipewire-pulse/   # PulseAudio compatibility
│   │   ├── run
│   │   ├── finish
│   │   └── supervise/
│   ├── bluetoothd/       # BlueZ Bluetooth daemon
│   │   ├── run
│   │   ├── finish
│   │   └── supervise/
│   ├── jackd/            # JACK audio server (optional)
│   │   ├── run
│   │   ├── finish
│   │   └── supervise/
│   └── alsa-state/       # ALSA state management
│       ├── run
│       ├── finish
│       └── supervise/
└── 3/                    # Stage 3: Shutdown
    └── alsa-store        # Store ALSA mixer levels
```

## Service Definitions

### PipeWire Service

**File: `/etc/runit/2/pipewire/run`**
```bash
#!/bin/sh
# PipeWire multimedia server

# Ensure runtime directory exists
mkdir -p /run/pipewire
chown -R audio:audio /run/pipewire

# Set realtime priority
exec chpst -u audio:audio -P 80 -r 2 \
    pipewire -c /etc/pipewire/pipewire.conf 2>&1
```

**File: `/etc/runit/2/pipewire/finish`**
```bash
#!/bin/sh
# Cleanup on service stop

# Graceful shutdown
if [ -f /run/pipewire/pipewire.pid ]; then
    kill -TERM $(cat /run/pipewire/pipewire.pid) 2>/dev/null
    sleep 2
    kill -KILL $(cat /run/pipewire/pipewire.pid) 2>/dev/null
fi

# Clean up sockets
rm -f /run/pipewire/pipewire-*
```

### WirePlumber Service

**File: `/etc/runit/2/wireplumber/run`**
```bash
#!/bin/sh
# WirePlumber session manager for PipeWire

# Wait for PipeWire to be ready
while ! pw-cli info 2>/dev/null | grep -q "Daemon"; do
    sleep 0.5
done

mkdir -p /run/wireplumber
chown -R audio:audio /run/wireplumber

exec chpst -u audio:audio -P 70 -r 2 \
    wireplumber -c /etc/wireplumber/wireplumber.conf 2>&1
```

**File: `/etc/runit/2/wireplumber/finish`**
```bash
#!/bin/sh
if [ -f /run/wireplumber/wireplumber.pid ]; then
    kill -TERM $(cat /run/wireplumber/wireplumber.pid) 2>/dev/null
    sleep 1
    kill -KILL $(cat /run/wireplumber/wireplumber.pid) 2>/dev/null
fi
```

### PipeWire-Pulse Service

**File: `/etc/runit/2/pipewire-pulse/run`**
```bash
#!/bin/sh
# PipeWire-PulseAudio compatibility module

# Wait for PipeWire
while ! pw-cli info 2>/dev/null | grep -q "Daemon"; do
    sleep 0.5
done

mkdir -p /run/pipewire-pulse
chown -R audio:audio /run/pipewire-pulse

exec chpst -u audio:audio \
    pipewire-pulse -c /etc/pipewire/pipewire-pulse.conf 2>&1
```

### BlueZ Bluetooth Service

**File: `/etc/runit/2/bluetoothd/run`**
```bash
#!/bin/sh
# BlueZ Bluetooth daemon

mkdir -p /run/bluetooth
chown -R bluetooth:bluetooth /run/bluetooth

# Load Bluetooth kernel modules
modprobe btusb 2>/dev/null
modprobe bluetooth 2>/dev/null

# Start bluetoothd with experimental features for audio profiles
exec chpst -u bluetooth:bluetooth \
    bluetoothd --experimental -n 2>&1
```

**File: `/etc/runit/2/bluetoothd/finish`**
```bash
#!/bin/sh
if [ -f /run/bluetooth/bluetoothd.pid ]; then
    kill -TERM $(cat /run/bluetooth/bluetoothd.pid) 2>/dev/null
    sleep 1
    kill -KILL $(cat /run/bluetooth/bluetoothd.pid) 2>/dev/null
fi
```

### JACK Service (Optional)

**File: `/etc/runit/2/jackd/run`**
```bash
#!/bin/sh
# JACK Audio Connection Kit (jackd)

# Can run on top of PipeWire or standalone
# For PipeWire: use pw-jack wrapper
# For standalone: use jackd directly

mkdir -p /run/jack
chown -R audio:audio /run/jack

# Check if PipeWire is running
if pw-cli info 2>/dev/null | grep -q "Daemon"; then
    # Use PipeWire's JACK implementation
    exec chpst -u audio:audio -P 80 -r 2 \
        pw-jack jackd -d pipewire -r 48000 -p 1024 2>&1
else
    # Standalone JACK
    exec chpst -u audio:audio -P 80 -r 2 \
        jackd -d alsa -r 48000 -p 1024 -n 2 2>&1
fi
```

### ALSA State Management

**File: `/etc/runit/1/alsa-restore/run`**
```bash
#!/bin/sh
# Restore ALSA mixer levels at boot

# Wait for sound cards to be detected
sleep 2

# Restore from /var/lib/alsa/asound.state
if [ -f /var/lib/alsa/asound.state ]; then
    alsactl -f /var/lib/alsa/asound.state restore
fi

# Also restore per-card states
for state in /var/lib/alsa/asound.state.*; do
    [ -f "$state" ] && alsactl -f "$state" restore
done

# Signal completion
exit 0
```

**File: `/etc/runit/3/alsa-store/run`**
```bash
#!/bin/sh
# Store ALSA mixer levels at shutdown

# Save global state
alsactl -f /var/lib/alsa/asound.state store

# Save per-card states
for card in /proc/asound/card*; do
    [ -d "$card" ] || continue
    card_num=$(basename "$card" | sed 's/card//')
    alsactl -f "/var/lib/alsa/asound.state.$card_num" store "$card_num"
done

exit 0
```

**File: `/etc/runit/2/alsa-state/run`**
```bash
#!/bin/sh
# Periodic ALSA state backup (runs every 5 minutes)

while true; do
    sleep 300
    alsactl -f /var/lib/alsa/asound.state store
    for card in /proc/asound/card*; do
        [ -d "$card" ] || continue
        card_num=$(basename "$card" | sed 's/card//')
        alsactl -f "/var/lib/alsa/asound.state.$card_num" store "$card_num"
    done
done
```

## Service Dependencies

Create dependency symlinks in `/etc/runit/2/`:

```bash
# PipeWire must start first
ln -s /etc/runit/2/pipewire /etc/runit/2/pipewire-pulse
ln -s /etc/runit/2/pipewire /etc/runit/2/wireplumber

# Bluetooth depends on D-Bus
ln -s /etc/runit/2/dbus /etc/runit/2/bluetoothd

# JACK depends on PipeWire (if using pw-jack)
ln -s /etc/runit/2/pipewire /etc/runit/2/jackd

# ALSA state runs periodically
ln -s /etc/runit/2/alsa-state /etc/runit/2/
```

## Service Control

### Start all audio services
```bash
sv start pipewire wireplumber pipewire-pulse bluetoothd jackd alsa-state
```

### Stop all audio services
```bash
sv stop alsa-state jackd bluetoothd pipewire-pulse wireplumber pipewire
```

### Check status
```bash
sv status pipewire wireplumber pipewire-pulse bluetoothd jackd alsa-state
```

### Restart a service
```bash
sv restart pipewire
```

### View logs
```bash
# Using svlogd (if configured)
tail -f /var/log/pipewire/current

# Or with journalctl
journalctl -u pipewire -f
```

## Configuration Files

### PipeWire Configuration (`/etc/pipewire/pipewire.conf`)
```ini
context.properties = {
    default.clock.rate = 48000
    default.clock.quantum = 1024
    default.clock.min-quantum = 32
    default.clock.max-quantum = 8192
}

context.modules = [
    { name = libpipewire-module-rt }
    { name = libpipewire-module-metadata }
    { name = libpipewire-module-device-reserve }
    { name = libpipewire-module-alsa }
    { name = libpipewire-module-pulse }
    { name = libpipewire-module-jack }
]
```

### WirePlumber Configuration (`/etc/wireplumber/wireplumber.conf`)
```ini
wireplumber.components = [
    { name = wireplumber.component }
    { name = wireplumber.module, args = { name = module-rt } }
    { name = wireplumber.module, args = { name = module-bluetooth } }
    { name = wireplumber.module, args = { name = module-mixer } }
]
```

### JACK Configuration (`/etc/jackd.conf`)
```
-d alsa -r 48000 -p 1024 -n 2 -P 80 -t 5000
```

## User Setup

Create audio user and groups:
```bash
groupadd -r audio
groupadd -r bluetooth
useradd -r -g audio -G bluetooth,pipewire -s /sbin/nologin audio
useradd -r -g bluetooth -s /sbin/nologin bluetooth
```

Add to `/etc/security/limits.conf`:
```
@audio   -  rtprio     95
@audio   -  memlock    unlimited
@audio   -  nice      -10
```

## Environment Variables

Set in `/etc/profile.d/audio.sh`:
```bash
export PIPEWIRE_RUNTIME_DIR=/run/pipewire
export WIREPLUMBER_RUNTIME_DIR=/run/wireplumber
export PULSE_RUNTIME_PATH=/run/pipewire-pulse
export JACK_DEFAULT_SERVER=pipewire
export ALSA_CONFIG_PATH=/etc/alsa/conf.d/99-pipewire.conf
```

## Health Checks

Create check scripts in `/etc/runit/2/<service>/check`:

```bash
#!/bin/sh
# PipeWire health check
pw-cli info >/dev/null 2>&1 || exit 1
# Check if modules loaded
pw-cli ls modules | grep -q "libpipewire-module-alsa" || exit 1
pw-cli ls modules | grep -q "libpipewire-module-pulse" || exit 1
exit 0
```

## Troubleshooting

### PipeWire not starting
1. Check logs: `journalctl -u pipewire`
2. Verify config: `pipewire --check`
3. Check permissions on `/run/pipewire`

### No audio output
1. Check ALSA: `aplay -l`
2. Check PipeWire nodes: `pw-cli ls nodes`
3. Check WirePlumber: `wpctl status`

### Bluetooth not connecting
1. Check BlueZ: `bluetoothctl show`
2. Check profiles: `bluetoothctl info <device>`
3. Check PipeWire Bluetooth module: `pw-cli ls modules | grep bluetooth`

### JACK xruns
1. Increase period size: `-p 2048`
2. Increase buffers: `-n 3`
3. Check CPU governor: `cpupower frequency-set -g performance`