# RustOS Tutorial Assets

This directory contains all static assets used in the video production pipeline.

## Directory Structure

```
assets/
├── fonts/
│   ├── Rajdhani-Bold.ttf        # Primary heading font
│   ├── Inter-Regular.ttf        # Secondary UI font
│   └── JetBrainsMono-Regular.ttf # Code/monospace font
├── images/
│   ├── logo.png                 # RustOS logo (transparent, 512x512)
│   ├── logo_white.png           # White variant for dark backgrounds
│   ├── watermark.png            # Subtle watermark (1000x1000)
│   ├── backgrounds/             # Background images for thumbnails
│   └── icons/                   # Category icons (SVG preferred)
├── video/
│   ├── intro.mp4                # Channel intro (5-10 seconds)
│   ├── outro.mp4                # Channel outro with CTA (10-15 seconds)
│   └── transitions/             # Transition animations
├── audio/
│   ├── music/
│   │   ├── intro_music.wav      # Intro background music
│   │   ├── outro_music.wav      # Outro background music
│   │   └── background_loops/    # Loopable background tracks
│   └── sfx/
│       ├── click.wav            # UI click sound
│       ├── whoosh.wav           # Scene transition
│       ├── pop.wav              # Code reveal
│       ├── chime.wav            # Success notification
│       ├── alert.wav            # Error/warning
│       └── sparkle.wav          # Tip highlight
└── templates/
    ├── canva_templates.json     # Canva template specifications
    └── obs_scenes/              # OBS scene collection exports
```

## Required Assets

### Fonts
Download and place in `fonts/`:
- **Rajdhani Bold** - https://fonts.google.com/specimen/Rajdhani
- **Inter Regular** - https://fonts.google.com/specimen/Inter
- **JetBrains Mono Regular** - https://fonts.google.com/specimen/JetBrains+Mono

### Logo
- Source: RustOS brand kit
- Format: PNG with transparency
- Sizes: 512x512 (master), generate variants as needed

### Intro/Outro Videos
- **Intro** (5-10s): RustOS logo animation + channel name
- **Outro** (10-15s): Subscribe button, next video, social links
- Format: MP4, 1920x1080, 30fps, H.264
- Audio: Background music at -20dB

### Sound Effects
All SFX should be:
- Format: WAV, 48kHz, 16-bit minimum
- Duration: <1 second each
- Normalized to -16 LUFS
- Licensed for commercial use (or CC0)

### Music
- License: Royalty-free, commercial use allowed
- Format: WAV, 48kHz, 24-bit
- Loudness: -20 LUFS (background), -16 LUFS (featured)
- Length: Loops (30-60s) for background, full tracks for intro/outro

## Asset Generation Commands

```bash
# Generate Canva template specs
python thumbnails/thumbnail_generator.py --create-templates assets/templates

# Create OBS scene collection
python recording/obs_setup.py

# Generate subtitle style guide
python subtitles/subtitle_generator.py --create-guide assets/subtitle_style.json

# Create accessibility style guide
python accessibility/accessibility_manager.py --create-guide assets/accessibility_style.json

# Create contribution templates
python community/contribution_manager.py --create-templates assets/github_templates
```

## Naming Conventions

| Asset Type | Pattern | Example |
|------------|---------|---------|
| Fonts | `{Family}-{Weight}.ttf` | `Rajdhani-Bold.ttf` |
| Images | `{purpose}_{variant}.png` | `logo_white.png` |
| Videos | `{purpose}.mp4` | `intro.mp4` |
| Audio | `{category}_{name}.wav` | `sfx_click.wav` |
| Templates | `{platform}_{purpose}.json` | `canva_templates.json` |

## Updating Assets

1. Replace files in place (keep same names)
2. Run pipeline quality check: `python pipeline.py --tutorial 01-installation --stages quality_check`
3. Regenerate thumbnails if logo/colors change: `python pipeline.py --tutorial 01-installation --stages thumbnail_generation`
4. Update pipeline.yaml if paths change

## License Requirements

All assets must be:
- Original RustOS branding, OR
- CC0 / Public Domain, OR
- Licensed for commercial use with modification rights
- Attribution documented in `LICENSES.md` (create if needed)

## Quick Start

```bash
# 1. Create directory structure
mkdir -p assets/{fonts,images/{backgrounds,icons},video/transitions,audio/{music/background_loops,sfx},templates}

# 2. Download fonts
cd assets/fonts
wget https://github.com/google/fonts/raw/main/ofl/rajdhani/Rajdhani-Bold.ttf
wget https://github.com/google/fonts/raw/main/ofl/inter/Inter-Regular.ttf
wget https://github.com/JetBrains/JetBrainsMono/raw/master/fonts/ttf/JetBrainsMono-Regular.ttf

# 3. Add your logo, intro/outro videos, and sound effects

# 4. Verify
python pipeline.py --tutorial 01-installation --stages quality_check
```