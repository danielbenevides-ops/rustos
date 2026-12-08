#!/usr/bin/env python3
"""
RustOS Tutorial Pipeline Initialization
========================================
Sets up the complete pipeline environment: directories, configs, assets, and dependencies.
"""

import os
import sys
import shutil
import subprocess
from pathlib import Path

def run_cmd(cmd, check=True):
    """Run shell command."""
    print(f"  $ {' '.join(cmd) if isinstance(cmd, list) else cmd}")
    result = subprocess.run(cmd, shell=isinstance(cmd, str), capture_output=True, text=True)
    if check and result.returncode != 0:
        print(f"  ✗ Failed: {result.stderr}")
        return False
    if result.stdout:
        print(f"  {result.stdout.strip()}")
    return True

def create_directories():
    """Create all required directories."""
    dirs = [
        "config",
        "scripts/templates",
        "recording",
        "narration",
        "subtitles",
        "thumbnails",
        "upload",
        "playlists",
        "analytics",
        "community",
        "accessibility",
        "assets/fonts",
        "assets/music",
        "assets/sfx",
        "output/recordings",
        "output/processed",
        "output/narration",
        "output/subtitles",
        "output/thumbnails",
        "output/analytics",
        "output/accessibility/captions",
        "output/accessibility/audio_descriptions",
        "output/accessibility/transcripts",
        "output/community",
        "output/scripts",
        "output/pipelines",
        "docs",
        "tests"
    ]
    
    print("Creating directories...")
    for d in dirs:
        Path(d).mkdir(parents=True, exist_ok=True)
        print(f"  ✓ {d}")

def create_placeholder_assets():
    """Create placeholder asset files."""
    assets = {
        "assets/fonts/Rajdhani-Bold.ttf": "Download from: https://fonts.google.com/specimen/Rajdhani",
        "assets/fonts/Inter-Regular.ttf": "Download from: https://fonts.google.com/specimen/Inter",
        "assets/fonts/JetBrainsMono-Regular.ttf": "Download from: https://www.jetbrains.com/lp/mono/",
        "assets/logo.png": "Place RustOS logo here (512x512 PNG)",
        "assets/watermark.png": "Place watermark here (512x512 PNG with transparency)",
        "assets/intro.mp4": "Place intro video here (5-10 seconds, 1080p)",
        "assets/outro.mp4": "Place outro video here (5-10 seconds, 1080p)",
    }
    
    print("\nCreating placeholder assets...")
    for path, note in assets.items():
        p = Path(path)
        if not p.exists():
            p.parent.mkdir(parents=True, exist_ok=True)
            if path.endswith(".txt") or path.endswith(".md"):
                p.write_text(note)
            else:
                p.touch()
            print(f"  ✓ Created placeholder: {path}")
        else:
            print(f"  ✓ Already exists: {path}")

def check_dependencies():
    """Check for required system dependencies."""
    deps = {
        "ffmpeg": "Video/audio processing",
        "obs": "OBS Studio for recording",
        "python3": "Python 3.10+",
        "pip": "Python package manager",
        "git": "Version control",
    }
    
    print("\nChecking system dependencies...")
    missing = []
    for cmd, desc in deps.items():
        result = subprocess.run(["which" if sys.platform != "win32" else "where", cmd], 
                              capture_output=True)
        if result.returncode == 0:
            print(f"  ✓ {cmd} - {desc}")
        else:
            print(f"  ✗ {cmd} - {desc} (MISSING)")
            missing.append(cmd)
    
    if missing:
        print(f"\nMissing dependencies: {', '.join(missing)}")
        print("Please install them before continuing.")
        return False
    return True

def install_python_deps():
    """Install Python dependencies."""
    print("\nInstalling Python dependencies...")
    if Path("requirements.txt").exists():
        return run_cmd([sys.executable, "-m", "pip", "install", "-r", "requirements.txt"])
    else:
        print("  requirements.txt not found")
        return False

