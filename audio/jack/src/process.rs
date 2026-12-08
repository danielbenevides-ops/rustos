//! JACK process callback handling

use jack::{Client, ProcessScope as JackProcessScope, AudioIn, AudioOut, MidiIn, MidiOut, Port};
use crate::port::{AudioInputPort, AudioOutputPort, MidiInputPort, MidiOutputPort, JackPort, PortType, PortDirection};
use crate::error::{Error, Result};

/// Process scope for audio processing
pub struct ProcessScope<'a> {
    client: &'a Client,
    ps: JackProcessScope,
    nframes: u32,
}

impl<'a> ProcessScope<'a> {
    pub fn new(client: &'a Client, ps: JackProcessScope) -> Self {
        let nframes = ps.n_frames();
        Self { client, ps, nframes }
    }

    /// Get number of frames in this cycle
    pub fn nframes(&self) -> u32 {
        self.nframes
    }

    /// Get sample rate
    pub fn sample_rate(&self) -> u32 {
        self.client.sample_rate()
    }

    /// Get current cycle time (microseconds)
    pub fn cycle_time(&self) -> u64 {
        self.ps.cycle_time()
    }

    /// Get audio input port buffer
    pub fn audio_input(&self, port: &AudioInputPort) -> Result<&[f32]> {
        port.buffer_slice(self.nframes)
    }

    /// Get mutable audio input port buffer
    pub fn audio_input_mut(&self, port: &AudioInputPort) -> Result<&mut [f32]> {
        port.buffer(self.nframes)
    }

    /// Get audio output port buffer
    pub fn audio_output(&self, port: &AudioOutputPort) -> Result<&mut [f32]> {
        port.buffer(self.nframes)
    }

    /// Get MIDI input iterator
    pub fn midi_input(&self, port: &MidiInputPort) -> Result<jack::MidiIter> {
        port.events(self.nframes)
    }

    /// Get MIDI output buffer
    pub fn midi_output(&self, port: &MidiOutputPort) -> Result<jack::MidiOut> {
        port.buffer(self.nframes)
    }

    /// Get generic port by name
    pub fn port(&self, name: &str) -> Result<JackPort> {
        let port = self.client.port_by_name(name)
            .ok_or_else(|| Error::Port(format!("Port not found: {}", name)))?;
        Ok(JackPort::new(port, name.to_string(), PortType::Audio, PortDirection::Input))
    }

    /// Check if transport is rolling
    pub fn transport_rolling(&self) -> bool {
        self.ps.transport_state().contains(jack::TransportState::ROLLING)
    }

    /// Get transport state
    pub fn transport_state(&self) -> jack::TransportState {
        self.ps.transport_state()
    }

    /// Get current frame time
    pub fn frame_time(&self) -> u64 {
        self.ps.frame_time()
    }

    /// Get next frame time
    pub fn next_frame_time(&self) -> u64 {
        self.ps.next_frame_time()
    }
}

/// Process handler trait
pub trait ProcessHandler: Send {
    /// Called for each process cycle
    fn process(&mut self, scope: &ProcessScope) -> Result<Control>;

    /// Called when sample rate changes
    fn sample_rate_changed(&mut self, _new_rate: u32) -> Result<()> {
        Ok(())
    }

    /// Called when buffer size changes
    fn buffer_size_changed(&mut self, _new_size: u32) -> Result<()> {
        Ok(())
    }

    /// Called when client is activated
    fn activated(&mut self) -> Result<()> {
        Ok(())
    }

    /// Called when client is deactivated
    fn deactivated(&mut self) -> Result<()> {
        Ok(())
    }
}

/// Control flow for process callback
pub type Control = jack::Control;

/// Simple process handler for common patterns
pub struct SimpleProcessHandler {
    process_fn: Box<dyn FnMut(&ProcessScope) -> Result<Control> + Send>,
}

impl SimpleProcessHandler {
    pub fn new<F>(f: F) -> Self
    where
        F: FnMut(&ProcessScope) -> Result<Control> + Send + 'static,
    {
        Self {
            process_fn: Box::new(f),
        }
    }
}

