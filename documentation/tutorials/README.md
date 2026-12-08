# RustOS Video Tutorial Production Pipeline

Complete production pipeline for creating professional RustOS tutorial videos, from script to published YouTube content with full accessibility and community contribution support.

## Features

- **Script Templates** - Jinja2 templates for 7 tutorial categories
- **Recording Automation** - OBS Studio configuration with scene collections
- **Post-Processing** - FFmpeg pipeline (normalize, silence removal, intro/outro)
- **Narration** - Multi-language TTS (Edge, Azure, ElevenLabs) + human voice mixing
- **Subtitles** - Whisper transcription + DeepL translation (7 languages)
- **Thumbnails** - Pillow/Canva generation for 4 platforms
- **YouTube Upload** - Full API integration with metadata, chapters, playlists
- **Playlist Management** - Auto-creation, syncing, reordering
- **Analytics** - YouTube Analytics reports + custom event tracking
- **Community Contributions** - GitHub/Discord workflow with tiered rewards
- **Accessibility** - Audio descriptions, enhanced captions, transcripts, WCAG 2.1 AA

## Quick Start

```bash
# 1. Install dependencies
pip install -r requirements.txt

# 2. Configure credentials
cp config/client_secrets.json.template config/client_secrets.json
# Edit with your Google Cloud OAuth credentials

# 3. Set environment variables
export DEEPL_API_KEY="your_deepl_key"
export CANVA_API_KEY="your_canva_key"
export ELEVENLABS_API_KEY="your_elevenlabs_key"
export AZURE_SPEECH_KEY="your_azure_key"
export AZURE_SPEECH_REGION="your_region"
export DISCORD_WEBHOOK_URL="your_webhook"

# 4. Setup OBS
python recording/obs_setup.py

# 5. Run full pipeline for a tutorial
python pipeline.py --tutorial 01-installation --full
```

## Pipeline Stages

```bash
# List all stages
python pipeline.py --list-stages

# Run specific stages
python pipeline.py --tutorial 01-installation --stages recording post_processing narration

# Resume from failure
python pipeline.py --tutorial 01-installation --full --skip-failed
```

## Tutorial Categories

| ID | Title | Category | Duration | Difficulty |
|----|-------|----------|----------|------------|
| 01-installation | Installation Walkthrough | getting-started | 15:00 | beginner |
| 02-packages | Package Management | package-management | 20:00 | beginner |
| 03-desktop | Desktop Customization | desktop | 25:00 | intermediate |
| 04-dev | Package Development | development | 30:00 | intermediate |
| 05-admin | System Administration | administration | 35:00 | advanced |
| 06-kernel | Kernel Development | kernel | 40:00 | expert |
| 07-containers | Container Deployment | containers | 30:00 | advanced |

## Directory Structure

```
tutorials/
├── config/
│   ├── pipeline.yaml          # Main configuration
│   ├── client_secrets.json    # YouTube OAuth (gitignored)
│   └── youtube_token.json     # Cached token (gitignored)
├── scripts/
│   └── templates/             # Jinja2 script templates
├── recording/
│   ├── obs_setup.py           # OBS configuration generator
│   └── post_process.py        # FFmpeg post-processing
├── narration/
│   ├── tts_generator.py       # Multi-provider TTS
│   └── voice_mixer.py         # Human + TTS mixing
├── subtitles/
│   └── subtitle_generator.py  # Whisper + translation
├── thumbnails/
│   └── thumbnail_generator.py # Pillow/Canva generation
├── upload/
│   └── youtube_uploader.py    # YouTube Data API
├── playlists/
│   └── playlist_manager.py    # Playlist management
├── analytics/
│   └── analytics_tracker.py   # YouTube Analytics
├── community/
│   ├── contribution_manager.py # Community workflow
│   └── templates/             # GitHub issue templates
├── accessibility/
│   └── accessibility_manager.py # AD, captions, transcripts
├── assets/                    # Fonts, logos, intro/outro, SFX
├── output/                    # Generated files (gitignored)
│   ├── recordings/
│   ├── processed/
│   ├── narration/
│   ├── subtitles/
│   ├── thumbnails/
│   ├── upload/
│   ├── analytics/
│   └── community/
└── pipeline.py                # Main orchestrator
```

## Configuration

Edit `config/pipeline.yaml` to customize:
- Project metadata (channel, languages, resolution)
- Tutorial definitions
- Recording settings (OBS, FFmpeg)
- Narration providers and voices
- Subtitle styling and translation
- Thumbnail templates and dimensions
- YouTube metadata templates
- Playlist structure
- Analytics metrics
- Community workflow
- Accessibility settings

## Requirements

- Python 3.10+
- FFmpeg (in PATH)
- OBS Studio (for recording)
- Google Cloud project with YouTube Data API v3 and YouTube Analytics API enabled
- DeepL API key (for translation)
- Optional: Azure Speech, ElevenLabs, Canva API keys

## Community Contributions

```bash
# Create GitHub issue templates
python community/contribution_manager.py --create-templates community/templates

# View contribution stats
python community/contribution_manager.py --stats "username"
```

## Accessibility

```bash
# Generate accessibility package
python accessibility/accessibility_manager.py \
  --tutorial 01-installation \
  --video output/processed/01-installation_processed.mp4 \
  --script output/scripts/01-installation_script.yaml \
  --chapters 'chapters.json' \
  --language en
```

## License

MIT License - See LICENSE file for details.

## Support

- Documentation: https://rustos.dev/docs/tutorials
- Discord: https://discord.gg/rustos
- GitHub: https://github.com/rustos/rustos-tutorials