//! Spectrogram point cloud renderer (matches pc_render from points.c)

use crate::audio::{AudioSource, Spectrum, SyntheticSpectrumGen, create_audio_source};
use crate::noise::NoiseTexture;
use crate::palette::{build_tone_map, rgb};

const PNX_MAX: usize = 4096;
const PNZ_MAX: usize = 400;
const HAMP: f32 = 0.85;

/// Spectrogram renderer state
pub struct SpectrogramRenderer {
    // Configuration
    pub output_width: u32,
    pub output_height: u32,
    pub scale: u32,

    // Internal resolution
    width: u32,
    height: u32,

    // Grid dimensions
    pnx: usize,
    pnz: usize,

    // Precomputed geometry
    pc_by: Vec<f32>,
    pc_ky: Vec<f32>,
    pc_fade: Vec<f32>,
    pc_age: Vec<f32>,
    pc_gap: Vec<f32>,
    pc_dx: f32,

    // History buffers
    pc_hist: Vec<f32>,
    pc_spk: Vec<f32>,
    pc_head: usize,
    pc_rows: u64,
    pc_row_t: f32,
    pc_prev: Vec<f32>,
    slow: Vec<f32>,

    // Screen accumulation
    pc_acc: Vec<u16>,

    // Noise texture
    noise: NoiseTexture,

    // Random for dithering
    pc_rand: Vec<u8>,

    // Tone mapping
    pc_tone: [u32; 1024],

    // Audio
    audio: Box<dyn AudioSource>,
    synthetic: SyntheticSpectrumGen,
    use_real_audio: bool,
    audio_level: f32,
}

impl SpectrogramRenderer {
    /// Create new renderer
    pub fn new(
        output_width: u32,
        output_height: u32,
        scale: u32,
        use_real_audio: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let sc = scale.max(1);
        let width = (output_width + sc - 1) / sc;
        let height = (output_height + sc - 1) / sc;

        // Grid size (matching points.c)
        let pnx = ((width * 6) / 10).min(PNX_MAX) as usize;
        let pnz = ((height * 11) / 20).min(PNZ_MAX) as usize;

        // Precompute geometry
        let mut pc_by = vec![0.0; pnz];
        let mut pc_ky = vec![0.0; pnz];
        let mut pc_fade = vec![0.0; pnz];
        let mut pc_age = vec![0.0; pnz];
        let mut pc_gap = vec![0.0; pnz];

        for j in 0..pnz {
            let k = if pnz > 1 { j as f32 / (pnz - 1) as f32 } else { 0.0 };
            let kk = k * (0.75 + 0.25 * k);
            pc_by[j] = height as f32 * (0.36 + 0.72 * kk);
            pc_ky[j] = height as f32 * (0.17 + 0.22 * k);
            pc_age[j] = (-j as f32 / 45.0).exp();

            if k < 0.04 {
                pc_fade[j] = 0.55 + 11.0 * k;
            } else {
                pc_fade[j] = 1.0 - 0.55 * k.powf(3.0);
            }

            pc_gap[j] = if j + 1 < pnz {
                pc_by[j + 1] - pc_by[j]
            } else {
                pc_gap[j.saturating_sub(1)]
            };
        }

        let pc_dx = width as f32 * 1.02 / pnx as f32;

        // Buffers
        let pc_hist = vec![0.0; pnx * pnz];
        let pc_spk = vec![0.0; pnx * pnz];
        let pc_acc = vec![0; width as usize * height as usize];
        let pc_prev = vec![0.0; pnx];
        let slow = vec![0.0; pnx];

        // Random for dithering
        let mut pc_rand = vec![0u8; 65536];
        use rand::Rng;
        let mut rng = rand::rng();
        for i in 0..65536 {
            pc_rand[i] = rng.random();
        }

        // Tone mapping
        let pc_tone = build_tone_map();

        // Audio
        let audio = if use_real_audio {
            create_audio_source(pnx)
        } else {
            Box::new(SyntheticSpectrumGen::new(pnx))
        };

        let synthetic = SyntheticSpectrumGen::new(pnx);
        let audio_level = 0.0;

        Ok(Self {
            output_width,
            output_height,
            scale,
            width,
            height,
            pnx,
            pnz,
            pc_by,
            pc_ky,
            pc_fade,
            pc_age,
            pc_gap,
            pc_dx,
            pc_hist,
            pc_spk,
            pc_head: 0,
            pc_rows: 0,
            pc_row_t: 0.0,
            pc_prev,
            slow,
            pc_acc,
            noise: NoiseTexture::new(),
            pc_rand,
            pc_tone,
            audio,
            synthetic,
            use_real_audio,
            audio_level,
        })
    }

