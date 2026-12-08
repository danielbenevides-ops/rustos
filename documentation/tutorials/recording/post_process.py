#!/usr/bin/env python3
"""
FFmpeg Post-Processing Pipeline for RustOS Tutorials
=====================================================
Automated video post-processing: format conversion, audio normalization,
silence removal, intro/outro concatenation, and quality optimization.
"""

import json
import os
import subprocess
import sys
import argparse
from pathlib import Path
from typing import List, Optional, Dict, Any
from dataclasses import dataclass
import yaml

@dataclass
class ProcessingConfig:
    convert_to_mp4: bool = True
    normalize_audio: bool = True
    loudness_target: str = "-16 LUFS"
    true_peak: str = "-1.5 dBTP"
    remove_silence: bool = True
    silence_threshold: str = "-40dB"
    silence_duration: str = "0.5s"
    add_intro_outro: bool = True
    intro_path: str = ""
    outro_path: str = ""
    output_dir: str = ""
    crf: int = 20
    preset: str = "slow"
    tune: str = "animation"

class FFmpegProcessor:
    def __init__(self, config: ProcessingConfig):
        self.config = config
        self.ffmpeg = self._find_ffmpeg()
        self.ffprobe = self._find_ffprobe()
    
    def _find_ffmpeg(self) -> str:
        """Find ffmpeg executable."""
        for cmd in ["ffmpeg", "ffmpeg.exe"]:
            if subprocess.run(["where" if sys.platform == "win32" else "which", cmd], 
                            capture_output=True).returncode == 0:
                return cmd
        raise FileNotFoundError("ffmpeg not found in PATH")
    
    def _find_ffprobe(self) -> str:
        """Find ffprobe executable."""
        for cmd in ["ffprobe", "ffprobe.exe"]:
            if subprocess.run(["where" if sys.platform == "win32" else "which", cmd], 
                            capture_output=True).returncode == 0:
                return cmd
        raise FileNotFoundError("ffprobe not found in PATH")
    
    def get_video_info(self, input_path: str) -> Dict[str, Any]:
        """Get video information using ffprobe."""
        cmd = [
            self.ffprobe, "-v", "quiet",
            "-print_format", "json",
            "-show_format", "-show_streams",
            input_path
        ]
        result = subprocess.run(cmd, capture_output=True, text=True)
        return json.loads(result.stdout)
    
    def normalize_audio(self, input_path: str, output_path: str) -> bool:
        """Normalize audio to target loudness using EBU R128."""
        # First pass: measure loudness
        measure_cmd = [
            self.ffmpeg, "-v", "error",
            "-i", input_path,
            "-af", f"loudnorm=I={self.config.loudness_target.split()[0]}:"
                   f"TP={self.config.true_peak.split()[0]}:LRA=11:print_format=json",
            "-f", "null", "-"
        ]
        result = subprocess.run(measure_cmd, capture_output=True, text=True)
        
        # Parse measured values from last JSON line
        measured = {}
        for line in result.stderr.strip().split('\n'):
            if line.startswith('{'):
                measured = json.loads(line)
                break
        
        # Second pass: apply normalization
        measured_i = measured.get("input_i", "-16")
        measured_tp = measured.get("input_tp", "-1.5")
        measured_lra = measured.get("input_lra", "11")
        measured_thresh = measured.get("input_thresh", "-27")
        offset = measured.get("target_offset", "0")
        
        normalize_cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", input_path,
            "-af", f"loudnorm=I={self.config.loudness_target.split()[0]}:"
                   f"TP={self.config.true_peak.split()[0]}:LRA=11:"
                   f"measured_I={measured_i}:measured_TP={measured_tp}:"
                   f"measured_LRA={measured_lra}:measured_thresh={measured_thresh}:"
                   f"offset={offset}:linear=true:print_format=summary",
            "-c:v", "copy",
            output_path
        ]
        
        result = subprocess.run(normalize_cmd, capture_output=True)
        return result.returncode == 0
    
    def remove_silence(self, input_path: str, output_path: str) -> bool:
        """Remove silence segments from video."""
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", input_path,
            "-af", f"silenceremove=start_periods=1:start_threshold={self.config.silence_threshold}:"
                   f"start_duration={self.config.silence_duration}:"
                   f"stop_periods=-1:stop_threshold={self.config.silence_threshold}:"
                   f"stop_duration={self.config.silence_duration}",
            "-c:v", "copy",
            output_path
        ]
        result = subprocess.run(cmd, capture_output=True)
        return result.returncode == 0
    
    def concatenate_videos(self, inputs: List[str], output_path: str) -> bool:
        """Concatenate multiple videos using concat demuxer."""
        # Create concat file
        concat_file = Path(output_path).with_suffix(".txt")
        with open(concat_file, "w") as f:
            for inp in inputs:
                f.write(f"file '{os.path.abspath(inp)}'\n")
        
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-f", "concat", "-safe", "0",
            "-i", str(concat_file),
            "-c", "copy",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        concat_file.unlink(missing_ok=True)
        return result.returncode == 0
    
    def convert_to_mp4(self, input_path: str, output_path: str) -> bool:
        """Convert to MP4 with H.264/HEVC encoding."""
        # Determine encoder based on hardware
        encoder = "libx264"
        encoder_opts = []
        
        # Try hardware encoders
        hw_check = subprocess.run([self.ffmpeg, "-hide_banner", "-encoders"], 
                                capture_output=True, text=True)
        if "hevc_nvenc" in hw_check.stdout:
            encoder = "hevc_nvenc"
            encoder_opts = ["-preset", self.config.preset, "-cq", str(self.config.crf)]
        elif "h264_nvenc" in hw_check.stdout:
            encoder = "h264_nvenc"
            encoder_opts = ["-preset", self.config.preset, "-cq", str(self.config.crf)]
        elif "hevc_amf" in hw_check.stdout:
            encoder = "hevc_amf"
            encoder_opts = ["-quality", "quality", "-qp_i", str(self.config.crf)]
        else:
            encoder_opts = ["-preset", self.config.preset, "-crf", str(self.config.crf),
                          "-tune", self.config.tune, "-profile:v", "high", "-level", "5.1"]
        
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", input_path,
            "-c:v", encoder,
            *encoder_opts,
            "-c:a", "aac",
            "-b:a", "192k",
            "-ar", "48000",
            "-movflags", "+faststart",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        return result.returncode == 0
    
    def add_chapter_markers(self, input_path: str, output_path: str, 
                           chapters: List[Dict[str, Any]]) -> bool:
        """Add chapter markers to video."""
        # Create metadata file
        meta_file = Path(output_path).with_suffix(".meta.txt")
        with open(meta_file, "w") as f:
            f.write(";FFMETADATA1\n")
            for i, ch in enumerate(chapters):
                start_ms = int(ch.get("start_time", 0) * 1000)
                end_ms = int(ch.get("end_time", 0) * 1000) if i < len(chapters) - 1 else ""
                f.write(f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={start_ms}\n")
                if end_ms:
                    f.write(f"END={end_ms}\n")
                f.write(f"title={ch.get('title', f'Chapter {i+1}')}\n\n")
        
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", input_path,
            "-i", str(meta_file),
            "-map_metadata", "1",
            "-c", "copy",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        meta_file.unlink(missing_ok=True)
        return result.returncode == 0
    
    def generate_thumbnail(self, input_path: str, output_path: str, 
                          timestamp: str = "00:00:05") -> bool:
        """Generate thumbnail from video at timestamp."""
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-ss", timestamp,
            "-i", input_path,
            "-vframes", "1",
            "-vf", "scale=1280:720:force_original_aspect_ratio=decrease,"
                   "pad=1280:720:(ow-iw)/2:(oh-ih)/2:color=0x1A1A2E",
            "-q:v", "2",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        return result.returncode == 0
    
    def extract_audio(self, input_path: str, output_path: str) -> bool:
        """Extract audio track for separate processing."""
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", input_path,
            "-vn",
            "-acodec", "pcm_s24le",
            "-ar", "48000",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        return result.returncode == 0
    
    def process(self, input_path: str, chapters: List[Dict] = None) -> str:
        """Run full post-processing pipeline."""
        input_path = Path(input_path).resolve()
        output_dir = Path(self.config.output_dir) if self.config.output_dir else input_path.parent
        output_dir.mkdir(parents=True, exist_ok=True)
        
        base_name = input_path.stem
        current_file = str(input_path)
        temp_files = []
        
        print(f"Processing: {input_path.name}")
        
        # Step 1: Convert to MP4 if needed
        if self.config.convert_to_mp4 and input_path.suffix.lower() != ".mp4":
            mp4_file = output_dir / f"{base_name}_mp4.mp4"
            print("  Converting to MP4...")
            if not self.convert_to_mp4(current_file, str(mp4_file)):
                raise RuntimeError("MP4 conversion failed")
            temp_files.append(current_file)
            current_file = str(mp4_file)
        
        # Step 2: Remove silence
        if self.config.remove_silence:
            no_silence = output_dir / f"{base_name}_nosilence.mp4"
            print("  Removing silence...")
            if not self.remove_silence(current_file, str(no_silence)):
                raise RuntimeError("Silence removal failed")
            temp_files.append(current_file)
            current_file = str(no_silence)
        
        # Step 3: Normalize audio
        if self.config.normalize_audio:
            normalized = output_dir / f"{base_name}_normalized.mp4"
            print("  Normalizing audio...")
            if not self.normalize_audio(current_file, str(normalized)):
                raise RuntimeError("Audio normalization failed")
            temp_files.append(current_file)
            current_file = str(normalized)
        
        # Step 4: Add intro/outro
        if self.config.add_intro_outro:
            inputs = []
            if self.config.intro_path and os.path.exists(self.config.intro_path):
                inputs.append(self.config.intro_path)
            inputs.append(current_file)
            if self.config.outro_path and os.path.exists(self.config.outro_path):
                inputs.append(self.config.outro_path)
            
            if len(inputs) > 1:
                with_intro = output_dir / f"{base_name}_final.mp4"
                print("  Adding intro/outro...")
                if not self.concatenate_videos(inputs, str(with_intro)):
                    raise RuntimeError("Concatenation failed")
                temp_files.append(current_file)
                current_file = str(with_intro)
        
        # Step 5: Add chapter markers
        if chapters:
            with_chapters = output_dir / f"{base_name}_chapters.mp4"
            print("  Adding chapter markers...")
            if not self.add_chapter_markers(current_file, str(with_chapters), chapters):
                raise RuntimeError("Chapter markers failed")
            temp_files.append(current_file)
            current_file = str(with_chapters)
        
        # Final output
        final_output = output_dir / f"{base_name}_processed.mp4"
        if current_file != str(final_output):
            import shutil
            shutil.move(current_file, final_output)
        
        # Cleanup temp files
        for tf in temp_files:
            try:
                os.unlink(tf)
            except:
                pass
        
        print(f"  Done: {final_output}")
        return str(final_output)

def load_config_from_yaml() -> ProcessingConfig:
    """Load processing config from pipeline.yaml."""
    with open("H:/rustos/documentation/tutorials/config/pipeline.yaml") as f:
        config = yaml.safe_load(f)
    
    ffmpeg_config = config["recording"]["ffmpeg"]["post_process"]
    assets = config["assets"]
    
    return ProcessingConfig(
        convert_to_mp4=ffmpeg_config.get("convert_to_mp4", True),
        normalize_audio=ffmpeg_config.get("normalize_audio", True),
        loudness_target=ffmpeg_config.get("loudness_target", "-16 LUFS"),
        remove_silence=ffmpeg_config.get("remove_silence", True),
        silence_threshold=ffmpeg_config.get("silence_threshold", "-40dB"),
        silence_duration=ffmpeg_config.get("silence_duration", "0.5s"),
        add_intro_outro=ffmpeg_config.get("add_intro_outro", True),
        intro_path=ffmpeg_config.get("intro_path", assets["intro_video"]),
        outro_path=ffmpeg_config.get("outro_path", assets["outro_video"]),
        output_dir="H:/rustos/documentation/tutorials/output/processed"
    )

def main():
    parser = argparse.ArgumentParser(description="FFmpeg post-processing for RustOS tutorials")
    parser.add_argument("input", help="Input video file")
    parser.add_argument("--chapters", help="JSON file with chapter markers")
    parser.add_argument("--output-dir", help="Output directory")
    parser.add_argument("--no-normalize", action="store_true", help="Skip audio normalization")
    parser.add_argument("--no-silence", action="store_true", help="Skip silence removal")
    parser.add_argument("--no-intro-outro", action="store_true", help="Skip intro/outro")
    parser.add_argument("--thumbnail", action="store_true", help="Generate thumbnail")
    args = parser.parse_args()
    
    config = load_config_from_yaml()
    
    if args.output_dir:
        config.output_dir = args.output_dir
    if args.no_normalize:
        config.normalize_audio = False
    if args.no_silence:
        config.remove_silence = False
    if args.no_intro_outro:
        config.add_intro_outro = False
    
    chapters = []
    if args.chapters:
        with open(args.chapters) as f:
            chapters = json.load(f)
    
    processor = FFmpegProcessor(config)
    output = processor.process(args.input, chapters)
    
    if args.thumbnail:
        thumb_path = Path(output).with_suffix(".jpg")
        processor.generate_thumbnail(output, str(thumb_path))
        print(f"Thumbnail: {thumb_path}")
    
    print(f"\nFinal output: {output}")

if __name__ == "__main__":
    main()