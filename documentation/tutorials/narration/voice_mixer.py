#!/usr/bin/env python3
"""
Voice Mixing Pipeline for RustOS Tutorials
===========================================
Mixes TTS narration with human voice recordings, applies audio processing,
and aligns tracks using forced alignment.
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
class MixConfig:
    normalize: bool = True
    target_loudness: str = "-16 LUFS"
    true_peak: str = "-1.5 dBTP"
    compression_enabled: bool = True
    compression_threshold: str = "-18dB"
    compression_ratio: str = "3:1"
    compression_attack: str = "10ms"
    compression_release: str = "100ms"
    noise_gate_enabled: bool = True
    noise_gate_threshold: str = "-50dB"
    eq_enabled: bool = True
    eq_high_pass: str = "80Hz"
    eq_presence_boost: str = "3kHz +2dB"
    mix_ratio: float = 0.7  # Human voice ratio
    alignment_tool: str = "aeneas"

class VoiceMixer:
    def __init__(self, config: MixConfig = None):
        self.config = config or MixConfig()
        self.ffmpeg = self._find_ffmpeg()
    
    def _find_ffmpeg(self) -> str:
        for cmd in ["ffmpeg", "ffmpeg.exe"]:
            if subprocess.run(["where" if sys.platform == "win32" else "which", cmd], 
                            capture_output=True).returncode == 0:
                return cmd
        raise FileNotFoundError("ffmpeg not found")
    
    def analyze_audio(self, audio_path: str) -> Dict[str, Any]:
        """Analyze audio properties using ffprobe."""
        cmd = [
            "ffprobe", "-v", "quiet",
            "-show_entries", "stream=sample_rate,channels,duration,bit_rate",
            "-show_entries", "format=duration,bit_rate",
            "-of", "json",
            audio_path
        ]
        result = subprocess.run(cmd, capture_output=True, text=True)
        return json.loads(result.stdout)
    
    def measure_loudness(self, audio_path: str) -> Dict[str, float]:
        """Measure loudness using EBU R128."""
        cmd = [
            self.ffmpeg, "-v", "error",
            "-i", audio_path,
            "-af", "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json",
            "-f", "null", "-"
        ]
        result = subprocess.run(cmd, capture_output=True, text=True)
        
        for line in result.stderr.strip().split('\n'):
            if line.startswith('{'):
                return json.loads(line)
        return {}
    
    def align_tracks(self, human_audio: str, tts_audio: str, 
                    transcript: str, output_dir: Path) -> Dict[str, Any]:
        """Align human and TTS tracks using aeneas or forced alignment."""
        if self.config.alignment_tool == "aeneas":
            return self._align_aeneas(human_audio, tts_audio, transcript, output_dir)
        else:
            return self._align_simple(human_audio, tts_audio, output_dir)
    
    def _align_aeneas(self, human_audio: str, tts_audio: str, 
                     transcript: str, output_dir: Path) -> Dict[str, Any]:
        """Use aeneas for forced alignment."""
        try:
            import aeneas.executetask
            from aeneas.task import Task
            from aeneas.textfile import TextFile
        except ImportError:
            print("aeneas not installed, falling back to simple alignment")
            return self._align_simple(human_audio, tts_audio, output_dir)
        
        # Create text file for alignment
        text_file = output_dir / "transcript.txt"
        text_file.write_text(transcript)
        
        # Configure aeneas task
        config_string = "task_language=eng|os_task_file_format=json|is_text_type=plain"
        task = Task(config_string=config_string)
        task.text_file_path_absolute = str(text_file)
        task.audio_file_path_absolute = human_audio
        task.sync_map_file_path_absolute = str(output_dir / "sync_map.json")
        
        aeneas.executetask.execute_task(task)
        task.output_sync_map_file()
        
        # Load sync map
        with open(output_dir / "sync_map.json") as f:
            sync_map = json.load(f)
        
        return {
            "sync_map": sync_map,
            "fragments": sync_map.get("fragments", [])
        }
    
    def _align_simple(self, human_audio: str, tts_audio: str, output_dir: Path) -> Dict[str, Any]:
        """Simple alignment based on duration matching."""
        human_info = self.analyze_audio(human_audio)
        tts_info = self.analyze_audio(tts_audio)
        
        human_dur = float(human_info["format"]["duration"])
        tts_dur = float(tts_info["format"]["duration"])
        
        # Calculate stretch ratio
        stretch_ratio = human_dur / tts_dur
        
        return {
            "stretch_ratio": stretch_ratio,
            "human_duration": human_dur,
            "tts_duration": tts_dur
        }
    
    def mix_tracks(self, human_audio: str, tts_audio: str, 
                  output_path: str, alignment: Dict = None) -> bool:
        """Mix human and TTS audio tracks."""
        # Build filter complex
        filters = []
        
        # Apply alignment if available
        if alignment and "stretch_ratio" in alignment:
            stretch = alignment["stretch_ratio"]
            if abs(stretch - 1.0) > 0.05:
                filters.append(f"[1:a]atempo={1/stretch:.4f}[tts_aligned]")
                tts_input = "[tts_aligned]"
            else:
                tts_input = "[1:a]"
        else:
            tts_input = "[1:a]"
        
        # Mix with ratio
        human_gain = self.config.mix_ratio
        tts_gain = 1.0 - self.config.mix_ratio
        
        filters.append(f"[0:a]volume={human_gain}[human_adj]")
        filters.append(f"{tts_input}volume={tts_gain}[tts_adj]")
        filters.append(f"[human_adj][tts_adj]amix=inputs=2:duration=first:dropout_transition=0[mixed]")
        
        # Audio processing chain
        mixed = "[mixed]"
        
        if self.config.noise_gate_enabled:
            filters.append(f"{mixed}agate=threshold={self.config.noise_gate_threshold}:range=-60[mixed_ng]")
            mixed = "[mixed_ng]"
        
        if self.config.compression_enabled:
            filters.append(f"{mixed}acompressor=threshold={self.config.compression_threshold}:"
                          f"ratio={self.config.compression_ratio}:attack={self.config.compression_attack}:"
                          f"release={self.config.compression_release}[mixed_comp]")
            mixed = "[mixed_comp]"
        
        if self.config.eq_enabled:
            eq_filters = []
            if self.config.eq_high_pass:
                eq_filters.append(f"highpass=f={self.config.eq_high_pass.replace('Hz','')}")
            if self.config.eq_presence_boost:
                # Parse "3kHz +2dB" format
                parts = self.config.eq_presence_boost.split()
                if len(parts) == 2:
                    freq = parts[0].replace('kHz', '000').replace('Hz', '')
                    gain = parts[1]
                    eq_filters.append(f"equalizer=f={freq}:width_type=q:width=1:g={gain}")
            if eq_filters:
                filters.append(f"{mixed}{','.join(eq_filters)}[mixed_eq]")
                mixed = "[mixed_eq]"
        
        if self.config.normalize:
            filters.append(f"{mixed}loudnorm=I={self.config.target_loudness.split()[0]}:"
                          f"TP={self.config.true_peak.split()[0]}:LRA=11:print_format=summary[final]")
            mixed = "[final]"
        
        filter_complex = ";".join(filters)
        
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", human_audio,
            "-i", tts_audio,
            "-filter_complex", filter_complex,
            "-map", mixed,
            "-ar", "48000",
            "-ac", "2",
            "-c:a", "pcm_s24le",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        if result.returncode != 0:
            print(f"Mix error: {result.stderr.decode()}")
            return False
        return True
    
    def process_segments(self, manifest_path: str, human_dir: str, 
                        output_dir: str) -> List[Dict]:
        """Process all segments from manifest."""
        with open(manifest_path) as f:
            manifest = json.load(f)
        
        human_dir = Path(human_dir)
        output_dir = Path(output_dir)
        output_dir.mkdir(parents=True, exist_ok=True)
        
        results = []
        
        for segment in manifest["segments"]:
            seg_id = segment["id"]
            tts_path = segment.get("audio_path", "")
            human_path = human_dir / f"{seg_id}.wav"
            
            if not os.path.exists(tts_path):
                print(f"TTS missing for {seg_id}")
                continue
            
            if os.path.exists(human_path):
                # Mix human + TTS
                output_path = output_dir / f"{seg_id}_mixed.wav"
                alignment = None
                
                if self.config.alignment_tool == "aeneas":
                    alignment = self.align_tracks(
                        str(human_path), tts_path, 
                        segment["text"], output_dir
                    )
                
                if self.mix_tracks(str(human_path), tts_path, str(output_path), alignment):
                    segment["mixed_path"] = str(output_path)
                    segment["has_human"] = True
                    print(f"  ✓ Mixed: {seg_id}")
                else:
                    segment["mixed_path"] = tts_path
                    segment["has_human"] = False
                    print(f"  ⚠ Mix failed, using TTS only: {seg_id}")
            else:
                # Only TTS available
                segment["mixed_path"] = tts_path
                segment["has_human"] = False
                print(f"  ℹ TTS only: {seg_id}")
            
            results.append(segment)
        
        # Save updated manifest
        manifest["segments"] = results
        with open(output_dir / "manifest.json", "w") as f:
            json.dump(manifest, f, indent=2)
        
        return results
    
    def concatenate_final(self, manifest_path: str, output_path: str) -> bool:
        """Concatenate all mixed segments into final narration track."""
        with open(manifest_path) as f:
            manifest = json.load(f)
        
        # Create concat file in order
        concat_file = Path(output_path).with_suffix(".txt")
        with open(concat_file, "w") as f:
            for segment in manifest["segments"]:
                mixed_path = segment.get("mixed_path", segment.get("audio_path", ""))
                if mixed_path and os.path.exists(mixed_path):
                    f.write(f"file '{os.path.abspath(mixed_path)}'\n")
        
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-f", "concat", "-safe", "0",
            "-i", str(concat_file),
            "-c:a", "pcm_s24le",
            "-ar", "48000",
            "-ac", "2",
            output_path
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        concat_file.unlink(missing_ok=True)
        
        if result.returncode != 0:
            print(f"Concatenation error: {result.stderr.decode()}")
            return False
        
        # Final loudness normalization
        final_normalized = Path(output_path).with_stem(Path(output_path).stem + "_normalized")
        cmd = [
            self.ffmpeg, "-y", "-v", "error",
            "-i", output_path,
            "-af", f"loudnorm=I={self.config.target_loudness.split()[0]}:"
                   f"TP={self.config.true_peak.split()[0]}:LRA=11:print_format=summary",
            "-c:a", "pcm_s24le",
            str(final_normalized)
        ]
        
        result = subprocess.run(cmd, capture_output=True)
        if result.returncode == 0:
            os.replace(final_normalized, output_path)
        
        return True

def create_recording_guide(output_path: str):
    """Create a recording guide for human narrators."""
    guide = {
        "instructions": [
            "Record in a quiet room with minimal echo",
            "Use a good quality microphone (cardioid pattern recommended)",
            "Maintain consistent distance from microphone (6-12 inches)",
            "Speak naturally at a moderate pace (~150 words/minute)",
            "Leave 1 second of silence before and after each segment",
            "Record each segment as a separate file named by segment ID",
            "Use 48kHz, 24-bit WAV format",
            "Do a test recording first to check levels"
        ],
        "setup": {
            "sample_rate": 48000,
            "bit_depth": 24,
            "channels": 1,
            "format": "WAV",
            "recommended_mics": [
                "Audio-Technica AT2020",
                "Rode NT1-A",
                "Shure SM7B",
                "Blue Yeti (cardioid mode)"
            ],
            "software": [
                "Audacity (free)",
                "Reaper (trial/paid)",
                "OBS Studio (for simultaneous video/audio)",
                "Voice Recorder (Windows) / QuickTime (Mac)"
            ]
        },
        "naming_convention": "seg_XXXX.wav (matching manifest segment IDs)",
        "delivery": "Upload to shared folder or provide via pull request"
    }
    
    with open(output_path, "w") as f:
        json.dump(guide, f, indent=2)
    
    print(f"Recording guide created at {output_path}")

def main():
    import argparse
    parser = argparse.ArgumentParser(description="Mix human and TTS narration")
    parser.add_argument("--manifest", required=True, help="TTS manifest JSON")
    parser.add_argument("--human-dir", required=True, help="Directory with human recordings")
    parser.add_argument("--output-dir", required=True, help="Output directory for mixed audio")
    parser.add_argument("--final-output", help="Final concatenated narration file")
    parser.add_argument("--create-guide", help="Create recording guide")
    parser.add_argument("--mix-ratio", type=float, default=0.7, help="Human voice ratio (0-1)")
    args = parser.parse_args()
    
    if args.create_guide:
        create_recording_guide(args.create_guide)
        return
    
    config = MixConfig(mix_ratio=args.mix_ratio)
    mixer = VoiceMixer(config)
    
    results = mixer.process_segments(args.manifest, args.human_dir, args.output_dir)
    
    if args.final_output:
        manifest_path = Path(args.output_dir) / "manifest.json"
        if mixer.concatenate_final(str(manifest_path), args.final_output):
            print(f"\nFinal narration: {args.final_output}")
        else:
            print("Final concatenation failed")

if __name__ == "__main__":
    main()