    /// Get internal width
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Get internal height
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Render one frame, returns pixel buffer (0xRRGGBB)
    pub fn render_frame(&mut self, dt: f32) -> Vec<u32> {
        // Clamp dt
        let dt = dt.min(0.1);

        // Push audio rows
        self.pc_row_t += dt;
        while self.pc_row_t >= 1.0 / 30.0 {
            self.pc_row_t -= 1.0 / 30.0;
            let spectrum = if self.use_real_audio && self.audio.is_ok() {
                let s = self.audio.get_spectrum(self.pnx);
                self.audio_level = s.level;
                s.bands
            } else {
                self.synthetic.next(dt).bands
            };
            self.push_row(&spectrum);
        }

        // Clear accumulator
        self.pc_acc.fill(0);

        let frame_id = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f32() * 30.0) as u32;

        // Voxel Space rendering (front to back)
        let mut ytop = vec![self.height as i32; self.width as usize];

        for j in (0..self.pnz).rev() {
            let r = (self.pc_head + self.pnz - j) % self.pnz;
            let jn = (j + 8).min(self.pnz - 1);
            let rn = (self.pc_head + self.pnz - jn) % self.pnz;

            let row_start = r * self.pnx;
            let nrow_start = rn * self.pnx;
            let srow_start = r * self.pnx;

            let by = self.pc_by[j];
            let ky = self.pc_ky[j] * HAMP;
            let row_id = self.pc_rows.wrapping_sub(j as u64).wrapping_mul(2654435761) as u32;
            let fade = self.pc_fade[j];
            let age = self.pc_age[j];

            for x in 0..self.width as usize {
                let i = x * self.pnx / self.width as usize;
                let base = self.pc_hist[row_start + i];
                let h = base + self.pc_spk[srow_start + i] * age;
                let y = (by - ky * h) as i32;
                let y = y.max(0);

                let y1 = ytop[x];
                if y >= y1 {
                    continue;
                }
                ytop[x] = y;

                // Lighting from slope
                let slope = (base - self.pc_hist[nrow_start + i]) * 7.0;
                let lit = if slope < -0.45 {
                    0.05
                } else if slope > 0.55 {
                    1.0
                } else {
                    0.05 + 0.95 * (slope + 0.45)
                };
                let lit = lit.sqrt() * lit;

                let b = (0.30 + 0.70 * if h > 1.0 { 1.0 } else { h }) * lit * fade;
                let level = (b * 430.0) as i32;

                let seed = row_id ^ (i as u32 * 40503);
                for yy in y..y1.min(self.height as i32) {
                    let rr = self.pc_rand[(seed.wrapping_add(yy as u32 * 7919) & 0xFFFF) as usize];
                    if rr < 72 {
                        continue;
                    }
                    let flick = self.pc_rand[(rr as u32 + frame_id * 13 + x as u32) & 0xFFFF] as u32;
                    let v = level * (rr as i32 + 150) / 405 * (220 + (flick >> 3) as i32) / 256;
                    let v = v.min(1023).max(0) as usize;
                    let idx = (yy as usize * self.width as usize + x).min(self.pc_acc.len() - 1);
                    self.pc_acc[idx] = v as u16;
                }
            }
        }

        // Map to colors
        let mut fb = vec![0u32; self.width as usize * self.height as usize];
        for (k, &v) in self.pc_acc.iter().enumerate() {
            fb[k] = if v > 0 { self.pc_tone[v as usize] } else { 0 };
        }

