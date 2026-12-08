# RustOS Audio Stack

A comprehensive Rust audio stack for RustOS, providing idiomatic Rust bindings and high-level abstractions for:

- **PipeWire** - Primary multimedia server
- **ALSA** - Linux kernel audio backend
- **PulseAudio** - Compatibility layer via PipeWire-Pulse
- **Bluetooth Audio** - BlueZ integration with A2DP, HFP, HSP
- **JACK** - Professional audio server support

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Applications                             │
├─────────────────────────────────────────────────────────────┤
│  PipeWire API  │  Pulse API  │  JACK API  │  Bluetooth API │
├─────────────────────────────────────────────────────────────┤
│              PipeWire Server (Primary)                      │
│  ┌─────────────┐ ┌─────────────┐ ┌─────────────┐           │
│  │   ALSA      │ │  Pulse      │ │   JACK      │           │
│  │  Backend    │ │  Compat     │ │  Backend    │           │
│  └─────────────┘ └─────────────┘ └─────────────┘           │
│              │              │              │                │
│         ┌────┴────┐    ┌────┴────┐    ┌────┴────┐          │
│         │ WirePlumber │  │Bluetooth│  │ Session │          │
│         │ Session Mgr │  │ Audio   │  │ Manager │          │
│         └─────────────┘  └─────────┘  └─────────┘          │
├─────────────────────────────────────────────────────────────┤
│                    Linux Kernel                             │
│         ALSA │ BlueZ │ USB Audio │ HDA Codec               │
└─────────────────────────────────────────────────────────────┘
```

## Components

### pipewire (`rustos-pipewire`)
- Rust bindings for PipeWire (`pipewire-rs`)
- Session manager alternative (WirePlumber in Rust)
- Module management: ALSA, Pulse, JACK, Bluetooth, Metadata
- Configuration: `pipewire.conf`, `wireplumber.conf`
- Stream handling for capture/playback
- Registry for device/node/port management

### alsa (`rustos-alsa`)
- ALSA library bindings (`alsa-rs`)
- PCM playback/capture with async support
- Mixer control (volume, mute, switches)
- MIDI sequencer interface
- HDA codec inspection and control
- UCM (Use Case Manager) configuration
- Device enumeration and capability querying

### pulse (`rustos-pulse`)
- PulseAudio client bindings (`libpulse-binding`)
- PipeWire-Pulse compatibility module
- Context/stream management
- Volume and device control
- Sample format conversion
- Main loop integration (sync + async)

### bluetooth (`rustos-bluetooth-audio`)
- BlueZ D-Bus integration (`zbus`)
- A2DP Source/Sink with SBC, AAC, LDAC codecs
- HFP (Hands-Free Profile) for telephony
- HSP (Headset Profile) for basic headsets
- Codec implementations: SBC, CVSD, mSBC
- Profile management and switching
- Battery/signal monitoring

### jack (`rustos-jack`)
- JACK2 bindings (`jack-rs`)
- Professional audio client framework
- Lock-free ringbuffers for thread communication
- Session management (JACK Session API)
- Process callback handlers
- Port management (audio, MIDI, CV)

## Quick Start

Add to your `Cargo.toml`:
```toml
[dependencies]
rustos-pipewire = { path = "audio/pipewire" }
rustos-alsa = { path = "audio/alsa" }
rustos-pulse = { path = "audio/pulse" }
rustos-bluetooth-audio = { path = "audio/bluetooth" }
rustos-jack = { path = "audio/jack" }
```

### Basic PipeWire Usage
```rust
use rustos_pipewire::{init, connect, PipeWireContext};

fn main() -> Result<()> {
    let (main_loop, context) = init()?;
    let core = connect(&context)?;
    
    // Load essential modules
    let mut module_mgr = ModuleManager::new(core);
    module_mgr.load_essential()?;
    
    // Create session manager
    let registry = core.get_registry()?;
    let session_mgr = SessionManager::new(core, registry)?;
    session_mgr.start()?;
    
    // Run main loop
    main_loop.run()?;
    Ok(())
}
```

### ALSA PCM Playback
```rust
use rustos_alsa::{PcmStream, PcmBuilder};

fn main() -> Result<()> {
    let mut stream = PcmStream::playback("default", 48000, 2)?;
    stream.start()?;
    
    // Generate tone
    let samples: Vec<f32> = (0..48000)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48000.0).sin() * 0.3)
        .collect();
    
    stream.write_f32(&samples)?;
    std::thread::sleep(std::time::Duration::from_secs(1));
    stream.stop()?;
    Ok(())
}
```

### Bluetooth A2DP
```rust
use rustos_bluetooth_audio::{BluetoothAudioManager, BluetoothAudioConfig};

#[tokio::main]
async fn main() -> Result<()> {
    let config = BluetoothAudioConfig::default();
    let mut manager = BluetoothAudioManager::new(config).await?;
    manager.start().await?;
    
    // Connect to device
    let addr = "AA:BB:CC:DD:EE:FF".parse()?;
    let profiles = manager.connect_device(&addr).await?;
    println!("Connected profiles: {:?}", profiles);
    
    Ok(())
}
```

### JACK Client
```rust
use rustos_jack::{JackClient, JackClientConfig, AudioOutputPort};

fn main() -> Result<()> {
    let config = JackClientConfig {
        name: "my-synth".to_string(),
        ..Default::default()
    };
    
    let mut client = JackClient::new(config)?;
    let out_port = client.register_audio_output("out")?;
    client.activate()?;
    
    // Process callback
    client.set_process_handler(move |scope| {
        let buf = scope.audio_output(&out_port)?;
        // Fill with audio data
        buf.fill(0.0);
        Ok(Control::Continue)
    });
    
    Ok(())
}
```

## Building

```bash
# Build all components
cargo build --workspace --release

# Build specific component
cargo build -p rustos-pipewire --release

# Run tests
cargo test --workspace
```

## System Requirements

- Linux kernel 5.10+
- PipeWire 0.3+
- ALSA libasound2
- BlueZ 5.60+
- JACK2 (optional)
- Rust 1.70+

## Configuration

See `runit-services.md` for runit service integration.

Default configuration directories:
- PipeWire: `/etc/pipewire/`
- WirePlumber: `/etc/wireplumber/`
- ALSA: `/etc/alsa/conf.d/`
- JACK: `/etc/jack/`

## License

MIT OR Apache-2.0