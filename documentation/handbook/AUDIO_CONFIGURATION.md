# Audio Configuration

## Overview

This chapter covers audio configuration on RUSTOS using **PipeWire** (modern audio server), **WirePlumber** (session manager), **ALSA** (kernel audio), and related tools. RUSTOS uses PipeWire as the primary audio server with full PulseAudio and JACK compatibility.

### Audio Stack Architecture

```mermaid
graph TB
    subgraph APP["Applications"]
        PULSE[PulseAudio Apps]
        JACK[JACK Apps]
        ALSA_APP[ALSA Apps]
        NATIVE[PipeWire Native]
    end
    
    subgraph PW["PipeWire"]
        PW_CORE[PipeWire Core]
        SPA[SPA Plugins]
        MODULES[Modules]
    end
    
    subgraph WP["WirePlumber"]
        WP_CORE[WirePlumber]
        LUA[Lua Scripts]
        POLICY[Policy Files]
    end
    
    subgraph KERNEL["Kernel"]
        ALSA_K[ALSA Kernel]
        SND_HDA[snd_hda_intel]
        SND_USB[snd_usb_audio]
    end
    
    APP --> PW
    PW --> WP
    WP --> PW
    PW --> KERNEL
    
    style PW fill:#f9f,stroke:#333
    style WP fill:#bbf,stroke:#333
```

---

## Installation

### Core Packages

```bash
# Install PipeWire stack
xbps-install -S pipewire wireplumber libpipewire \
    pipewire-alsa pipewire-pulse pipewire-jack \
    pipewire-v4l2 gstreamer1-pipewire \
    alsa-utils pavucontrol

# Optional: Bluetooth audio
xbps-install -S pipewire-libspa-bluetooth bluez

# Optional: JACK tools
xbps-install -S jack2 qjackctl

# Optional: Audio editing
xbps-install -S audacity ardour
```

### Verify Installation

```bash
# Check PipeWire status
systemctl --user status pipewire
systemctl --user status wireplumber

# Or with runit (if using user services)
# sv status pipewire
# sv status wireplumber

# List audio devices
wpctl status
pactl info
```

---

## PipeWire Configuration

### Main Configuration: `~/.config/pipewire/pipewire.conf`

```ini
# ~/.config/pipewire/pipewire.conf
# PipeWire main configuration

context.properties = {
    # Default clock rate
    default.clock.rate = 48000
    
    # Allowed rates
    default.clock.allowed-rates = [ 48000 44100 96000 192000 ]
    
    # Quantum (buffer size)
    default.clock.quantum = 1024
    default.clock.min-quantum = 32
    default.clock.max-quantum = 8192
    
    # Video
    default.video.width = 1920
    default.video.height = 1080
    default.video.rate.num = 30
    default.video.rate.denom = 1
}

context.modules = [
    { name = libpipewire-module-rt }
    { name = libpipewire-module-protocol-native }
    { name = libpipewire-module-profiler }
    { name = libpipewire-module-metadata }
    { name = libpipewire-module-spa-device-factory }
    { name = libpipewire-module-spa-node-factory }
    { name = libpipewire-module-client-node }
    { name = libpipewire-module-client-device }
    { name = libpipewire-module-portal }
    { name = libpipewire-module-access }
    { name = libpipewire-module-adapter }
    { name = libpipewire-module-link-factory }
    { name = libpipewire-module-session-manager }
]

# Context objects (optional, usually managed by WirePlumber)
context.objects = [
    # { name = libpipewire-module-rt }
]

# SPA configuration
context.spa-libs = {
    audio.convert = audioconvert
    audio.channelmix = channelmix
    filter.proc = filter
    support.loop = support.loop
}
```

### PipeWire-Pulse Configuration: `~/.config/pipewire/pipewire-pulse.conf`

```ini
# ~/.config/pipewire/pipewire-pulse.conf
# PulseAudio compatibility

pulse.properties = {
    # Server name
    server.name = pulseaudio
    
    # Allow remote connections (for network audio)
    # pulse.remote = true
    # pulse.remote.address = [ { ip = 0.0.0.0 port = 4713 } ]
    
    # Default sink/source
    # pulse.default.sink = alsa_output.pci-0000_00_1f.3.analog-stereo
    # pulse.default.source = alsa_input.pci-0000_00_1f.3.analog-stereo
    
    # Volume limits
    pulse.volume.max = 1.5
    pulse.volume.default = 1.0
    
    # Latency
    pulse.min.req = 128/48000
    pulse.default.req = 1024/48000
    pulse.max.req = 8192/48000
}

pulse.modules = [
    { name = libpipewire-module-protocol-pulse }
    { name = libpipewire-module-pulse-server }
]
```

