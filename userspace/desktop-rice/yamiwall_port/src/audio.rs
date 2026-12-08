//! Audio capture module for PipeWire/PulseAudio loopback
//!
//! Captures system audio via PipeWire loopback for audio-reactive visualization.
//! Falls back to synthetic audio generation when capture is unavailable.

use std::sync::{Arc, Mutex};
use std::collections::VecDeque;
use std::cell::RefCell;

const FFT_SIZE: usize = 1024;
const RING_BUFFER_SIZE: usize = FFT_SIZE * 2;

/// Audio spectrum data (log-frequency bands)
#[derive(Clone, Debug)]
pub struct Spectrum {
    pub bands: Vec<f32>,
    pub level: f32,
}

/// Audio capture trait for different backends
pub trait AudioSource: Send + Sync {
    fn get_spectrum(&self, num_bands: usize) -> Spectrum;
    fn is_ok(&self) -> bool;
}

/// PipeWire/PulseAudio capture via cpulse (PulseAudio compatibility)
#[cfg(feature = "audio-pulse")]
pub mod pulse {
    use super::*;
    use cpulse::{Context, Stream, SampleFormat, SampleSpec, ChannelMap, BufferAttr};
    use std::os::unix::io::AsRawFd;

    pub struct PulseAudioSource {
        context: Option<Context>,
        stream: Option<Stream>,
        ring_buffer: Arc<Mutex<VecDeque<f32>>>,
        level: Arc<Mutex<f32>>,
        ok: bool,
    }

    impl PulseAudioSource {
        pub fn new() -> Self {
            let ring_buffer = Arc::new(Mutex::new(VecDeque::with_capacity(RING_BUFFER_SIZE)));
            let level = Arc::new(Mutex::new(0.0));
            let mut ok = false;
            let mut ctx = None;
            let mut stream = None;

            // Try to connect to PulseAudio/PipeWire
            if let Ok(c) = Context::new(None, "yamiwall", None) {
                if c.connect(None, cpulse::ContextFlags::NOAUTOSPAWN, None).is_ok() {
                    // Get default sink monitor for loopback
                    let mut source_info = None;
                    c.introspect().get_source_info_list(|info| {
                        if info.monitor_of_sink.is_some() {
                            source_info = Some(info.name.clone());
                        }
                    }).wait().ok();

                    if let Some(monitor) = source_info {
                        let spec = SampleSpec::new(SampleFormat::FLOAT32NE, 48000, 2).unwrap();
                        let map = ChannelMap::new_stereo();
                        let attr = BufferAttr::new(
                            (RING_BUFFER_SIZE * 4) as u32,
                            (FFT_SIZE * 4) as u32,
                            0, 0, 0
                        );

                        if let Ok(s) = Stream::new(&c, "yamiwall-loopback", &spec, &map) {
                            s.connect_record(Some(&monitor), &attr, cpulse::StreamFlags::AUTO_TIMING_UPDATE).wait().ok();
                            s.set_read_callback({
                                let ring = ring_buffer.clone();
                                let lvl = level.clone();
                                move |data: &[f32]| {
                                    let mut ring = ring.lock().unwrap();
                                    let mut lvl = lvl.lock().unwrap();
                                    for chunk in data.chunks(2) {
                                        let s = (chunk[0] + chunk.get(1).copied().unwrap_or(0.0)) * 0.5;
                                        ring.push_back(s);
                                        if ring.len() > RING_BUFFER_SIZE {
                                            ring.pop_front();
                                        }
                                    }
                                    // Update level (RMS)
                                    let rms = (data.iter().map(|s| s * s).sum::<f32>() / data.len() as f32).sqrt();
                                    *lvl = *lvl * 0.9 + rms * 0.1;
                                }
                            });
                            ok = true;
                            ctx = Some(c);
                            stream = Some(s);
                        }
                    }
                }
            }

            Self {
                context: ctx,
                stream,
                ring_buffer,
                level,
                ok,
            }
        }
    }

