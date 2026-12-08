#!/usr/bin/env python3
"""
Subtitle Generation for RustOS Tutorials
=========================================
Generates subtitles using Whisper, translates to multiple languages,
and formats for various output formats (VTT, SRT, ASS).
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import List, Dict, Any, Optional
from dataclasses import dataclass
import yaml

@dataclass
class SubtitleConfig:
    generator: str = "whisper"
    whisper_model: str = "large-v3"
    languages: List[str] = None
    format: str = "vtt"
    max_chars_per_line: int = 42
    max_lines: int = 2
    min_duration: float = 1.0
    max_duration: float = 7.0
    reading_speed_wpm: int = 180
    font: str = "Inter"
    font_size: int = 24
    color: str = "#FFFFFF"
    outline_color: str = "#000000"
    outline_width: int = 2
    position: str = "bottom"
    margin_bottom: int = 50

    def __post_init__(self):
        if self.languages is None:
            self.languages = ["en", "pt-BR", "es", "zh-CN", "ja", "de", "fr"]

class SubtitleGenerator:
    def __init__(self, config: SubtitleConfig = None):
        self.config = config or SubtitleConfig()
        self.ffmpeg = self._find_ffmpeg()
    
    def _find_ffmpeg(self) -> str:
        for cmd in ["ffmpeg", "ffmpeg.exe"]:
            if subprocess.run(["where" if sys.platform == "win32" else "which", cmd], 
                            capture_output=True).returncode == 0:
                return cmd
        raise FileNotFoundError("ffmpeg not found")
    
    def extract_audio(self, video_path: str, output_path: str) -> bool:
        """Extract audio from video for transcription."""
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", video_path,
            "-vn",
            "-acodec", "pcm_s16le",
            "-ar", "16000",
            "-ac", "1",
            output_path
        ]
        result = subprocess.run(cmd, capture_output=True)
        return result.returncode == 0
    
    def transcribe_whisper(self, audio_path: str, language: str, 
                          output_path: str) -> bool:
        """Transcribe using Whisper."""
        try:
            import whisper
        except ImportError:
            print("openai-whisper not installed")
            return False
        
        print(f"Loading Whisper model: {self.config.whisper_model}")
        model = whisper.load_model(self.config.whisper_model)
        
        print(f"Transcribing {audio_path}...")
        result = model.transcribe(
            audio_path,
            language=language if language != "auto" else None,
            task="transcribe",
            word_timestamps=True,
            verbose=True
        )
        
        # Save raw result
        with open(output_path.replace(".vtt", ".json"), "w") as f:
            json.dump(result, f, indent=2)
        
        # Convert to subtitle format
        self._write_subtitles(result["segments"], output_path, language)
        return True
    
    def _write_subtitles(self, segments: List[Dict], output_path: str, language: str):
        """Write subtitle file in configured format."""
        fmt = self.config.format.lower()
        
        if fmt == "vtt":
            self._write_vtt(segments, output_path, language)
        elif fmt == "srt":
            self._write_srt(segments, output_path, language)
        elif fmt == "ass":
            self._write_ass(segments, output_path, language)
        else:
            raise ValueError(f"Unsupported format: {fmt}")
    
    def _write_vtt(self, segments: List[Dict], output_path: str, language: str):
        """Write WebVTT format."""
        with open(output_path, "w", encoding="utf-8") as f:
            f.write("WEBVTT\n\n")
            f.write(f"Kind: captions\nLanguage: {language}\n\n")
            
            for i, seg in enumerate(segments):
                start = self._format_time_vtt(seg["start"])
                end = self._format_time_vtt(seg["end"])
                text = self._split_lines(seg["text"].strip())
                
                f.write(f"{i+1}\n")
                f.write(f"{start} --> {end}\n")
                f.write(f"{text}\n\n")
    
    def _write_srt(self, segments: List[Dict], output_path: str, language: str):
        """Write SRT format."""
        with open(output_path, "w", encoding="utf-8") as f:
            for i, seg in enumerate(segments):
                start = self._format_time_srt(seg["start"])
                end = self._format_time_srt(seg["end"])
                text = self._split_lines(seg["text"].strip())
                
                f.write(f"{i+1}\n")
                f.write(f"{start} --> {end}\n")
                f.write(f"{text}\n\n")
    
    def _write_ass(self, segments: List[Dict], output_path: str, language: str):
        """Write ASS (Advanced SubStation Alpha) format."""
        style = f"Style: Default,{self.config.font},{self.config.font_size}," \
                f"{self._color_to_ass(self.config.color)}," \
                f"{self._color_to_ass(self.config.outline_color)}," \
                f"{self._color_to_ass('000000')},{self._color_to_ass('000000')}," \
                f"0,0,0,0,{self.config.outline_width},0,0,0,1,0,0,0,1"
        
        with open(output_path, "w", encoding="utf-8") as f:
            f.write("[Script Info]\n")
            f.write(f"Title: RustOS Tutorial Subtitles\n")
            f.write(f"ScriptType: v4.00+\n")
            f.write(f"WrapStyle: 0\n")
            f.write(f"ScaledBorderAndShadow: yes\n")
            f.write(f"PlayResX: 1920\n")
            f.write(f"PlayResY: 1080\n\n")
            
            f.write("[V4+ Styles]\n")
            f.write("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n")
            f.write(f"{style}\n\n")
            
            f.write("[Events]\n")
            f.write("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n")
            
            for seg in segments:
                start = self._format_time_ass(seg["start"])
                end = self._format_time_ass(seg["end"])
                text = seg["text"].strip().replace("\n", "\\N")
                text = self._split_lines_ass(text)
                
                f.write(f"Dialogue: 0,{start},{end},Default,,0,0,{self.config.margin_bottom},,{text}\n")
    
    def _format_time_vtt(self, seconds: float) -> str:
        """Format time for VTT (HH:MM:SS.mmm)."""
        hours = int(seconds // 3600)
        minutes = int((seconds % 3600) // 60)
        secs = seconds % 60
        return f"{hours:02d}:{minutes:02d}:{secs:06.3f}"
    
    def _format_time_srt(self, seconds: float) -> str:
        """Format time for SRT (HH:MM:SS,mmm)."""
        hours = int(seconds // 3600)
        minutes = int((seconds % 3600) // 60)
        secs = int(seconds % 60)
        millis = int((seconds % 1) * 1000)
        return f"{hours:02d}:{minutes:02d}:{secs:02d},{millis:03d}"
    
    def _format_time_ass(self, seconds: float) -> str:
        """Format time for ASS (H:MM:SS.cc)."""
        hours = int(seconds // 3600)
        minutes = int((seconds % 3600) // 60)
        secs = seconds % 60
        return f"{hours}:{minutes:02d}:{secs:05.2f}"
    
    def _color_to_ass(self, color: str) -> str:
        """Convert hex color to ASS format (BBGGRR&H)."""
        color = color.lstrip("#")
        if len(color) == 6:
            r, g, b = color[0:2], color[2:4], color[4:6]
            return f"&H{b}{g}{r}"
        return "&HFFFFFF"
    
    def _split_lines(self, text: str) -> str:
        """Split text into lines respecting character limits."""
        words = text.split()
        lines = []
        current_line = []
        current_length = 0
        
        for word in words:
            word_len = len(word)
            if current_length + word_len + 1 <= self.config.max_chars_per_line:
                current_line.append(word)
                current_length += word_len + 1
            else:
                if current_line:
                    lines.append(" ".join(current_line))
                current_line = [word]
                current_length = word_len
        
        if current_line:
            lines.append(" ".join(current_line))
        
        # Limit lines
        if len(lines) > self.config.max_lines:
            # Try to rebalance
            lines = self._rebalance_lines(lines)
        
        return "\n".join(lines[:self.config.max_lines])
    
    def _split_lines_ass(self, text: str) -> str:
        """Split text for ASS format (uses \\N for line breaks)."""
        return self._split_lines(text).replace("\n", "\\N")
    
    def _rebalance_lines(self, lines: List[str]) -> List[str]:
        """Rebalance lines to fit within max_lines."""
        all_text = " ".join(lines)
        words = all_text.split()
        
        # Calculate target length per line
        target_len = len(all_text) // self.config.max_lines + 5
        
        new_lines = []
        current = []
        current_len = 0
        
        for word in words:
            if current_len + len(word) + 1 <= target_len and len(new_lines) < self.config.max_lines - 1:
                current.append(word)
                current_len += len(word) + 1
            else:
                new_lines.append(" ".join(current))
                current = [word]
                current_len = len(word)
        
        if current:
            new_lines.append(" ".join(current))
        
        return new_lines[:self.config.max_lines]
    
    def translate_subtitles(self, source_path: str, target_lang: str, 
                           output_path: str) -> bool:
        """Translate subtitles using DeepL or other provider."""
        provider = self.config.translation_provider if hasattr(self.config, 'translation_provider') else "deepl"
        
        if provider == "deepl":
            return self._translate_deepl(source_path, target_lang, output_path)
        elif provider == "google":
            return self._translate_google(source_path, target_lang, output_path)
        else:
            print(f"Translation provider {provider} not implemented")
            return False
    
    def _translate_deepl(self, source_path: str, target_lang: str, output_path: str) -> bool:
        """Translate using DeepL API."""
        import aiohttp
        import asyncio
        
        api_key = os.getenv("DEEPL_API_KEY")
        if not api_key:
            print("DEEPL_API_KEY not set")
            return False
        
        # Read source subtitles
        with open(source_path, "r", encoding="utf-8") as f:
            content = f.read()
        
        # Parse segments (simplified - assumes VTT)
        segments = self._parse_vtt(content)
        texts = [seg["text"] for seg in segments]
        
        async def translate_batch():
            url = "https://api-free.deepl.com/v2/translate"
            headers = {"Authorization": f"DeepL-Auth-Key {api_key}"}
            
            # DeepL has limits, batch appropriately
            batch_size = 50
            translated = []
            
            for i in range(0, len(texts), batch_size):
                batch = texts[i:i+batch_size]
                data = {
                    "text": batch,
                    "target_lang": target_lang.replace("-", "").upper(),
                    "preserve_formatting": True
                }
                
                async with aiohttp.ClientSession() as session:
                    async with session.post(url, json=data, headers=headers) as resp:
                        if resp.status == 200:
                            result = await resp.json()
                            translated.extend([t["text"] for t in result["translations"]])
                        else:
                            print(f"DeepL error: {await resp.text()}")
                            return False
            return translated
        
        translated = asyncio.run(translate_batch())
        if not translated:
            return False
        
        # Write translated subtitles
        for i, seg in enumerate(segments):
            seg["text"] = translated[i]
        
        self._write_vtt(segments, output_path, target_lang)
        return True
    
    def _parse_vtt(self, content: str) -> List[Dict]:
        """Parse VTT content into segments."""
        segments = []
        lines = content.split("\n")
        
        i = 0
        while i < len(lines):
            line = lines[i].strip()
            if "-->" in line:
                # Parse timestamp
                parts = line.split("-->")
                start = self._parse_time_vtt(parts[0].strip())
                end = self._parse_time_vtt(parts[1].strip())
                
                # Get text (next non-empty lines)
                i += 1
                text_lines = []
                while i < len(lines) and lines[i].strip():
                    text_lines.append(lines[i].strip())
                    i += 1
                
                segments.append({
                    "start": start,
                    "end": end,
                    "text": "\n".join(text_lines)
                })
            i += 1
        
        return segments
    
    def _parse_time_vtt(self, time_str: str) -> float:
        """Parse VTT timestamp to seconds."""
        parts = time_str.split(":")
        hours = int(parts[0])
        minutes = int(parts[1])
        seconds = float(parts[2])
        return hours * 3600 + minutes * 60 + seconds
    
    def quality_check(self, subtitle_path: str) -> Dict[str, Any]:
        """Run quality checks on subtitles."""
        with open(subtitle_path, "r", encoding="utf-8") as f:
            content = f.read()
        
        segments = self._parse_vtt(content)
        
        issues = []
        for i, seg in enumerate(segments):
            text = seg["text"]
            duration = seg["end"] - seg["start"]
            
            # Check reading speed
            words = len(text.split())
            wpm = (words / duration) * 60 if duration > 0 else 0
            if wpm > self.config.reading_speed_wpm:
                issues.append(f"Segment {i+1}: Reading speed {wpm:.0f} WPM exceeds {self.config.reading_speed_wpm}")
            
            # Check duration
            if duration < self.config.min_duration:
                issues.append(f"Segment {i+1}: Duration {duration:.1f}s below minimum {self.config.min_duration}s")
            if duration > self.config.max_duration:
                issues.append(f"Segment {i+1}: Duration {duration:.1f}s exceeds maximum {self.config.max_duration}s")
            
            # Check line length
            for line in text.split("\n"):
                if len(line) > self.config.max_chars_per_line:
                    issues.append(f"Segment {i+1}: Line exceeds {self.config.max_chars_per_line} chars: '{line[:50]}...'")
            
            # Check line count
            if len(text.split("\n")) > self.config.max_lines:
                issues.append(f"Segment {i+1}: {len(text.split(chr(10)))} lines exceeds maximum {self.config.max_lines}")
        
        return {
            "total_segments": len(segments),
            "total_duration": segments[-1]["end"] if segments else 0,
            "issues": issues,
            "passed": len(issues) == 0
        }
    
    def embed_subtitles(self, video_path: str, subtitle_path: str, 
                       output_path: str, language: str = "eng") -> bool:
        """Embed subtitles into video file."""
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", video_path,
            "-i", subtitle_path,
            "-c:v", "copy",
            "-c:a", "copy",
            "-c:s", "mov_text",
            "-metadata:s:s:0", f"language={language}",
            "-disposition:s:0", "default",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        return result.returncode == 0

def create_subtitle_style_guide(output_path: str):
    """Create subtitle style guide."""
    guide = {
        "general_rules": [
            "Maximum 2 lines per subtitle",
            "Maximum 42 characters per line",
            "Minimum display time: 1 second",
            "Maximum display time: 7 seconds",
            "Reading speed: 180 words per minute maximum",
            "Break at natural linguistic boundaries",
            "Keep names and numbers together",
            "Don't split articles from nouns"
        ],
        "formatting": {
            "speaker_labels": "Use [Speaker Name] at start of line",
            "sound_effects": "Use [sound description] in brackets",
            "music": "Use ♪ lyrics ♪ for sung text",
            "emphasis": "Use <i>italics</i> for emphasis (VTT/ASS only)",
            "position": "Bottom center, 50px margin"
        },
        "language_specific": {
            "en": "Standard English rules",
            "pt-BR": "Use Brazilian Portuguese conventions",
            "es": "Use inverted question/exclamation marks",
            "zh-CN": "No spaces between words, max 16 chars/line",
            "ja": "No spaces, max 13 chars/line, use 。、 punctuation",
            "de": "Compound words may exceed char limit, allow slightly longer lines",
            "fr": "Use non-breaking spaces before :;!?«»"
        },
        "technical_terms": {
            "keep_english": ["RustOS", "cargo", "crates.io", "CLI", "API", "GPU", "SSD", "UEFI", "BIOS", "Btrfs", "systemd", "Podman", "Kubernetes"],
            "translate": ["kernel", "driver", "package", "repository", "dependency", "bootloader", "filesystem"]
        }
    }
    
    with open(output_path, "w") as f:
        json.dump(guide, f, indent=2)
    
    print(f"Style guide created at {output_path}")

def main():
    import argparse
    parser = argparse.ArgumentParser(description="Generate subtitles for tutorials")
    parser.add_argument("video", help="Input video file")
    parser.add_argument("-o", "--output", default="output/subtitles", help="Output directory")
    parser.add_argument("-l", "--languages", nargs="+", default=["en"], help="Languages to generate")
    parser.add_argument("-f", "--format", choices=["vtt", "srt", "ass"], default="vtt", help="Output format")
    parser.add_argument("--model", default="large-v3", help="Whisper model")
    parser.add_argument("--translate", action="store_true", help="Translate to all configured languages")
    parser.add_argument("--quality-check", action="store_true", help="Run quality checks")
    parser.add_argument("--embed", help="Embed subtitles into video (output path)")
    parser.add_argument("--create-guide", help="Create style guide")
    args = parser.parse_args()
    
    if args.create_guide:
        create_subtitle_style_guide(args.create_guide)
        return
    
    config = SubtitleConfig(
        format=args.format,
        whisper_model=args.model,
        languages=args.languages
    )
    
    generator = SubtitleGenerator(config)
    output_dir = Path(args.output)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    # Extract audio
    audio_path = output_dir / "audio.wav"
    print("Extracting audio...")
    if not generator.extract_audio(args.video, str(audio_path)):
        print("Audio extraction failed")
        return
    
    # Generate subtitles for each language
    for lang in args.languages:
        print(f"\nGenerating {lang} subtitles...")
        subtitle_path = output_dir / f"subtitles_{lang}.{args.format}"
        
        if generator.transcribe_whisper(str(audio_path), lang, str(subtitle_path)):
            print(f"  ✓ {subtitle_path}")
            
            if args.quality_check:
                qc = generator.quality_check(str(subtitle_path))
                print(f"  Quality: {'PASS' if qc['passed'] else 'FAIL'}")
                for issue in qc["issues"]:
                    print(f"    - {issue}")
        else:
            print(f"  ✗ Failed")
    
    # Translate if requested
    if args.translate:
        source_lang = args.languages[0]
        source_path = output_dir / f"subtitles_{source_lang}.{args.format}"
        
        for lang in config.languages:
            if lang != source_lang:
                print(f"\nTranslating to {lang}...")
                target_path = output_dir / f"subtitles_{lang}.{args.format}"
                if generator.translate_subtitles(str(source_path), lang, str(target_path)):
                    print(f"  ✓ {target_path}")
                else:
                    print(f"  ✗ Failed")
    
    # Embed if requested
    if args.embed:
        for lang in args.languages:
            sub_path = output_dir / f"subtitles_{lang}.{args.format}"
            if sub_path.exists():
                out_path = Path(args.embed).with_stem(f"{Path(args.embed).stem}_{lang}")
                if generator.embed_subtitles(args.video, str(sub_path), str(out_path), lang):
                    print(f"Embedded {lang}: {out_path}")

if __name__ == "__main__":
    main()