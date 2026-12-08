//! PulseAudio volume handling

use libpulse_binding::volume::{Volume, ChannelVolumes};
use std::ops::{Index, IndexMut};

/// Volume utilities
pub mod util {
    use libpulse_binding::volume::PA_VOLUME_NORM;

    /// Normalized volume (0.0 to 1.0)
    pub const NORM: f32 = 1.0;

    /// Convert linear volume (0.0-1.0) to PulseAudio volume
    pub fn linear_to_pa(linear: f32) -> u32 {
        (linear.clamp(0.0, 1.0) * PA_VOLUME_NORM as f32) as u32
    }

    /// Convert PulseAudio volume to linear (0.0-1.0)
    pub fn pa_to_linear(pa: u32) -> f32 {
        pa as f32 / PA_VOLUME_NORM as f32
    }

    /// Convert dB to PulseAudio volume
    pub fn db_to_pa(db: f32) -> u32 {
        if db <= -200.0 {
            0
        } else {
            linear_to_pa(db_to_linear(db))
        }
    }

    /// Convert PulseAudio volume to dB
    pub fn pa_to_db(pa: u32) -> f32 {
        linear_to_db(pa_to_linear(pa))
    }

    /// Convert linear to dB
    pub fn linear_to_db(linear: f32) -> f32 {
        if linear <= 0.0 {
            -200.0
        } else {
            20.0 * linear.log10()
        }
    }

    /// Convert dB to linear
    pub fn db_to_linear(db: f32) -> f32 {
        if db <= -200.0 {
            0.0
        } else {
            10.0_f32.powf(db / 20.0)
        }
    }

    /// Volume curve types
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum VolumeCurve {
        Linear,
        Cubic,
        Logarithmic,
    }

    /// Apply volume curve
    pub fn apply_curve(linear: f32, curve: VolumeCurve) -> f32 {
        match curve {
            VolumeCurve::Linear => linear,
            VolumeCurve::Cubic => linear * linear * linear,
            VolumeCurve::Logarithmic => db_to_linear(linear_to_db(linear)),
        }
    }
}

/// Volume control for a single channel
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelVolume {
    pub volume: u32,
}

impl ChannelVolume {
    pub fn new(volume: u32) -> Self {
        Self { volume }
    }

    pub fn linear(linear: f32) -> Self {
        Self::new(util::linear_to_pa(linear))
    }

    pub fn db(db: f32) -> Self {
        Self::new(util::db_to_pa(db))
    }

    pub fn as_linear(&self) -> f32 {
        util::pa_to_linear(self.volume)
    }

    pub fn as_db(&self) -> f32 {
        util::pa_to_db(self.volume)
    }

    pub fn as_pa(&self) -> u32 {
        self.volume
    }

    pub fn set_linear(&mut self, linear: f32) {
        self.volume = util::linear_to_pa(linear);
    }

    pub fn set_db(&mut self, db: f32) {
        self.volume = util::db_to_pa(db);
    }

    pub fn set_pa(&mut self, pa: u32) {
        self.volume = pa;
    }
}

impl Default for ChannelVolume {
    fn default() -> Self {
        Self::new(libpulse_binding::volume::PA_VOLUME_NORM)
    }
}

/// Multi-channel volume
#[derive(Debug, Clone)]
pub struct MultiChannelVolume {
    volumes: Vec<ChannelVolume>,
}

impl MultiChannelVolume {
    /// Create new multi-channel volume
    pub fn new(channels: usize) -> Self {
        Self {
            volumes: vec![ChannelVolume::default(); channels],
        }
    }

    /// Create from PulseAudio Volume
    pub fn from_pa(volume: &Volume) -> Self {
        let values = volume.get_values();
        Self {
            volumes: values.iter().map(|&v| ChannelVolume::new(v)).collect(),
        }
    }

    /// Convert to PulseAudio Volume
    pub fn to_pa(&self) -> Volume {
        let values: Vec<u32> = self.volumes.iter().map(|v| v.volume).collect();
        Volume::new(&values)
    }

    /// Get number of channels
    pub fn channels(&self) -> usize {
        self.volumes.len()
    }

    /// Get channel volume
    pub fn get(&self, channel: usize) -> Option<&ChannelVolume> {
        self.volumes.get(channel)
    }

    /// Get mutable channel volume
    pub fn get_mut(&mut self, channel: usize) -> Option<&mut ChannelVolume> {
        self.volumes.get_mut(channel)
    }

    /// Set all channels to same linear volume
    pub fn set_all_linear(&mut self, linear: f32) {
        for v in &mut self.volumes {
            v.set_linear(linear);
        }
    }

    /// Set all channels to same dB volume
    pub fn set_all_db(&mut self, db: f32) {
        for v in &mut self.volumes {
            v.set_db(db);
        }
    }