    impl AudioSource for PulseAudioSource {
        fn get_spectrum(&self, num_bands: usize) -> Spectrum {
            if !self.ok {
                return Spectrum { bands: vec![0.0; num_bands], level: 0.0 };
            }

            let ring = self.ring_buffer.lock().unwrap();
            let level = *self.level.lock().unwrap();

            // Get last FFT_SIZE samples
            let mut re = vec![0.0; FFT_SIZE];
            let mut im = vec![0.0; FFT_SIZE];

            // Hann window
            for i in 0..FFT_SIZE {
                let idx = (ring.len().saturating_sub(FFT_SIZE) + i).min(ring.len() - 1);
                let s = ring.get(idx).copied().unwrap_or(0.0);
                let win = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos();
                re[i] = s * win;
            }

            // FFT
            fft(&mut re, &mut im);

            // Log-frequency bands
            let binhz = 48000.0 / FFT_SIZE as f32;
            let mut bands = Vec::with_capacity(num_bands);

            for i in 0..num_bands {
                let f0 = 30.0 * (16000.0 / 30.0).powf(i as f32 / num_bands as f32);
                let f1 = 30.0 * (16000.0 / 30.0).powf((i + 1) as f32 / num_bands as f32);
                let b0 = (f0 / binhz).max(1.0) as usize;
                let b1 = (f1 / binhz).min(FFT_SIZE as f32 / 2.0 - 1.0) as usize;
                let b1 = b1.max(b0);

                let mut m = 0.0;
                for b in b0..=b1 {
                    let v = re[b] * re[b] + im[b] * im[b];
                    if v > m { m = v; }
                }

                let db = 10.0 * (m + 1e-9).log10() + 6.0 * (i as f32 / num_bands as f32) * 4.0;
                let v = ((db + 50.0) / 55.0).clamp(0.0, 1.2);
                bands.push(v);
            }

            Spectrum { bands, level }
        }

        fn is_ok(&self) -> bool {
            self.ok
        }
    }
}

/// PipeWire native capture (when pipewire feature enabled)
#[cfg(feature = "audio-pipewire")]
pub mod pipewire {
    use super::*;
    // PipeWire native implementation would go here
    // For now, we use the PulseAudio compatibility layer
    pub use crate::audio::pulse::PulseAudioSource as PipeWireSource;
}

/// Internal mutable state for synthetic spectrum generation
#[derive(Default)]
struct SyntheticState {
    time: f32,
    prev_spectrum: Vec<f32>,
    slow: Vec<f32>,
    dt_accumulator: f32,
}

/// Synthetic spectrum generator with mutable state
pub struct SyntheticSpectrumGen {
    num_bands: usize,
    noise: crate::noise::NoiseTexture,
    // Interior mutability for AudioSource trait
    state: RefCell<SyntheticState>,
}

impl SyntheticSpectrumGen {
    pub fn new(num_bands: usize) -> Self {
        Self {
            num_bands,
            noise: crate::noise::NoiseTexture::new(),
            state: RefCell::new(SyntheticState {
                time: 0.0,
                prev_spectrum: vec![0.0; num_bands],
                slow: vec![0.0; num_bands],
                dt_accumulator: 0.0,
            }),
        }
    }

    pub fn next(&mut self, dt: f32) -> Spectrum {
        let mut state = self.state.borrow_mut();
        state.time += dt;
        self.generate_spectrum(&mut state)
    }

    fn generate_spectrum(&self, state: &mut SyntheticState) -> Spectrum {
        let mut spectrum = Vec::with_capacity(self.num_bands);
        let mut smooth = vec![0.0; self.num_bands];
        let mut tmp: Vec<f32> = (0..self.num_bands).map(|i| {
            let u = i as f32 / self.num_bands as f32;
            // Base synthetic signal
            self.noise.sample(u * 2.2 + 0.7, state.time * 0.04)
        }).collect();

        // Spatial smoothing (2 passes, ~1/40 width)
        let rad = self.num_bands / 80 + 1;
        for _ in 0..2 {
            let mut acc = 0.0;
            let mut n = 0;
            for i in -rad as i32..=(self.num_bands + rad) as i32 {
                if i + rad >= 0 && (i + rad) < self.num_bands as i32 {
                    acc += tmp[(i + rad) as usize];
                    n += 1;
                }
                if i - rad - 1 >= 0 {
                    acc -= tmp[(i - rad - 1) as usize];
                    n -= 1;
                }
                if i >= 0 && i < self.num_bands as i32 {
                    smooth[i as usize] = acc / n.max(1) as f32;
                }
            }
            tmp = smooth.clone();
        }

        // Temporal smoothing
        for i in 0..self.num_bands {
            state.slow[i] = state.slow[i] * 0.88 + smooth[i] * 0.12;
        }

        // Generate spectrum
        for i in 0..self.num_bands {
            let u = i as f32 / self.num_bands as f32;
            let rt = state.time * 0.006;

            // Hills
            let hill = (self.noise.sample(u * 0.45, rt * 0.35) * 0.62
                + self.noise.sample(u * 1.2 + 0.3, rt * 0.8) * 0.32
                + self.noise.sample(u * 3.0 + 0.6, rt * 1.8) * 0.08);
            let hill = hill * hill * 2.7 + (self.noise.sample(u * 9.0 + 0.2, rt * 4.0) - 0.5) * 0.035;

            // Ridges
            let rg = self.noise.sample(u * 16.0 + 0.37, rt * 0.25);
            let rg = 1.0 - (rg * 2.0 - 1.0).abs();
            let hill = hill + rg * rg * 0.08;

            // Breathing bands
            let band = self.noise.sample(u * 2.2 + 0.7, state.time * 0.04);

            // Sharp peaks
            let sp = self.noise.sample(u * 34.0 + 0.1, state.time * 0.45)
                * (0.35 + 0.9 * self.noise.sample(u * 3.0 + 0.9, state.time * 0.12));
            let sp = sp * sp * sp * sp * 2.2;

            let syn = hill + band * band * 0.35;

            // Temporal smoothing (attack fast, decay slow)
            let p = state.prev_spectrum[i];
            let v = if syn > p { p + (syn - p) * 0.65 } else { p + (syn - p) * 0.18 };
            state.prev_spectrum[i] = v;
            spectrum.push(v);
        }

        Spectrum { bands: spectrum, level: 0.0 }
    }
}

