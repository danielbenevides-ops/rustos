//! ALSA Sequencer interface for MIDI

use alsa::seq::{Seq, Event, EventType, NoteEv, CtrlEv, Addr, Queue, QueueTempo, QueueTimer};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};

/// Sequencer client types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientType {
    User,
    Kernel,
}

/// Sequencer port capabilities
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortCap {
    Read = 1,
    Write = 2,
    SyncRead = 4,
    SyncWrite = 8,
    Duplex = 16,
    SubsRead = 32,
    SubsWrite = 64,
    NoExport = 128,
}

/// Sequencer port types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortType {
    Specific = 1,
    MidiGeneric = 2,
    MidiGM = 4,
    MidiGS = 8,
    MidiXG = 16,
    MidiMT32 = 32,
    MidiGM2 = 64,
    Synth = 128,
    DirectSample = 256,
    Sample = 512,
    Hardware = 1024,
    Software = 2048,
    Sequencer = 4096,
    HardRealTime = 8192,
    NonRealTime = 16384,
}

/// MIDI event types
#[derive(Debug, Clone)]
pub enum MidiEvent {
    NoteOn { channel: u8, note: u8, velocity: u8 },
    NoteOff { channel: u8, note: u8, velocity: u8 },
    KeyPressure { channel: u8, note: u8, pressure: u8 },
    ControlChange { channel: u8, controller: u8, value: u8 },
    ProgramChange { channel: u8, program: u8 },
    ChannelPressure { channel: u8, pressure: u8 },
    PitchBend { channel: u8, value: i16 },
    SystemExclusive { data: Vec<u8> },
    TimeCode { data: [u8; 8] },
    SongPosition { position: u16 },
    SongSelect { song: u8 },
    TuneRequest,
    Clock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    Reset,
}

/// ALSA Sequencer wrapper
pub struct AlsaSeq {
    seq: Seq,
    client_id: i32,
    ports: HashMap<i32, PortInfo>,
    subscriptions: HashMap<u32, SubscriptionInfo>,
    event_callback: Arc<Mutex<Option<Box<dyn FnMut(MidiEvent) + Send>>>>,
}

#[derive(Debug, Clone)]
pub struct PortInfo {
    pub port: i32,
    pub name: String,
    pub caps: u32,
    pub types: u32,
    pub midi_channels: u32,
    pub midi_voices: u32,
    pub timestamping: bool,
    pub realtime: bool,
}

#[derive(Debug, Clone)]
pub struct SubscriptionInfo {
    pub sender: Addr,
    pub dest: Addr,
    pub queue: i32,
    pub exclusive: bool,
    pub time_update: bool,
    pub time_real: bool,
}

impl AlsaSeq {
    /// Open sequencer
    pub fn open(name: &str, client_type: ClientType, blocking: bool) -> Result<Self> {
        let seq = Seq::open(None, None, blocking)?;
        seq.set_client_name(name)?;

        let client_id = seq.client_id()?;

        Ok(Self {
            seq,
            client_id,
            ports: HashMap::new(),
            subscriptions: HashMap::new(),
            event_callback: Arc::new(Mutex::new(None)),
        })
    }

    /// Create a port
    pub fn create_port(
        &mut self,
        name: &str,
        caps: u32,
        types: u32,
    ) -> Result<i32> {
        let port = self.seq.create_simple_port(name, caps, types)?;
        let info = PortInfo {
            port,
            name: name.to_string(),
            caps,
            types,
            midi_channels: 16,
            midi_voices: 0,
            timestamping: true,
            realtime: false,
        };
        self.ports.insert(port, info);
        Ok(port)
    }

    /// Delete a port
    pub fn delete_port(&mut self, port: i32) -> Result<()> {
        self.seq.delete_port(port)?;
        self.ports.remove(&port);
        Ok(())
    }

    /// Get port info
    pub fn port_info(&self, port: i32) -> Option<&PortInfo> {
        self.ports.get(&port)
    }

    /// List all ports
    pub fn ports(&self) -> Vec<&PortInfo> {
        self.ports.values().collect()
    }