### ALSA Configuration: `~/.config/pipewire/pipewire-alsa.conf`

```ini
# ~/.config/pipewire/pipewire-alsa.conf
# ALSA compatibility

alsa.pcm = {
    # Default device
    # defaults.pcm.card = 0
    # defaults.pcm.device = 0
    
    # Rate
    # defaults.pcm.rate = 48000
    
    # Format
    # defaults.pcm.format = S24_3LE
}

alsa.seq = {
    # Sequencer
    # enabled = true
}
```

---

## WirePlumber Configuration

### Main Configuration: `~/.config/wireplumber/main.lua`

```lua
-- ~/.config/wireplumber/main.lua
-- WirePlumber main configuration

-- Load default scripts
dofile("wireplumber.conf")

-- Custom rules
require("custom-rules")

-- Monitor configuration
monitor.alsa.rules = {
    -- Custom ALSA rules
    {
        matches = {
            { "device.name", "matches", "alsa_card.*" },
        },
        apply_properties = {
            ["api.alsa.use-acp"] = true,
            ["api.alsa.use-ucm"] = true,
        },
    },
}

-- Policy configuration
policy.rules = {
    -- Default policy
    {
        matches = {
            { "media.class", "matches", "Audio/Sink" },
        },
        apply_properties = {
            ["priority.session"] = 1000,
            ["priority.driver"] = 100,
        },
    },
}
```

### Custom Rules: `~/.config/wireplumber/custom-rules.lua`

```lua
-- ~/.config/wireplumber/custom-rules.lua
-- Custom WirePlumber rules

-- Rule: Set default sink for specific device
table.insert(alsa_monitor.rules, {
    matches = {
        { "device.name", "matches", "alsa_card.pci-0000_00_1f.3" },
    },
    apply_properties = {
        ["device.profile-set"] = "custom-profile.conf",
    },
})

-- Rule: Auto-switch to headphones when plugged
table.insert(alsa_monitor.rules, {
    matches = {
        { "device.name", "matches", "alsa_card.*" },
        { "device.profile", "matches", "Headset" },
    },
    apply_properties = {
        ["priority.session"] = 2000,
    },
})

-- Rule: Bluetooth headset profile
table.insert(bluez_monitor.rules, {
    matches = {
        { "device.api", "equals", "bluez" },
        { "device.profile", "matches", "headset-head-unit" },
    },
    apply_properties = {
        ["bluez5.profile"] = "headset-head-unit-msbc",
    },
})

-- Rule: Low latency for professional audio
table.insert(alsa_monitor.rules, {
    matches = {
        { "device.name", "matches", "alsa_card.usb-*" },
        { "node.name", "matches", "*.pro" },
    },
    apply_properties = {
        ["api.alsa.period-size"] = 64,
        ["api.alsa.period-num"] = 4,
        ["api.alsa.headroom"] = 0,
    },
})
```

### Device Profiles: `~/.config/wireplumber/custom-profile.conf`

```ini
# ~/.config/wireplumber/custom-profile.conf
# Custom ALSA device profile

[Profile Custom]
Description = Custom Profile
Priority = 100
Sink = Output
Source = Input

[Output]
Description = Analog Output
Priority = 100
Device = hw:0,0
Channels = 2
ChannelMap = front-left,front-right
Formats = S16LE S24LE S32LE FLOAT
Rate = 48000 44100 96000 192000

[Input]
Description = Analog Input
Priority = 100
Device = hw:0,0
Channels = 2
ChannelMap = front-left,front-right
Formats = S16LE S24LE S32LE FLOAT
Rate = 48000 44100 96000 192000
```

---

## Audio Device Management

### List Devices

```bash
# PipeWire devices
wpctl status

# PulseAudio devices
pactl list short sinks
pactl list short sources
pactl list short sink-inputs
pactl list short source-outputs

# ALSA devices
aplay -l
arecord -l
cat /proc/asound/cards

# Detailed info
wpctl inspect @DEFAULT_AUDIO_SINK@
pactl list sinks
```

### Set Default Devices

```bash
# Set default sink (output)
wpctl set-default 42
# or by name
wpctl set-default alsa_output.pci-0000_00_1f.3.analog-stereo

# Set default source (input)
wpctl set-default alsa_input.pci-0000_00_1f.3.analog-stereo

# Set default for specific app (via pavucontrol or pactl)
pactl move-sink-input 123 alsa_output.pci-0000_00_1f.3.analog-stereo
```

### Volume Control

