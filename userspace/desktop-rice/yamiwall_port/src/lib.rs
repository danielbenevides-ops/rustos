//! yamiwall-wayland: Port of yamiwall's "espectro" scene to Wayland
//!
//! This crate implements the audio-reactive point cloud spectrogram from yamiwall
//! (originally in C at /tmp/yamiwall_extracted2/yamiwall/src/points.c)
//! adapted for Wayland using smithay-client-toolkit and PipeWire for audio capture.
//!
//! Color palette derived from yamiwall:
//!   Accent (sakura):     #d9577c
//!   Background:          #07060c
//!   Surface:             #0d0b18
//!   Overlay:             #161229
//!   Text:                #ece6ff
//!   Subtle:              #56304f

pub mod audio;
pub mod noise;
pub mod palette;
pub mod renderer;
#[cfg(target_os = "linux")]
pub mod wayland;

use crate::renderer::SpectrogramRenderer;
#[cfg(target_os = "linux")]
use crate::wayland::YamiwallLayer;
use clap::Parser;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Parser, Debug)]
#[command(name = "yamiwall-wayland", version, about = "yamiwall espectro scene for Wayland")]
struct Args {
    /// Render scale (internal resolution divider)
    #[arg(short, long, default_value_t = 3)]
    scale: u32,

    /// Target FPS
    #[arg(short, long, default_value_t = 30)]
    fps: u32,

    /// Output width
    #[arg(long, default_value_t = 1920)]
    width: u32,

    /// Output height
    #[arg(long, default_value_t = 1080)]
    height: u32,

    /// Disable audio capture (use synthetic)
    #[arg(long)]
    no_audio: bool,

    /// Run in headless mode (generate frames)
    #[arg(long)]
    headless: bool,

    /// Output directory for headless mode
    #[arg(long)]
    output_dir: Option<String>,

    /// Number of frames in headless mode
    #[arg(long, default_value_t = 300)]
    frames: u32,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let args = Args::parse();

    // Initialize renderer
    let mut renderer = SpectrogramRenderer::new(
        args.width,
        args.height,
        args.scale,
        !args.no_audio,
    )?;

    if args.headless {
        run_headless(&mut renderer, &args)?;
    } else {
        run_wayland(&mut renderer, &args)?;
    }

    Ok(())
}

fn run_headless(
    renderer: &mut SpectrogramRenderer,
    args: &Args,
) -> Result<(), Box<dyn std::error::Error>> {
    let output_dir = args.output_dir.as_deref()
        .ok_or("headless mode requires --output-dir")?;
    std::fs::create_dir_all(output_dir)?;

    println!("Generating {} frames to {}...", args.frames, output_dir);

    let frame_time = Duration::from_secs_f64(1.0 / args.fps as f64);
    let mut last_frame = Instant::now();

    for frame in 0..args.frames {
        let now = Instant::now();
        let dt = now.duration_since(last_frame).as_secs_f32();
        last_frame = now;

        let fb = renderer.render_frame(dt);

        // Save frame (requires `image` feature)
        #[cfg(feature = "headless")]
        {
            use image::{ImageBuffer, Rgb};
            let mut img = ImageBuffer::new(renderer.width(), renderer.height());
            for (x, y, pixel) in img.enumerate_pixels_mut() {
                let idx = (y as usize * renderer.width() + x as usize) as usize;
                let color = fb[idx];
                *pixel = Rgb([(color >> 16) as u8, (color >> 8) as u8, color as u8]);
            }
            img.save(format!("{}/frame_{:04d}.png", output_dir, frame))?;
        }

        #[cfg(not(feature = "headless"))]
        {
            eprintln!("headless feature not enabled, skipping frame save");
        }

        if frame % 30 == 0 {
            println!("  Frame {}/{}", frame, args.frames);
        }

        // Maintain frame rate
        let elapsed = Instant::now().duration_since(now);
        if elapsed < frame_time {
            std::thread::sleep(frame_time - elapsed);
        }
    }

    println!("Done!");
    Ok(())
}

#[cfg(target_os = "linux")]
fn run_wayland(
    renderer: &mut SpectrogramRenderer,
    args: &Args,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut layer = YamiwallLayer::new(renderer, args.width, args.height)?;
    layer.run(args.fps)?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn run_wayland(
    _renderer: &mut SpectrogramRenderer,
    _args: &Args,
) -> Result<(), Box<dyn std::error::Error>> {
    Err("Wayland support only available on Linux".into())
}