    /// Connect ports
    pub fn connect(&mut self, sender: Addr, dest: Addr) -> Result<()> {
        self.seq.connect(sender, dest)?;
        Ok(())
    }

    /// Disconnect ports
    pub fn disconnect(&mut self, sender: Addr, dest: Addr) -> Result<()> {
        self.seq.disconnect(sender, dest)?;
        Ok(())
    }

    /// Subscribe to a port
    pub fn subscribe(&mut self, sender: Addr, dest: Addr, queue: i32) -> Result<u32> {
        let sub = self.seq.subscribe_port(sender, dest, queue, false, false)?;
        let info = SubscriptionInfo {
            sender,
            dest,
            queue,
            exclusive: false,
            time_update: false,
            time_real: false,
        };
        self.subscriptions.insert(sub, info);
        Ok(sub)
    }

    /// Unsubscribe
    pub fn unsubscribe(&mut self, sub: u32) -> Result<()> {
        self.seq.unsubscribe_port(sub)?;
        self.subscriptions.remove(&sub);
        Ok(())
    }

    /// Send a MIDI event
    pub fn send_event(&mut self, event: Event) -> Result<()> {
        self.seq.event_output(&event)?;
        self.seq.drain_output()?;
        Ok(())
    }

    /// Send a note on event
    pub fn note_on(&mut self, port: i32, channel: u8, note: u8, velocity: u8, tick: u32) -> Result<()> {
        let mut ev = Event::new();
        ev.set_type(EventType::NoteOn);
        ev.set_source(Addr::new(self.client_id, port));
        ev.set_dest(Addr::new(self.client_id, port));
        ev.set_note(NoteEv::new(channel, note, velocity));
        ev.set_time_tick(tick);
        self.send_event(ev)
    }

    /// Send a note off event
    pub fn note_off(&mut self, port: i32, channel: u8, note: u8, velocity: u8, tick: u32) -> Result<()> {
        let mut ev = Event::new();
        ev.set_type(EventType::NoteOff);
        ev.set_source(Addr::new(self.client_id, port));
        ev.set_dest(Addr::new(self.client_id, port));
        ev.set_note(NoteEv::new(channel, note, velocity));
        ev.set_time_tick(tick);
        self.send_event(ev)
    }

    /// Send a control change
    pub fn control_change(&mut self, port: i32, channel: u8, controller: u8, value: u8, tick: u32) -> Result<()> {
        let mut ev = Event::new();
        ev.set_type(EventType::Controller);
        ev.set_source(Addr::new(self.client_id, port));
        ev.set_dest(Addr::new(self.client_id, port));
        ev.set_ctrl(CtrlEv::new(channel, controller, value));
        ev.set_time_tick(tick);
        self.send_event(ev)
    }

    /// Send a program change
    pub fn program_change(&mut self, port: i32, channel: u8, program: u8, tick: u32) -> Result<()> {
        let mut ev = Event::new();
        ev.set_type(EventType::PgmChange);
        ev.set_source(Addr::new(self.client_id, port));
        ev.set_dest(Addr::new(self.client_id, port));
        ev.set_ctrl(CtrlEv::new(channel, 0, program as i32));
        ev.set_time_tick(tick);
        self.send_event(ev)
    }

    /// Send a pitch bend
    pub fn pitch_bend(&mut self, port: i32, channel: u8, value: i16, tick: u32) -> Result<()> {
        let mut ev = Event::new();
        ev.set_type(EventType::PitchBend);
        ev.set_source(Addr::new(self.client_id, port));
        ev.set_dest(Addr::new(self.client_id, port));
        ev.set_ctrl(CtrlEv::new(channel, 0, value as i32));
        ev.set_time_tick(tick);
        self.send_event(ev)
    }

    /// Send a raw MIDI event
    pub fn send_midi(&mut self, port: i32, data: &[u8], tick: u32) -> Result<()> {
        let mut ev = Event::new();
        ev.set_type(EventType::RawMidi);
        ev.set_source(Addr::new(self.client_id, port));
        ev.set_dest(Addr::new(self.client_id, port));
        ev.set_data(data);
        ev.set_time_tick(tick);
        self.send_event(ev)
    }