    /// Set all channels to same PA volume
    pub fn set_all_pa(&mut self, pa: u32) {
        for v in &mut self.volumes {
            v.set_pa(pa);
        }
    }

    /// Get average linear volume
    pub fn avg_linear(&self) -> f32 {
        if self.volumes.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.volumes.iter().map(|v| v.as_linear()).sum();
        sum / self.volumes.len() as f32
    }

    /// Get average dB volume
    pub fn avg_db(&self) -> f32 {
        if self.volumes.is_empty() {
            return -200.0;
        }
        let sum: f32 = self.volumes.iter().map(|v| v.as_db()).sum();
        sum / self.volumes.len() as f32
    }

    /// Apply gain to all channels
    pub fn apply_gain(&mut self, gain: f32) {
        for v in &mut self.volumes {
            let linear = (v.as_linear() * gain).clamp(0.0, 1.0);
            v.set_linear(linear);
        }
    }

    /// Apply gain in dB to all channels
    pub fn apply_gain_db(&mut self, gain_db: f32) {
        for v in &mut self.volumes {
            let db = (v.as_db() + gain_db).max(-200.0);
            v.set_db(db);
        }
    }

    /// Balance control (-1.0 = left, 0.0 = center, 1.0 = right)
    pub fn set_balance(&mut self, balance: f32) {
        if self.volumes.len() >= 2 {
            let balance = balance.clamp(-1.0, 1.0);
            let left_gain = if balance < 0.0 { 1.0 + balance } else { 1.0 };
            let right_gain = if balance > 0.0 { 1.0 - balance } else { 1.0 };

            self.volumes[0].set_linear(self.volumes[0].as_linear() * left_gain);
            self.volumes[1].set_linear(self.volumes[1].as_linear() * right_gain);
        }
    }

    /// Fade volume over time
    pub fn fade_to(&mut self, target: f32, duration_ms: u32, start_time: u64) -> f32 {
        let elapsed = start_time.saturating_sub(0) as f32; // Would use actual time
        let progress = (elapsed / duration_ms as f32).clamp(0.0, 1.0);
        let current = self.avg_linear();
        let new_vol = current + (target - current) * progress;
        self.set_all_linear(new_vol);
        new_vol
    }
}

impl Index<usize> for MultiChannelVolume {
    type Output = ChannelVolume;

    fn index(&self, index: usize) -> &Self::Output {
        &self.volumes[index]
    }
}

impl IndexMut<usize> for MultiChannelVolume {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.volumes[index]
    }
}

/// Volume ramp for smooth transitions
pub struct VolumeRamp {
    start: MultiChannelVolume,
    target: MultiChannelVolume,
    duration_ms: u32,
    start_time: u64,
    curve: util::VolumeCurve,
}

impl VolumeRamp {
    /// Create a new volume ramp
    pub fn new(
        start: MultiChannelVolume,
        target: MultiChannelVolume,
        duration_ms: u32,
        curve: util::VolumeCurve,
    ) -> Self {
        Self {
            start,
            target,
            duration_ms,
            start_time: 0, // Would use std::time::Instant::now()
            curve,
        }
    }

    /// Update ramp and get current volume
    pub fn update(&mut self) -> MultiChannelVolume {
        let elapsed = 0u64; // Would use actual elapsed time
        let progress = (elapsed as f32 / self.duration_ms as f32).clamp(0.0, 1.0);
        let curved_progress = util::apply_curve(progress, self.curve);

        let mut result = MultiChannelVolume::new(self.start.channels());
        for i in 0..result.channels() {
            let start_lin = self.start[i].as_linear();
            let target_lin = self.target[i].as_linear();
            let current = start_lin + (target_lin - start_lin) * curved_progress;
            result[i].set_linear(current);
        }
        result
    }

    /// Check if ramp is complete
    pub fn is_complete(&self) -> bool {
        0 >= self.duration_ms as u64 // Would use actual elapsed time
    }

    /// Get remaining time in ms
    pub fn remaining_ms(&self) -> u32 {
        self.duration_ms.saturating_sub(0) // Would use actual elapsed time
    }
}

/// Volume meter for level monitoring
pub struct VolumeMeter {
    peak: f32,
    rms: f32,
    decay_factor: f32,
}

impl VolumeMeter {
    /// Create new volume meter
    pub fn new(decay_ms: u32, sample_rate: u32) -> Self {
        let decay_factor = (-1.0 / (decay_ms as f32 * sample_rate as f32 / 1000.0)).exp();
        Self {
            peak: 0.0,
            rms: 0.0,
            decay_factor,
        }
    }

