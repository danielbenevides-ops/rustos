//! Tileable 2D noise texture (matches nt_build/nt from points.c)

use crate::palette::hash1;

const NOISE_SIZE: usize = 256;

/// Hash function matching yamiwall.c hash1
pub fn hash1(i: i32, s: i32) -> f32 {
    let h = (i as u32).wrapping_mul(374761393)
        .wrapping_add((s as u32).wrapping_mul(668265263));
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xFFFFFF) as f32 / 16777216.0
}

/// Value noise with linear interpolation
fn vnoise(x: f32, s: i32) -> f32 {
    let i = x.floor() as i32;
    let f = x - i as f32;
    let u = f * f * (3.0 - 2.0 * f);
    hash1(i, s) + (hash1(i + 1, s) - hash1(i, s)) * u
}

/// Fractal Brownian Motion (matches fbm from points.c)
pub fn fbm(x: f32, s: i32) -> f32 {
    vnoise(x, s) * 0.6
        + vnoise(x * 2.1, s + 7) * 0.28
        + vnoise(x * 4.3, s + 13) * 0.12
}

/// Tileable 2D noise texture
#[derive(Clone)]
pub struct NoiseTexture {
    size: usize,
    data: Vec<f32>,
}

impl NoiseTexture {
    /// Create new noise texture (matches nt_build from points.c)
    pub fn new() -> Self {
        let size = NOISE_SIZE;
        let mut data = vec![0.0; size * size];

        for y in 0..size {
            for x in 0..size {
                let mut v = 0.0;
                let mut amp = 0.5;
                let mut tot = 0.0;

                for p in [64, 32, 16, 8, 4] {
                    let n = size / p;
                    let fx = x as f32 / p as f32;
                    let fy = y as f32 / p as f32;
                    let ix = fx.floor() as i32;
                    let iy = fy.floor() as i32;
                    let tx = fx - ix as f32;
                    let ty = fy - iy as f32;

                    let tx = tx * tx * (3.0 - 2.0 * tx);
                    let ty = ty * ty * (3.0 - 2.0 * ty);

                    let a = hash1((ix.rem_euclid(n as i32)) * 7919 + (iy.rem_euclid(n as i32)) * 104729, p);
                    let b = hash1((((ix + 1) % n) * 7919 + (iy.rem_euclid(n as i32)) * 104729) as i32, p);
                    let c = hash1((ix.rem_euclid(n as i32)) * 7919 + (((iy + 1) % n) * 104729) as i32, p);
                    let d = hash1((((ix + 1) % n) * 7919 + ((iy + 1) % n) * 104729) as i32, p);

                    v += amp * ((a + (b - a) * tx) * (1.0 - ty) + (c + (d - c) * tx) * ty);
                    tot += amp;
                    amp *= 0.55;
                }

                data[y * size + x] = v / tot;
            }
        }

        Self { size, data }
    }

    /// Sample noise at continuous coordinates (matches nt from points.c)
    /// Coordinates are in units where 1.0 = 256 cells
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        let x = x * self.size as f32;
        let y = y * self.size as f32;
        let ix = x.floor() as i32;
        let iy = y.floor() as i32;
        let tx = x - ix as f32;
        let ty = y - iy as f32;

        let mask = (self.size - 1) as i32;
        let x0 = ix & mask;
        let y0 = iy & mask;
        let x1 = (ix + 1) & mask;
        let y1 = (iy + 1) & mask;

        let a = self.data[(y0 as usize) * self.size + (x0 as usize)];
        let b = self.data[(y0 as usize) * self.size + (x1 as usize)];
        let c = self.data[(y1 as usize) * self.size + (x0 as usize)];
        let d = self.data[(y1 as usize) * self.size + (x1 as usize)];

        (a + (b - a) * tx) * (1.0 - ty) + (c + (d - c) * tx) * ty
    }
}

impl Default for NoiseTexture {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_noise_bounds() {
        let noise = NoiseTexture::new();
        for _ in 0..100 {
            let v = noise.sample(rand::random(), rand::random());
            assert!((0.0..=1.0).contains(&v), "Noise value out of bounds: {}", v);
        }
    }

    #[test]
    fn test_noise_tileable() {
        let noise = NoiseTexture::new();
        let v1 = noise.sample(0.0, 0.0);
        let v2 = noise.sample(1.0, 1.0); // 1.0 = 256 cells = tile boundary
        assert!((v1 - v2).abs() < 0.001, "Noise not tileable: {} vs {}", v1, v2);
    }

    #[test]
    fn test_fbm() {
        let v = fbm(0.5, 0);
        assert!((0.0..=1.0).contains(&v));
    }
}