```bash
# Master volume
wpctl set-volume @DEFAULT_AUDIO_SINK@ 50%
wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.75
wpctl set-volume @DEFAULT_AUDIO_SINK@ 10%+
wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-

# Mute/Unmute
wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle
wpctl set-mute @DEFAULT_AUDIO_SINK@ 1
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0

# Microphone
wpctl set-volume @DEFAULT_AUDIO_SOURCE@ 80%
wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle

# Per-channel
wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.5 0.7  # Left Right

# With pactl
pactl set-sink-volume @DEFAULT_SINK@ 50%
pactl set-sink-mute @DEFAULT_SINK@ toggle
```

---

## Bluetooth Audio

### Setup

```bash
# Install Bluetooth packages
xbps-install -S bluez bluez-obexd blueman

# Enable Bluetooth service
sudo ln -s /etc/sv/bluetoothd /etc/runit/runsvdir/default/

# Start Bluetooth
bluetoothctl

# In bluetoothctl:
# power on
# agent on
# default-agent
# scan on
# pair MAC_ADDRESS
# trust MAC_ADDRESS
# connect MAC_ADDRESS
```

### Bluetooth Codecs

```bash
# Check supported codecs
pactl list cards | grep -A 20 bluez

# Force codec (in WirePlumber config)
# ~/.config/wireplumber/bluez-codec.lua
table.insert(bluez_monitor.rules, {
    matches = {
        { "device.api", "equals", "bluez" },
    },
    apply_properties = {
        ["bluez5.codecs"] = "[aac, ldac, aptx-hd, aptx, sbc]",
    },
})

# Restart WirePlumber
systemctl --user restart wireplumber
```

### Bluetooth Profiles

```bash
# A2DP (High quality audio)
# Headset (Microphone + audio, lower quality)
# HSP/HFP (Telephony)

# Switch profile
pactl set-card-profile bluez_card.XX_XX_XX_XX_XX_XX a2dp-sink
pactl set-card-profile bluez_card.XX_XX_XX_XX_XX_XX headset-head-unit
```

---

## Professional Audio (JACK)

### PipeWire JACK

```bash
# PipeWire provides JACK compatibility
# Install JACK tools
xbps-install -S jack2 qjackctl

# Start JACK via PipeWire
pw-jack qjackctl

# Or start PipeWire with JACK support
# PipeWire automatically exposes JACK ports

# Check JACK clients
pw-jack jack_lsp

# Connect JACK ports
pw-jack jack_connect system:capture_1 alsa_pcm:playback_1
```

### Low Latency Configuration

```ini
# ~/.config/pipewire/pipewire.conf
context.properties = {
    default.clock.rate = 48000
    default.clock.quantum = 64
    default.clock.min-quantum = 32
    default.clock.max-quantum = 1024
}

# For USB audio interfaces
context.modules = [
    { name = libpipewire-module-rt
        args = {
            nice.level = -11
            rt.prio = 88
            rt.time.soft = 200000
            rt.time.hard = 200000
        }
    }
]
```

### Real-time Kernel (Optional)

```bash
# Install RT kernel
xbps-install -S linux-rt linux-rt-headers

# Configure for real-time
# /etc/sysctl.d/99-realtime.conf
kernel.sched_rt_runtime_us = -1
kernel.sched_rt_period_us = 1000000

# Add user to realtime group
sudo usermod -a -G realtime $USER

# /etc/security/limits.d/99-realtime.conf
@realtime - rtprio 99
@realtime - memlock unlimited
```

---

## Troubleshooting

### Common Issues

| Issue | Diagnosis | Solution |
|-------|-----------|----------|
| No sound | `wpctl status`, `pactl list sinks` | Check default sink, volume, mute |
| No microphone | `wpctl status`, `pactl list sources` | Check default source, permissions |
| Crackling/popping | `dmesg | grep -i audio` | Increase quantum, check CPU governor |
| High latency | `pw-top`, `jack_iodelay` | Reduce quantum, use RT kernel |
| Bluetooth disconnected | `bluetoothctl info` | Check codec, restart bluetoothd |
| App not using PipeWire | `pactl list clients` | Check `PIPEWIRE_LATENCY` env var |
| Volume resets | `wpctl status` | Check WirePlumber policy rules |

### Debug Commands

```bash
# PipeWire logs
journalctl --user -u pipewire -f
# or
PIPEWIRE_DEBUG=3 pipewire 2>&1 | head -50

# WirePlumber logs
journalctl --user -u wireplumber -f

# ALSA info
alsa-info.sh

# Top-like view for PipeWire
pw-top

# Monitor links
pw-link -l

# Test audio
speaker-test -c 2 -t wav
speaker-test -c 6 -t sine

# Record test
arecord -d 5 -f cd test.wav
aplay test.wav
```

### Reset Audio

