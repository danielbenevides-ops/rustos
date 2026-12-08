//! yamiwall color palette module
//!
//! Colors derived from the original yamiwall.c palette generation

/// Hash function matching yamiwall.c hash1
pub fn hash1(i: i32, s: i32) -> f32 {
    let h = (i as u32).wrapping_mul(374761393)
        .wrapping_add((s as u32).wrapping_mul(668265263));
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xFFFFFF) as f32 / 16777216.0
}

/// Build tone mapping for spectrogram
pub fn build_tone_map() -> [u32; 1024] {
    let mut tone = [0u32; 1024];
    for i in 0..1024 {
        let g = 1.0 - (-i as f32 / 1024.0 * 5.5).exp();
        let g = g.powf(1.15);
        let c = (g * 210.0) as u32;
        tone[i] = ((c << 16) | (c << 8) | ((c as f32 * 0.97) as u32)) & 0xFFFFFF;
    }
    tone
}

/// Convert RGB components to u32 (0xRRGGBB)
pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// yamiwall color palette constants
pub mod colors {
    /// Sakura accent - the signature pink/red
    pub const ACCENT: u32 = 0xd9577c;
    /// Deep graphite background
    pub const BG: u32 = 0x07060c;
    /// Dark graphite surface
    pub const SURFACE: u32 = 0x0d0b18;
    /// Overlay color
    pub const OVERLAY: u32 = 0x161229;
    /// Main text color
    pub const TEXT: u32 = 0xece6ff;
    /// Subtle/muted color
    pub const SUBTLE: u32 = 0x56304f;

    // Sky gradient (from yamiwall.c palette())
    pub const SKY_0: u32 = 0x07060c;
    pub const SKY_1: u32 = 0x0d0b18;
    pub const SKY_2: u32 = 0x161229;
    pub const SKY_3: u32 = 0x241a3b;
    pub const SKY_4: u32 = 0x382347;
    pub const SKY_5: u32 = 0x56304f;  // = SUBTLE
    pub const SKY_6: u32 = 0x7a3e57;

    // Water colors
    pub const WATER_0: u32 = 0x1c3a40;
    pub const WATER_1: u32 = 0x050c0f;

    // Lotus pad colors
    pub const PAD: u32 = 0x1d3a29;
    pub const PAD_HI: u32 = 0x3b6c45;
    pub const PAD_LO: u32 = 0x0f2118;

    // Moon colors
    pub const MOON: u32 = 0xf4ece0;
    pub const MOON2: u32 = 0xd8cabf;

    // Glow
    pub const GLOW: u32 = 0x8d7296;

    // Stars/Sparkles
    pub const STAR: u32 = 0xece6ff;
    pub const SPARK: u32 = 0xf1e6d6;

    // Firefly colors
    pub const FIREFLY_CORE: u32 = 0xfff6c0;
    pub const FIREFLY_GLOW: u32 = 0xb9d86a;
    pub const FIREFLY_DIM: u32 = 0x7d9a40;

    // Accent variations
    pub const ACCENT_LO: u32 = 0x6c2b3e;
    pub const ACCENT_HI: u32 = 0xf2c35a;

    // Semantic colors
    pub const SUCCESS: u32 = 0xa6e3a1;
    pub const WARNING: u32 = 0xf9e2af;
    pub const ERROR: u32 = 0xf38ba8;
    pub const INFO: u32 = 0x89b4fa;
}

/// Mix two colors with factor t (0.0 to 1.0)
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    if t <= 0.0 { return a; }
    if t >= 1.0 { return b; }
    let t256 = (t * 256.0) as u32;
    let inv = 256 - t256;
    (((((a >> 16) & 0xFF) * inv + ((b >> 16) & 0xFF) * t256) >> 8) << 16) |
    (((((a >> 8) & 0xFF) * inv + ((b >> 8) & 0xFF) * t256) >> 8) << 8) |
    ((((a & 0xFF) * inv + (b & 0xFF) * t256) >> 8))
}

/// Convert u32 RGB to (r, g, b) tuple
pub fn rgb_components(c: u32) -> (u8, u8, u8) {
    ((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Sky gradient colors as array for easy interpolation
pub const SKY_GRADIENT: [u32; 7] = [
    colors::SKY_0,
    colors::SKY_1,
    colors::SKY_2,
    colors::SKY_3,
    colors::SKY_4,
    colors::SKY_5,
    colors::SKY_6,
];

/// Get sky color at normalized position (0.0 to 1.0)
pub fn sky_color(t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0) * 6.0;
    let i = t as usize;
    let f = t - i as f32;
    if i >= 6 {
        SKY_GRADIENT[6]
    } else {
        mix(SKY_GRADIENT[i], SKY_GRADIENT[i + 1], f)
    }
}

/// Tone mapping for spectrogram accumulation (matches pc_tone from points.c)
pub fn build_tone_map() -> [u32; 1024] {
    let mut tone = [0u32; 1024];
    for i in 0..1024 {
        let g = 1.0 - (-i as f32 / 1024.0 * 5.5).exp();
        let g = g.powf(1.15);
        let c = (g * 210.0) as u32;
        tone[i] = ((c << 16) | (c << 8) | ((c as f32 * 0.97) as u32)) & 0xFFFFFF;
    }
    tone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mix() {
        assert_eq!(mix(0x000000, 0xFFFFFF, 0.0), 0x000000);
        assert_eq!(mix(0x000000, 0xFFFFFF, 1.0), 0xFFFFFF);
        let mid = mix(0x000000, 0xFFFFFF, 0.5);
        assert!((mid & 0xFF) > 120 && (mid & 0xFF) < 136);
    }

    #[test]
    fn test_sky_gradient() {
        assert_eq!(sky_color(0.0), colors::SKY_0);
        assert_eq!(sky_color(1.0), colors::SKY_6);
        let mid = sky_color(0.5);
        assert!(mid != colors::SKY_0 && mid != colors::SKY_6);
    }
}