#!/usr/bin/env python3
"""
TTS Narration Generator for RustOS Tutorials
=============================================
Generates narration audio from scripts using Edge TTS, Azure, or ElevenLabs.
Supports multi-language, voice mapping, and script chunking.
"""

import asyncio
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import List, Dict, Any, Optional
from dataclasses import dataclass
from enum import Enum
import yaml

class TTSProvider(Enum):
    EDGE = "edge-tts"
    AZURE = "azure"
    ELEVENLABS = "elevenlabs"
    GOOGLE = "google"

@dataclass
class VoiceConfig:
    provider: TTSProvider
    voice_id: str
    language: str
    rate: str = "+0%"
    pitch: str = "+0Hz"
    volume: str = "+0dB"
    output_format: str = "wav"
    sample_rate: int = 48000

@dataclass
class NarrationSegment:
    id: str
    text: str
    voice_config: VoiceConfig
    start_time: float = 0.0
    duration: float = 0.0
    audio_path: str = ""
    metadata: Dict = None

class TTSGenerator:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.voices = self._load_voice_mapping()
    
    def _load_config(self, config_path: str) -> Dict:
        """Load pipeline configuration."""
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        with open(config_path) as f:
            return yaml.safe_load(f)
    
    def _load_voice_mapping(self) -> Dict[str, VoiceConfig]:
        """Load voice mapping from config."""
        narration = self.config["narration"]
        tts_config = narration["tts"]
        
        voices = {}
        for lang, voice_id in tts_config["voice_mapping"].items():
            voices[lang] = VoiceConfig(
                provider=TTSProvider(tts_config["primary_provider"]),
                voice_id=voice_id,
                language=lang,
                rate=tts_config["rate"],
                pitch=tts_config["pitch"],
                volume=tts_config["volume"],
                output_format=tts_config["output_format"],
                sample_rate=tts_config["sample_rate"]
            )
        return voices
    
    def parse_script(self, script_path: str) -> List[NarrationSegment]:
        """Parse script file and extract narration segments."""
        with open(script_path) as f:
            content = f.read()
        
        # Try to parse as YAML/JSON first
        try:
            if script_path.endswith(('.yaml', '.yml')):
                script_data = yaml.safe_load(content)
            else:
                script_data = json.loads(content)
            
            return self._parse_structured_script(script_data)
        except:
            # Parse as markdown with narration markers
            return self._parse_markdown_script(content)
    
    def _parse_structured_script(self, script_data: Dict) -> List[NarrationSegment]:
        """Parse structured script (YAML/JSON)."""
        segments = []
        language = script_data.get("metadata", {}).get("language", "en")
        voice_config = self.voices.get(language, self.voices["en"])
        
        segment_id = 0
        for chapter in script_data.get("structure", []):
            for step in chapter.get("steps", []):
                narration = step.get("narration", "")
                if narration:
                    segment = NarrationSegment(
                        id=f"seg_{segment_id:04d}",
                        text=narration.strip(),
                        voice_config=voice_config,
                        metadata={
                            "chapter": chapter.get("id", ""),
                            "step": step.get("step", 0),
                            "action": step.get("action", "")
                        }
                    )
                    segments.append(segment)
                    segment_id += 1
        
        return segments
    
    def _parse_markdown_script(self, content: str) -> List[NarrationSegment]:
        """Parse markdown script with [NARRATION] markers."""
        segments = []
        language = "en"  # Default
        voice_config = self.voices.get(language, self.voices["en"])
        
        # Find narration blocks: [NARRATION]text[/NARRATION] or > **Narration:** text
        patterns = [
            r'\[NARRATION\](.*?)\[/NARRATION\]',
            r'> \*\*Narration:\*\* (.*?)(?:\n|$)',
            r'<!-- NARRATION: (.*?) -->'
        ]
        
        segment_id = 0
        for pattern in patterns:
            matches = re.findall(pattern, content, re.DOTALL | re.IGNORECASE)
            for match in matches:
                text = match.strip()
                if text and len(text) > 10:  # Skip very short segments
                    segment = NarrationSegment(
                        id=f"seg_{segment_id:04d}",
                        text=text,
                        voice_config=voice_config,
                        metadata={"source": "markdown"}
                    )
                    segments.append(segment)
                    segment_id += 1
        
        return segments
    
    async def generate_edge_tts(self, segment: NarrationSegment, output_path: str) -> bool:
        """Generate TTS using edge-tts."""
        vc = segment.voice_config
        cmd = [
            "edge-tts",
            "--voice", vc.voice_id,
            "--text", segment.text,
            "--rate", vc.rate,
            "--pitch", vc.pitch,
            "--volume", vc.volume,
            "--write-media", output_path
        ]
        
        proc = await asyncio.create_subprocess_exec(
            *cmd,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE
        )
        stdout, stderr = await proc.communicate()
        
        if proc.returncode != 0:
            print(f"Edge TTS error: {stderr.decode()}")
            return False
        
        # Convert to WAV if needed
        if not output_path.endswith(".wav"):
            await self._convert_audio(output_path, output_path.replace(".mp3", ".wav"))
        
        return True
    
    async def generate_azure_tts(self, segment: NarrationSegment, output_path: str) -> bool:
        """Generate TTS using Azure Cognitive Services."""
        # Requires azure-cognitiveservices-speech package
        try:
            import azure.cognitiveservices.speech as speechsdk
        except ImportError:
            print("Azure Speech SDK not installed")
            return False
        
        vc = segment.voice_config
        speech_key = os.getenv("AZURE_SPEECH_KEY")
        speech_region = os.getenv("AZURE_SPEECH_REGION")
        
        if not speech_key or not speech_region:
            print("Azure credentials not set")
            return False
        
        speech_config = speechsdk.SpeechConfig(subscription=speech_key, region=speech_region)
        speech_config.speech_synthesis_voice_name = vc.voice_id
        speech_config.set_speech_synthesis_output_format(
            speechsdk.SpeechSynthesisOutputFormat.Riff24Khz16BitMonoPcm
        )
        
        # SSML for prosody control
        ssml = f"""
        <speak version="1.0" xmlns="http://www.w3.org/2001/10/synthesis" xml:lang="{vc.language}">
            <voice name="{vc.voice_id}">
                <prosody rate="{vc.rate}" pitch="{vc.pitch}" volume="{vc.volume}">
                    {segment.text}
                </prosody>
            </voice>
        </speak>
        """
        
        synthesizer = speechsdk.SpeechSynthesizer(speech_config=speech_config, audio_config=None)
        result = synthesizer.speak_ssml_async(ssml).get()
        
        if result.reason == speechsdk.ResultReason.SynthesizingAudioCompleted:
            with open(output_path, "wb") as f:
                f.write(result.audio_data)
            return True
        else:
            print(f"Azure TTS error: {result.cancellation_details.error_details}")
            return False
    
    async def generate_elevenlabs_tts(self, segment: NarrationSegment, output_path: str) -> bool:
        """Generate TTS using ElevenLabs API."""
        import aiohttp
        
        api_key = os.getenv("ELEVENLABS_API_KEY")
        if not api_key:
            print("ElevenLabs API key not set")
            return False
        
        vc = segment.voice_config
        url = f"https://api.elevenlabs.io/v1/text-to-speech/{vc.voice_id}"
        
        headers = {
            "Accept": "audio/mpeg",
            "Content-Type": "application/json",
            "xi-api-key": api_key
        }
        
        data = {
            "text": segment.text,
            "model_id": "eleven_monolingual_v1",
            "voice_settings": {
                "stability": 0.5,
                "similarity_boost": 0.75,
                "style": 0.0,
                "use_speaker_boost": True
            }
        }
        
        async with aiohttp.ClientSession() as session:
            async with session.post(url, json=data, headers=headers) as resp:
                if resp.status == 200:
                    with open(output_path, "wb") as f:
                        f.write(await resp.read())
                    return True
                else:
                    print(f"ElevenLabs error: {await resp.text()}")
                    return False
    
    async def generate_segment(self, segment: NarrationSegment, output_dir: Path) -> bool:
        """Generate audio for a single segment using configured provider."""
        output_path = output_dir / f"{segment.id}.wav"
        vc = segment.voice_config
        
        if vc.provider == TTSProvider.EDGE:
            return await self.generate_edge_tts(segment, str(output_path))
        elif vc.provider == TTSProvider.AZURE:
            return await self.generate_azure_tts(segment, str(output_path))
        elif vc.provider == TTSProvider.ELEVENLABS:
            return await self.generate_elevenlabs_tts(segment, str(output_path))
        else:
            print(f"Unsupported provider: {vc.provider}")
            return False
    
    async def _convert_audio(self, input_path: str, output_path: str) -> bool:
        """Convert audio format using ffmpeg."""
        cmd = ["ffmpeg", "-y", "-i", input_path, "-ar", "48000", "-ac", "1", output_path]
        proc = await asyncio.create_subprocess_exec(*cmd)
        await proc.communicate()
        return proc.returncode == 0
    
    async def generate_all(self, script_path: str, output_dir: str, language: str = "en") -> List[NarrationSegment]:
        """Generate narration for all segments in a script."""
        output_dir = Path(output_dir)
        output_dir.mkdir(parents=True, exist_ok=True)
        
        segments = self.parse_script(script_path)
        
        # Override language if specified
        if language in self.voices:
            for seg in segments:
                seg.voice_config = self.voices[language]
        
        print(f"Generating {len(segments)} narration segments for {language}...")
        
        # Process in batches to avoid rate limits
        batch_size = 5
        for i in range(0, len(segments), batch_size):
            batch = segments[i:i+batch_size]
            tasks = [self.generate_segment(seg, output_dir) for seg in batch]
            results = await asyncio.gather(*tasks)
            
            for seg, success in zip(batch, results):
                if success:
                    seg.audio_path = str(output_dir / f"{seg.id}.wav")
                    print(f"  ✓ {seg.id}")
                else:
                    print(f"  ✗ {seg.id}")
        
        # Save manifest
        manifest = {
            "language": language,
            "segments": [
                {
                    "id": s.id,
                    "text": s.text,
                    "audio_path": s.audio_path,
                    "start_time": s.start_time,
                    "duration": s.duration,
                    "metadata": s.metadata
                }
                for s in segments
            ]
        }
        
        with open(output_dir / "manifest.json", "w") as f:
            json.dump(manifest, f, indent=2)
        
        return segments