```bash
# Restart PipeWire user services
systemctl --user restart pipewire wireplumber

# Or with runit
sv restart pipewire
sv restart wireplumber

# Force reload
pkill -HUP pipewire
pkill -HUP wireplumber

# Reset ALSA
alsactl restore
```

---

## Advanced Configuration

### Network Audio (PulseAudio over network)

```ini
# ~/.config/pipewire/pipewire-pulse.conf
pulse.properties = {
    pulse.remote = true
    pulse.remote.address = [
        { ip = "0.0.0.0" port = 4713 }
    ]
    pulse.remote.auth = "cookie"
}
```

```bash
# On receiver
pactl load-module module-native-protocol-tcp auth-ip-acl=192.168.1.0/24

# On sender
PULSE_SERVER=192.168.1.100 paplay file.wav
```

### Multiple Sound Cards

```lua
-- ~/.config/wireplumber/multi-card.lua
-- Combine multiple sound cards

table.insert(alsa_monitor.rules, {
    matches = {
        { "device.name", "matches", "alsa_card.pci-0000_00_1f.3" },
    },
    apply_properties = {
        ["device.nick"] = "Internal Audio",
        ["priority.driver"] = 100,
    },
})

table.insert(alsa_monitor.rules, {
    matches = {
        { "device.name", "matches", "alsa_card.usb-*" },
    },
    apply_properties = {
        ["device.nick"] = "USB Audio",
        ["priority.driver"] = 200,
    },
})

-- Auto-switch to USB when connected
table.insert(alsa_monitor.rules, {
    matches = {
        { "device.name", "matches", "alsa_card.usb-*" },
        { "device.profile", "matches", "pro-audio" },
    },
    apply_properties = {
        ["priority.session"] = 2000,
    },
})
```

### Audio Routing

```bash
# Create null sink for recording
pactl load-module module-null-sink sink_name=record_sink

# Loopback (monitor)
pactl load-module module-loopback source=record_sink.monitor sink=alsa_output.pci-0000_00_1f.3.analog-stereo

# Combine sinks
pactl load-module module-combine-sink sink_name=combined slaves=alsa_output.pci-0000_00_1f.3.analog-stereo,alsa_output.usb-...

# Remap channels
pactl load-module module-remap-sink sink_name=mono master=alsa_output.pci-0000_00_1f.3.analog-stereo channels=1 channel_map=mono
```

---

## Service Management (runit)

### PipeWire Service

```bash
# /etc/sv/pipewire/run
#!/bin/sh
exec 2>&1
# Run as user (requires chpst)
exec chpst -u audio:audio pipewire
```

### WirePlumber Service

```bash
# /etc/sv/wireplumber/run
#!/bin/sh
exec 2>&1
exec chpst -u audio:audio wireplumber
```

### User Session (Recommended)

```bash
# For desktop users, run PipeWire in user session
# Add to ~/.profile or ~/.bash_profile:
if [ -z "$PIPEWIRE_RUNTIME_DIR" ]; then
    export PIPEWIRE_RUNTIME_DIR="/run/user/$(id -u)/pipewire-0"
fi

# Start with session
# In niri config or autostart:
# pipewire &
# wireplumber &
```

---

## Quick Reference

### Essential Commands

```bash
# Status
wpctl status
pactl info

# Volume
wpctl set-volume @DEFAULT_AUDIO_SINK@ 50%
wpctl set-volume @DEFAULT_AUDIO_SINK@ 10%+
wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle

# Default devices
wpctl set-default <id>
wpctl set-default <name>

# Bluetooth
bluetoothctl
pactl set-card-profile <card> a2dp-sink

# Debug
pw-top
pw-link -l
journalctl --user -u pipewire -f
```

### Configuration Files

| File | Purpose |
|------|---------|
| `~/.config/pipewire/pipewire.conf` | Main PipeWire config |
| `~/.config/pipewire/pipewire-pulse.conf` | PulseAudio compatibility |
| `~/.config/pipewire/pipewire-alsa.conf` | ALSA compatibility |
| `~/.config/wireplumber/main.lua` | WirePlumber main config |
| `~/.config/wireplumber/custom-rules.lua` | Custom routing rules |
| `~/.config/wireplumber/*.conf` | Device profiles |

---

## Resources

- [PipeWire Documentation](https://pipewire.org/docs/)
- [WirePlumber Documentation](https://pipewire.pages.freedesktop.org/wireplumber/)
- [PipeWire Arch Wiki](https://wiki.archlinux.org/title/PipeWire)
- [Bluetooth Audio](https://wiki.archlinux.org/title/Bluetooth_headset)
- [RUSTOS Desktop Customization](DESKTOP_CUSTOMIZATION.md)

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*