def setup_git_hooks():
    """Set up git hooks for quality checks."""
    hooks_dir = Path(".git/hooks")
    if not hooks_dir.exists():
        print("\nNot a git repository, skipping git hooks")
        return
    
    pre_commit = hooks_dir / "pre-commit"
    hook_content = """#!/bin/sh
# RustOS Tutorial Pipeline - Pre-commit Hook
echo "Running pre-commit checks..."

# Format Python files
black --check . || exit 1
ruff check . || exit 1

# Check for secrets
if git diff --cached --name-only | xargs grep -l "API_KEY\\|SECRET\\|TOKEN" 2>/dev/null; then
    echo "ERROR: Potential secrets detected in staged files!"
    exit 1
fi

echo "Pre-commit checks passed!"
"""
    pre_commit.write_text(hook_content)
    pre_commit.chmod(0o755)
    print("  ✓ Git pre-commit hook installed")

def verify_setup():
    """Verify the pipeline setup."""
    print("\nVerifying setup...")
    
    checks = [
        ("config/pipeline.yaml", "Main configuration"),
        ("scripts/templates/base_script.j2", "Base script template"),
        ("scripts/templates/01_installation_script.j2", "Installation script template"),
        ("scripts/templates/02_packages_script.j2", "Packages script template"),
        ("scripts/templates/03_desktop_script.j2", "Desktop script template"),
        ("scripts/templates/04_dev_script.j2", "Dev script template"),
        ("scripts/templates/05_admin_script.j2", "Admin script template"),
        ("scripts/templates/06_kernel_script.j2", "Kernel script template"),
        ("scripts/templates/07_containers_script.j2", "Containers script template"),
        ("recording/obs_setup.py", "OBS setup script"),
        ("recording/post_process.py", "Post-processing script"),
        ("narration/tts_generator.py", "TTS generator"),
        ("narration/voice_mixer.py", "Voice mixer"),
        ("subtitles/subtitle_generator.py", "Subtitle generator"),
        ("thumbnails/thumbnail_generator.py", "Thumbnail generator"),
        ("upload/youtube_uploader.py", "YouTube uploader"),
        ("playlists/playlist_manager.py", "Playlist manager"),
        ("analytics/analytics_tracker.py", "Analytics tracker"),
        ("community/contribution_manager.py", "Community manager"),
        ("accessibility/accessibility_manager.py", "Accessibility manager"),
        ("pipeline_orchestrator.py", "Pipeline orchestrator"),
        ("requirements.txt", "Python dependencies"),
        ("Makefile", "Build automation"),
        ("README.md", "Documentation"),
        (".gitignore", "Git ignore rules"),
    ]
    
    all_ok = True
    for path, desc in checks:
        if Path(path).exists():
            print(f"  ✓ {path} - {desc}")
        else:
            print(f"  ✗ {path} - {desc} (MISSING)")
            all_ok = False
    
    return all_ok

def main():
    print("=" * 60)
    print("RustOS Tutorial Pipeline Initialization")
    print("=" * 60)
    
    # Check if already initialized
    if Path("config/pipeline.yaml").exists():
        response = input("\nPipeline already initialized. Reinitialize? (y/N): ")
        if response.lower() != 'y':
            print("Aborted.")
            return
    
    # Step 1: Check dependencies
    if not check_dependencies():
        sys.exit(1)
    
    # Step 2: Create directories
    create_directories()
    
    # Step 3: Create placeholder assets
    create_placeholder_assets()
    
    # Step 4: Install Python dependencies
    if not install_python_deps():
        print("\nFailed to install Python dependencies. Please run manually:")
        print("  pip install -r requirements.txt")
        sys.exit(1)
    
    # Step 5: Setup git hooks
    setup_git_hooks()
    
    # Step 6: Verify setup
    if not verify_setup():
        print("\n⚠ Some files are missing. Please check the output above.")
        sys.exit(1)
    
    print("\n" + "=" * 60)
    print("✓ Pipeline initialization complete!")
    print("=" * 60)
    print("\nNext steps:")
    print("1. Edit config/pipeline.yaml with your API keys and paths")
    print("2. Place client_secrets.json in config/ (from Google Cloud Console)")
    print("3. Add real assets to assets/ (fonts, logo, intro/outro videos)")
    print("4. Run: make pipeline-run ID=01-installation")
    print("\nFor help: make help")

if __name__ == "__main__":
    main()