impl AudioSource for SyntheticSpectrumGen {
    fn get_spectrum(&self, _num_bands: usize) -> Spectrum {
        // Accumulate dt and render when enough time has passed
        let mut state = self.state.borrow_mut();
        // Use a small fixed dt for each call (will be called ~30 times per second)
        const DT: f32 = 1.0 / 30.0;
        state.dt_accumulator += DT;
        
        if state.dt_accumulator >= 1.0 / 30.0 {
            state.dt_accumulator -= 1.0 / 30.0;
            self.generate_spectrum(&mut state)
        } else {
            // Return last spectrum if not enough time accumulated
            let mut spectrum = Vec::with_capacity(self.num_bands);
            for i in 0..self.num_bands {
                let u = i as f32 / self.num_bands as f32;
                let rt = state.time * 0.006;
                
                // Simplified version for intermediate frames
                let hill = (self.noise.sample(u * 0.45, rt * 0.35) * 0.62
                    + self.noise.sample(u * 1.2 + 0.3, rt * 0.8) * 0.32
                    + self.noise.sample(u * 3.0 + 0.6, rt * 1.8) * 0.08);
                let hill = hill * hill * 2.7;
                
                let band = self.noise.sample(u * 2.2 + 0.7, state.time * 0.04);
                let sp = self.noise.sample(u * 34.0 + 0.1, state.time * 0.45)
                    * (0.35 + 0.9 * self.noise.sample(u * 3.0 + 0.9, state.time * 0.12));
                let sp = sp * sp * sp * sp * 2.2;
                
                let syn = hill + band * band * 0.35;
                let p = state.prev_spectrum[i];
                let v = if syn > p { p + (syn - p) * 0.65 } else { p + (syn - p) * 0.18 };
                spectrum.push(v);
            }
            Spectrum { bands: spectrum, level: 0.0 }
        }
    }

    fn is_ok(&self) -> bool {
        false // Indicates synthetic
    }
}

/// Radix-2 in-place FFT (matching points.c)
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    // Bit reversal
    for i in 1..n {
        let mut j = 0;
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Cooley-Tukey
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let wr = ang.cos();
        let wi = ang.sin();
        for i in (0..n).step_by(len) {
            let mut cr = 1.0;
            let mut ci = 0.0;
            for k in 0..len / 2 {
                let a = i + k;
                let b = a + len / 2;
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

/// Create the best available audio source
pub fn create_audio_source(num_bands: usize) -> Box<dyn AudioSource> {
    #[cfg(feature = "audio-pulse")]
    {
        let source = pulse::PulseAudioSource::new();
        if source.is_ok() {
            return Box::new(source);
        }
    }

    #[cfg(feature = "audio-pipewire")]
    {
        let source = pipewire::PipeWireSource::new();
        if source.is_ok() {
            return Box::new(source);
        }
    }

    // Fallback to synthetic
    Box::new(SyntheticSpectrumGen::new(num_bands))
}