impl ProcessHandler for SimpleProcessHandler {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        (self.process_fn)(scope)
    }
}

/// Audio pass-through handler
pub struct PassThroughHandler {
    inputs: Vec<String>,
    outputs: Vec<String>,
}

impl PassThroughHandler {
    pub fn new(inputs: Vec<String>, outputs: Vec<String>) -> Self {
        Self { inputs, outputs }
    }
}

impl ProcessHandler for PassThroughHandler {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        for (input_name, output_name) in self.inputs.iter().zip(self.outputs.iter()) {
            let input_port = scope.client.port_by_name(input_name)
                .ok_or_else(|| Error::Port(format!("Input port not found: {}", input_name)))?;
            let output_port = scope.client.port_by_name(output_name)
                .ok_or_else(|| Error::Port(format!("Output port not found: {}", output_name)))?;

            let input_buf = input_port.get_buffer::<f32>(scope.nframes)?;
            let output_buf = output_port.get_buffer::<f32>(scope.nframes)?;

            output_buf.copy_from_slice(input_buf);
        }
        Ok(Control::Continue)
    }
}

/// Gain handler
pub struct GainHandler {
    input_port: String,
    output_port: String,
    gain: f32,
}

impl GainHandler {
    pub fn new(input: &str, output: &str, gain: f32) -> Self {
        Self {
            input_port: input.to_string(),
            output_port: output.to_string(),
            gain,
        }
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain;
    }
}

impl ProcessHandler for GainHandler {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        let input_port = scope.client.port_by_name(&self.input_port)
            .ok_or_else(|| Error::Port(format!("Input port not found: {}", self.input_port)))?;
        let output_port = scope.client.port_by_name(&self.output_port)
            .ok_or_else(|| Error::Port(format!("Output port not found: {}", self.output_port)))?;

        let input_buf = input_port.get_buffer::<f32>(scope.nframes)?;
        let output_buf = output_port.get_buffer::<f32>(scope.nframes)?;

        for (out, &inp) in output_buf.iter_mut().zip(input_buf.iter()) {
            *out = inp * self.gain;
        }

        Ok(Control::Continue)
    }
}

/// Mixer handler (multiple inputs to multiple outputs)
pub struct MixerHandler {
    inputs: Vec<String>,
    outputs: Vec<String>,
    gains: Vec<Vec<f32>>, // gains[output][input]
}

impl MixerHandler {
    pub fn new(inputs: Vec<String>, outputs: Vec<String>) -> Self {
        let mut gains = Vec::new();
        for _ in 0..outputs.len() {
            let mut row = Vec::new();
            for _ in 0..inputs.len() {
                row.push(1.0);
            }
            gains.push(row);
        }
        Self { inputs, outputs, gains }
    }

    pub fn set_gain(&mut self, output_idx: usize, input_idx: usize, gain: f32) {
        if output_idx < self.gains.len() && input_idx < self.gains[output_idx].len() {
            self.gains[output_idx][input_idx] = gain;
        }
    }
}

impl ProcessHandler for MixerHandler {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        // Read all inputs
        let mut input_buffers = Vec::new();
        for input_name in &self.inputs {
            let port = scope.client.port_by_name(input_name)
                .ok_or_else(|| Error::Port(format!("Input port not found: {}", input_name)))?;
            let buf = port.get_buffer::<f32>(scope.nframes)?;
            input_buffers.push(buf.to_vec());
        }

        // Mix to outputs
        for (out_idx, output_name) in self.outputs.iter().enumerate() {
            let port = scope.client.port_by_name(output_name)
                .ok_or_else(|| Error::Port(format!("Output port not found: {}", output_name)))?;
            let mut out_buf = port.get_buffer::<f32>(scope.nframes)?;

            // Clear output
            out_buf.fill(0.0);

            // Mix inputs
            for (in_idx, in_buf) in input_buffers.iter().enumerate() {
                let gain = self.gains[out_idx].get(in_idx).copied().unwrap_or(0.0);
                if gain != 0.0 {
                    for (out, &inp) in out_buf.iter_mut().zip(in_buf.iter()) {
                        *out += inp * gain;
                    }
                }
            }
        }