    /// Receive an event (blocking)
    pub fn recv_event(&mut self) -> Result<Event> {
        Ok(self.seq.event_input()?)
    }

    /// Try to receive an event (non-blocking)
    pub fn try_recv_event(&mut self) -> Result<Option<Event>> {
        Ok(self.seq.event_input_pending()?)
    }

    /// Set event callback
    pub fn set_callback<F>(&mut self, callback: F)
    where
        F: FnMut(MidiEvent) + Send + 'static,
    {
        *self.event_callback.lock().unwrap() = Some(Box::new(callback));
    }

    /// Process pending events
    pub fn process_events(&mut self) -> Result<()> {
        while let Some(event) = self.try_recv_event()? {
            if let Some(midi_event) = self.event_to_midi(event) {
                if let Some(cb) = self.event_callback.lock().unwrap().as_mut() {
                    cb(midi_event);
                }
            }
        }
        Ok(())
    }

    /// Convert ALSA event to MIDI event
    fn event_to_midi(&self, event: Event) -> Option<MidiEvent> {
        match event.get_type() {
            EventType::NoteOn => {
                let note = event.get_note().ok()?;
                Some(MidiEvent::NoteOn {
                    channel: note.get_channel(),
                    note: note.get_note(),
                    velocity: note.get_velocity(),
                })
            }
            EventType::NoteOff => {
                let note = event.get_note().ok()?;
                Some(MidiEvent::NoteOff {
                    channel: note.get_channel(),
                    note: note.get_note(),
                    velocity: note.get_velocity(),
                })
            }
            EventType::KeyPress => {
                let note = event.get_note().ok()?;
                Some(MidiEvent::KeyPressure {
                    channel: note.get_channel(),
                    note: note.get_note(),
                    pressure: note.get_velocity(),
                })
            }
            EventType::Controller => {
                let ctrl = event.get_ctrl().ok()?;
                Some(MidiEvent::ControlChange {
                    channel: ctrl.get_channel(),
                    controller: ctrl.get_param() as u8,
                    value: ctrl.get_value() as u8,
                })
            }
            EventType::PgmChange => {
                let ctrl = event.get_ctrl().ok()?;
                Some(MidiEvent::ProgramChange {
                    channel: ctrl.get_channel(),
                    program: ctrl.get_value() as u8,
                })
            }
            EventType::ChanPress => {
                let ctrl = event.get_ctrl().ok()?;
                Some(MidiEvent::ChannelPressure {
                    channel: ctrl.get_channel(),
                    pressure: ctrl.get_value() as u8,
                })
            }
            EventType::PitchBend => {
                let ctrl = event.get_ctrl().ok()?;
                Some(MidiEvent::PitchBend {
                    channel: ctrl.get_channel(),
                    value: ctrl.get_value() as i16,
                })
            }
            EventType::Sysex => {
                let data = event.get_data().ok()?;
                Some(MidiEvent::SystemExclusive { data: data.to_vec() })
            }
            EventType::Clock => Some(MidiEvent::Clock),
            EventType::Start => Some(MidiEvent::Start),
            EventType::Continue => Some(MidiEvent::Continue),
            EventType::Stop => Some(MidiEvent::Stop),
            EventType::ActiveSensing => Some(MidiEvent::ActiveSensing),
            EventType::Reset => Some(MidiEvent::Reset),
            _ => None,
        }
    }

    /// Create a queue
    pub fn create_queue(&mut self, name: &str) -> Result<i32> {
        let queue = self.seq.alloc_queue()?;
        self.seq.set_queue_name(queue, name)?;
        Ok(queue)
    }

    /// Delete a queue
    pub fn delete_queue(&mut self, queue: i32) -> Result<()> {
        self.seq.free_queue(queue)?;
        Ok(())
    }