        fb
    }

    /// Push a new row into history (matches pc_push_row from points.c)
    fn push_row(&mut self, spectrum: &[f32]) {
        self.pc_head = (self.pc_head + 1) % self.pnz;
        self.pc_rows += 1;
        let rt = self.pc_rows as f32 * 0.006;

        let row_start = self.pc_head * self.pnx;
        let srow_start = self.pc_head * self.pnx;

        // Spatial smoothing for hills (2 passes, ~1/40 width)
        let mut smooth = vec![0.0; self.pnx];
        let mut tmp = spectrum.to_vec();
        let rad = self.pnx / 80 + 1;

        for _ in 0..2 {
            let mut acc = 0.0;
            let mut n = 0;
            for i in -rad as i32..=(self.pnx + rad) as i32 {
                if i + rad >= 0 && (i + rad) < self.pnx as i32 {
                    acc += tmp[(i + rad) as usize];
                    n += 1;
                }
                if i - rad - 1 >= 0 {
                    acc -= tmp[(i - rad - 1) as usize];
                    n -= 1;
                }
                if i >= 0 && i < self.pnx as i32 {
                    smooth[i as usize] = acc / n.max(1) as f32;
                }
            }
            tmp = smooth.clone();
        }

        // Temporal smoothing
        for i in 0..self.pnx {
            self.slow[i] = self.slow[i] * 0.88 + smooth[i] * 0.12;
        }

        // Audio weight
        let w = (self.audio_level * 40.0).min(1.0);

        // Generate row
        for i in 0..self.pnx {
            let u = i as f32 / self.pnx as f32;

            // Hills
            let hill = (self.noise.sample(u * 0.45, rt * 0.35) * 0.62
                + self.noise.sample(u * 1.2 + 0.3, rt * 0.8) * 0.32
                + self.noise.sample(u * 3.0 + 0.6, rt * 1.8) * 0.08);
            let hill = hill * hill * 2.7 + (self.noise.sample(u * 9.0 + 0.2, rt * 4.0) - 0.5) * 0.035;

            // Ridges
            let rg = self.noise.sample(u * 16.0 + 0.37, rt * 0.25);
            let rg = 1.0 - (rg * 2.0 - 1.0).abs();
            let hill = hill + rg * rg * 0.08;

            // Synthetic
            let band = self.noise.sample(u * 2.2 + 0.7, self.pc_rows as f32 * 0.006 * 0.04);
            let sp = self.noise.sample(u * 34.0 + 0.1, self.pc_rows as f32 * 0.006 * 0.45)
                * (0.35 + 0.9 * self.noise.sample(u * 3.0 + 0.9, self.pc_rows as f32 * 0.006 * 0.12));
            let sp = sp * sp * sp * sp * 2.2;
            let syn = hill + band * band * 0.35;

            let v = if w > 0.0 {
                syn * (1.0 - w * 0.5) + self.slow[i] * 0.75 * w
            } else {
                syn
            };

            // Detail (peaks)
            let det = spectrum[i] - smooth[i];
            let s = if w > 0.0 {
                sp * (1.0 - w) + (if det > 0.0 { det * det * 3.0 } else { 0.0 }) * w
            } else {
                sp
            };
            self.pc_spk[srow_start + i] = s;

            // Temporal smoothing
            let p = self.pc_prev[i];
            let v = if v > p { p + (v - p) * 0.65 } else { p + (v - p) * 0.18 };
            self.pc_prev[i] = v;
            self.pc_hist[row_start + i] = v;
        }

        // Peak clustering (3 columns)
        for i in 1..self.pnx - 1 {
            self.pc_spk[srow_start + i] =
                self.pc_spk[srow_start + i] * 0.5
                + (self.pc_spk[srow_start + i - 1] + self.pc_spk[srow_start + i + 1]) * 0.35;
        }

        // Neighbor mixing
        for i in 1..self.pnx - 1 {
            let a = self.pc_hist[row_start + i - 1];
            let b = self.pc_hist[row_start + i];
            let c = self.pc_hist[row_start + i + 1];
            let m = (a + b + c) / 3.0;
            self.pc_hist[row_start + i] = if b > m { b } else { m * 0.6 + b * 0.4 };
        }
    }

    /// Resize renderer
    pub fn resize(&mut self, output_width: u32, output_height: u32) {
        self.output_width = output_width;
        self.output_height = output_height;
        // Re-allocate would be needed for full resize
        // For now, just update output dimensions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_renderer_creation() {
        let renderer = SpectrogramRenderer::new(1920, 1080, 3, false);
        assert!(renderer.is_ok());
        let r = renderer.unwrap();
        assert_eq!(r.width, 640);
        assert_eq!(r.height, 360);
        assert!(r.pnx > 0 && r.pnz > 0);
    }

    #[test]
    fn test_render_frame() {
        let mut renderer = SpectrogramRenderer::new(640, 360, 1, false).unwrap();
        let fb = renderer.render_frame(1.0 / 30.0);
        assert_eq!(fb.len(), 640 * 360);
        // First frame should be mostly black (no history yet)
        let non_zero = fb.iter().filter(|&&p| p != 0).count();
        // After one frame, there should be some content
    }
}