def create_narration_script_template(output_path: str):
    """Create a narration script template."""
    template = {
        "tutorial_id": "01-installation",
        "language": "en",
        "segments": [
            {
                "id": "intro_hook",
                "text": "Welcome to the RustOS installation walkthrough! In this tutorial, you'll learn how to download, verify, and install RustOS on your computer.",
                "visual_cue": "Show RustOS logo and website"
            },
            {
                "id": "prerequisites",
                "text": "Before we begin, you'll need a computer with at least 4GB RAM, 20GB free disk space, and a USB drive with at least 4GB capacity.",
                "visual_cue": "Show system requirements on screen"
            },
            {
                "id": "download_step",
                "text": "First, head over to rustos.dev/downloads to grab the latest stable ISO. Choose the version matching your architecture - for most PCs, that's x86_64.",
                "visual_cue": "Browser navigation to downloads page"
            }
        ]
    }
    
    with open(output_path, "w") as f:
        json.dump(template, f, indent=2)
    
    print(f"Template created at {output_path}")

async def main():
    import argparse
    parser = argparse.ArgumentParser(description="Generate TTS narration for tutorials")
    parser.add_argument("script", help="Script file (YAML, JSON, or Markdown)")
    parser.add_argument("-o", "--output", default="output/narration", help="Output directory")
    parser.add_argument("-l", "--language", default="en", help="Language code")
    parser.add_argument("--create-template", help="Create narration script template")
    args = parser.parse_args()
    
    if args.create_template:
        create_narration_script_template(args.create_template)
        return
    
    generator = TTSGenerator()
    segments = await generator.generate_all(args.script, args.output, args.language)
    
    successful = sum(1 for s in segments if s.audio_path)
    print(f"\nGenerated {successful}/{len(segments)} segments successfully")

if __name__ == "__main__":
    asyncio.run(main())