    /// Process audio samples
    pub fn process(&mut self, samples: &[f32]) {
        let mut local_peak = 0.0f32;
        let mut sum_squares = 0.0f32;

        for &sample in samples {
            let abs = sample.abs();
            local_peak = local_peak.max(abs);
            sum_squares += sample * sample;
        }

        self.peak = self.peak.max(local_peak);
        self.rms = (sum_squares / samples.len() as f32).sqrt();

        // Apply decay
        self.peak *= self.decay_factor;
        self.rms *= self.decay_factor;
    }

    /// Get peak level (0.0-1.0)
    pub fn peak(&self) -> f32 {
        self.peak
    }

    /// Get RMS level (0.0-1.0)
    pub fn rms(&self) -> f32 {
        self.rms
    }

    /// Get peak in dB
    pub fn peak_db(&self) -> f32 {
        util::linear_to_db(self.peak)
    }

    /// Get RMS in dB
    pub fn rms_db(&self) -> f32 {
        util::linear_to_db(self.rms)
    }

    /// Reset meter
    pub fn reset(&mut self) {
        self.peak = 0.0;
        self.rms = 0.0;
    }
}

/// Volume control with mute
#[derive(Debug, Clone)]
pub struct VolumeControl {
    volume: MultiChannelVolume,
    muted: bool,
    saved_volume: Option<MultiChannelVolume>,
}

impl VolumeControl {
    /// Create new volume control
    pub fn new(channels: usize) -> Self {
        Self {
            volume: MultiChannelVolume::new(channels),
            muted: false,
            saved_volume: None,
        }
    }

    /// Create from PulseAudio Volume
    pub fn from_pa(volume: &Volume, muted: bool) -> Self {
        Self {
            volume: MultiChannelVolume::from_pa(volume),
            muted,
            saved_volume: None,
        }
    }

    /// Get volume
    pub fn volume(&self) -> &MultiChannelVolume {
        &self.volume
    }

    /// Get mutable volume
    pub fn volume_mut(&mut self) -> &mut MultiChannelVolume {
        &mut self.volume
    }

    /// Set volume (linear)
    pub fn set_volume_linear(&mut self, linear: f32) {
        self.volume.set_all_linear(linear);
    }

    /// Set volume (dB)
    pub fn set_volume_db(&mut self, db: f32) {
        self.volume.set_all_db(db);
    }

    /// Get average volume (linear)
    pub fn volume_linear(&self) -> f32 {
        self.volume.avg_linear()
    }

    /// Get average volume (dB)
    pub fn volume_db(&self) -> f32 {
        self.volume.avg_db()
    }

    /// Check if muted
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Set mute
    pub fn set_mute(&mut self, muted: bool) {
        if muted && !self.muted {
            self.saved_volume = Some(self.volume.clone());
            self.volume.set_all_linear(0.0);
        } else if !muted && self.muted {
            if let Some(saved) = self.saved_volume.take() {
                self.volume = saved;
            }
        }
        self.muted = muted;
    }

    /// Toggle mute
    pub fn toggle_mute(&mut self) -> bool {
        let new_mute = !self.muted;
        self.set_mute(new_mute);
        new_mute
    }

    /// Apply gain
    pub fn apply_gain(&mut self, gain: f32) {
        if !self.muted {
            self.volume.apply_gain(gain);
        }
    }

    /// Convert to PulseAudio Volume
    pub fn to_pa(&self) -> (Volume, bool) {
        (self.volume.to_pa(), self.muted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_volume_conversion() {
        let pa_vol = util::linear_to_pa(0.5);
        let linear = util::pa_to_linear(pa_vol);
        assert!((linear - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_db_conversion() {
        let pa_vol = util::db_to_pa(-6.0);
        let db = util::pa_to_db(pa_vol);
        assert!((db + 6.0).abs() < 0.5);
    }

    #[test]
    fn test_multi_channel_volume() {
        let mut vol = MultiChannelVolume::new(2);
        vol.set_all_linear(0.5);
        assert!((vol.avg_linear() - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_balance() {
        let mut vol = MultiChannelVolume::new(2);
        vol.set_all_linear(1.0);
        vol.set_balance(1.0); // Full right
        assert!((vol[0].as_linear() - 0.0).abs() < 0.01);
        assert!((vol[1].as_linear() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_volume_control_mute() {
        let mut ctrl = VolumeControl::new(2);
        ctrl.set_volume_linear(0.5);
        ctrl.set_mute(true);
        assert!(ctrl.is_muted());
        assert_eq!(ctrl.volume_linear(), 0.0);
        ctrl.set_mute(false);
        assert!(!ctrl.is_muted());
        assert!((ctrl.volume_linear() - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_volume_meter() {
        let mut meter = VolumeMeter::new(100, 48000);
        let samples = vec![0.5f32; 100];
        meter.process(&samples);
        assert!(meter.peak() > 0.0);
        assert!(meter.rms() > 0.0);
    }
}