    /// Set queue tempo (microseconds per beat)
    pub fn set_queue_tempo(&mut self, queue: i32, tempo: u32) -> Result<()> {
        let mut qt = QueueTempo::new();
        qt.set_tempo(tempo);
        self.seq.set_queue_tempo(queue, &qt)?;
        Ok(())
    }

    /// Get queue tempo
    pub fn get_queue_tempo(&mut self, queue: i32) -> Result<u32> {
        let qt = self.seq.get_queue_tempo(queue)?;
        Ok(qt.get_tempo())
    }

    /// Set queue timer
    pub fn set_queue_timer(&mut self, queue: i32, timer: QueueTimer) -> Result<()> {
        self.seq.set_queue_timer(queue, &timer)?;
        Ok(())
    }

    /// Start queue
    pub fn start_queue(&mut self, queue: i32, tick: u32) -> Result<()> {
        self.seq.start_queue(queue, Some(tick))?;
        Ok(())
    }

    /// Stop queue
    pub fn stop_queue(&mut self, queue: i32, tick: u32) -> Result<()> {
        self.seq.stop_queue(queue, Some(tick))?;
        Ok(())
    }

    /// Continue queue
    pub fn continue_queue(&mut self, queue: i32, tick: u32) -> Result<()> {
        self.seq.continue_queue(queue, Some(tick))?;
        Ok(())
    }

    /// Get client ID
    pub fn client_id(&self) -> i32 {
        self.client_id
    }

    /// Get poll descriptors
    pub fn poll_descriptors(&self) -> Result<Vec<std::os::unix::io::RawFd>> {
        Ok(self.seq.poll_descriptors()?)
    }

    /// Get underlying sequencer
    pub fn inner(&self) -> &Seq {
        &self.seq
    }
}

/// High-level MIDI input/output
pub struct MidiIO {
    seq: AlsaSeq,
    input_port: i32,
    output_port: i32,
}

impl MidiIO {
    /// Create new MIDI I/O
    pub fn new(client_name: &str) -> Result<Self> {
        let mut seq = AlsaSeq::open(client_name, ClientType::User, true)?;
        let input_port = seq.create_port("Input", PortCap::Read as u32 | PortCap::SubsRead as u32, PortType::MidiGeneric as u32)?;
        let output_port = seq.create_port("Output", PortCap::Write as u32 | PortCap::SubsWrite as u32, PortType::MidiGeneric as u32)?;

        Ok(Self { seq, input_port, output_port })
    }

    /// Send MIDI message
    pub fn send(&mut self, data: &[u8]) -> Result<()> {
        self.seq.send_midi(self.output_port, data, 0)
    }

    /// Send note on
    pub fn note_on(&mut self, channel: u8, note: u8, velocity: u8) -> Result<()> {
        self.seq.note_on(self.output_port, channel, note, velocity, 0)
    }

    /// Send note off
    pub fn note_off(&mut self, channel: u8, note: u8, velocity: u8) -> Result<()> {
        self.seq.note_off(self.output_port, channel, note, velocity, 0)
    }

    /// Set callback for incoming messages
    pub fn set_callback<F>(&mut self, callback: F)
    where
        F: FnMut(MidiEvent) + Send + 'static,
    {
        self.seq.set_callback(callback);
    }

    /// Process incoming messages
    pub fn poll(&mut self) -> Result<()> {
        self.seq.process_events()
    }

    /// Get input port
    pub fn input_port(&self) -> i32 {
        self.input_port
    }

    /// Get output port
    pub fn output_port(&self) -> i32 {
        self.output_port
    }

    /// Connect to external port
    pub fn connect_to(&mut self, dest_client: i32, dest_port: i32) -> Result<()> {
        let src = Addr::new(self.seq.client_id(), self.output_port);
        let dest = Addr::new(dest_client, dest_port);
        self.seq.connect(src, dest)
    }

    /// Connect from external port
    pub fn connect_from(&mut self, src_client: i32, src_port: i32) -> Result<()> {
        let src = Addr::new(src_client, src_port);
        let dest = Addr::new(self.seq.client_id(), self.input_port);
        self.seq.connect(src, dest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_midi_event_conversion() {
        // Test would require actual ALSA seq
    }
}