        Ok(Control::Continue)
    }
}

/// Meter handler for level monitoring
pub struct MeterHandler {
    input_port: String,
    peak: Arc<std::sync::Mutex<f32>>,
    rms: Arc<std::sync::Mutex<f32>>,
}

impl MeterHandler {
    pub fn new(input: &str) -> Self {
        Self {
            input_port: input.to_string(),
            peak: Arc::new(std::sync::Mutex::new(0.0)),
            rms: Arc::new(std::sync::Mutex::new(0.0)),
        }
    }

    pub fn peak(&self) -> f32 {
        *self.peak.lock().unwrap()
    }

    pub fn rms(&self) -> f32 {
        *self.rms.lock().unwrap()
    }

    pub fn peak_db(&self) -> f32 {
        let p = self.peak();
        if p <= 0.0 { -200.0 } else { 20.0 * p.log10() }
    }

    pub fn rms_db(&self) -> f32 {
        let r = self.rms();
        if r <= 0.0 { -200.0 } else { 20.0 * r.log10() }
    }
}

impl ProcessHandler for MeterHandler {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        let port = scope.client.port_by_name(&self.input_port)
            .ok_or_else(|| Error::Port(format!("Input port not found: {}", self.input_port)))?;
        let buf = port.get_buffer::<f32>(scope.nframes)?;

        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f32;

        for &sample in buf {
            let abs = sample.abs();
            peak = peak.max(abs);
            sum_sq += sample * sample;
        }

        let rms = (sum_sq / buf.len() as f32).sqrt();

        *self.peak.lock().unwrap() = peak;
        *self.rms.lock().unwrap() = rms;

        Ok(Control::Continue)
    }
}

/// MIDI echo handler
pub struct MidiEchoHandler {
    input_port: String,
    output_port: String,
}

impl MidiEchoHandler {
    pub fn new(input: &str, output: &str) -> Self {
        Self {
            input_port: input.to_string(),
            output_port: output.to_string(),
        }
    }
}

impl ProcessHandler for MidiEchoHandler {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        let in_port = scope.client.port_by_name(&self.input_port)
            .ok_or_else(|| Error::Port(format!("MIDI input port not found: {}", self.input_port)))?;
        let out_port = scope.client.port_by_name(&self.output_port)
            .ok_or_else(|| Error::Port(format!("MIDI output port not found: {}", self.output_port)))?;

        let mut in_midi = in_port.get_buffer::<MidiIn>(scope.nframes)?;
        let mut out_midi = out_port.get_buffer::<MidiOut>(scope.nframes)?;

        out_midi.clear();

        for event in in_midi.iter() {
            out_midi.write(event.time, event.bytes)?;
        }

        Ok(Control::Continue)
    }
}

/// Process handler chain (multiple handlers in sequence)
pub struct HandlerChain {
    handlers: Vec<Box<dyn ProcessHandler>>,
}

impl HandlerChain {
    pub fn new() -> Self {
        Self { handlers: Vec::new() }
    }

    pub fn add<H: ProcessHandler + 'static>(mut self, handler: H) -> Self {
        self.handlers.push(Box::new(handler));
        self
    }
}

impl Default for HandlerChain {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessHandler for HandlerChain {
    fn process(&mut self, scope: &ProcessScope) -> Result<Control> {
        for handler in &mut self.handlers {
            let control = handler.process(scope)?;
            if control == Control::Quit {
                return Ok(Control::Quit);
            }
        }
        Ok(Control::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handler_chain() {
        let chain = HandlerChain::new()
            .add(PassThroughHandler::new(
                vec!["in1".to_string()],
                vec!["out1".to_string()],
            ))
            .add(GainHandler::new("in2", "out2", 0.5));
        assert_eq!(chain.handlers.len(), 2);
    }

    #[test]
    fn test_mixer_handler() {
        let mut mixer = MixerHandler::new(
            vec!["in1".to_string(), "in2".to_string()],
            vec!["out1".to_string()],
        );
        mixer.set_gain(0, 0, 0.5);
        mixer.set_gain(0, 1, 0.5);
        assert_eq!(mixer.gains[0][0], 0.5);
    }
}