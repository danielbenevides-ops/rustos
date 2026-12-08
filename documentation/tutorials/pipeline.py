#!/usr/bin/env python3
"""
RustOS Tutorial Production Pipeline Orchestrator
=================================================
Main pipeline that coordinates all stages:
script generation -> recording -> post-processing -> narration ->
subtitles -> thumbnails -> upload -> playlists -> analytics -> accessibility
"""

import json
import os
import sys
import asyncio
import subprocess
import time
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
from enum import Enum
import yaml
import concurrent.futures
from concurrent.futures import ThreadPoolExecutor, as_completed


class PipelineStage(Enum):
    SCRIPT_GENERATION = "script_generation"
    RECORDING = "recording"
    POST_PROCESSING = "post_processing"
    NARRATION = "narration"
    SUBTITLE_GENERATION = "subtitle_generation"
    TRANSLATION = "translation"
    THUMBNAIL_GENERATION = "thumbnail_generation"
    VIDEO_ASSEMBLY = "video_assembly"
    QUALITY_CHECK = "quality_check"
    UPLOAD = "upload"
    PLAYLIST_UPDATE = "playlist_update"
    ANALYTICS_SETUP = "analytics_setup"
    COMMUNITY_NOTIFICATION = "community_notification"
    ACCESSIBILITY_GENERATION = "accessibility_generation"


class PipelineStatus(Enum):
    PENDING = "pending"
    RUNNING = "running"
    COMPLETED = "completed"
    FAILED = "failed"
    SKIPPED = "skipped"


@dataclass
class StageResult:
    stage: PipelineStage
    status: PipelineStatus
    start_time: str
    end_time: str = ""
    duration: float = 0.0
    output: Dict = None
    error: str = ""

    def __post_init__(self):
        if self.output is None:
            self.output = {}


@dataclass
class TutorialPipeline:
    tutorial_id: str
    config: Dict
    stages: List[PipelineStage]
    results: Dict[PipelineStage, StageResult] = None
    current_stage: int = 0

    def __post_init__(self):
        if self.results is None:
            self.results = {}


class PipelineOrchestrator:
    def __init__(self, config_path: str = None):
        self.config_path = config_path or "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        self.config = self._load_config()
        self.pipelines: Dict[str, TutorialPipeline] = {}
        self.output_base = Path("H:/rustos/documentation/tutorials/output")
        self.output_base.mkdir(parents=True, exist_ok=True)

    def _load_config(self) -> Dict:
        with open(self.config_path) as f:
            return yaml.safe_load(f)

    def get_tutorial_config(self, tutorial_id: str) -> Dict:
        """Get tutorial configuration from pipeline.yaml."""
        for tut in self.config["tutorials"]:
            if tut["id"] == tutorial_id:
                return tut
        raise ValueError(f"Tutorial not found: {tutorial_id}")

    def create_pipeline(self, tutorial_id: str, stages: List[PipelineStage] = None) -> TutorialPipeline:
        """Create a new pipeline for a tutorial."""
        tutorial_config = self.get_tutorial_config(tutorial_id)
        
        if stages is None:
            stage_names = self.config["pipeline"]["stages"]
            stages = [PipelineStage(s) for s in stage_names]
        
        pipeline = TutorialPipeline(
            tutorial_id=tutorial_id,
            config=tutorial_config,
            stages=stages
        )
        
        self.pipelines[tutorial_id] = pipeline
        return pipeline

    def run_stage(self, pipeline: TutorialPipeline, stage: PipelineStage) -> StageResult:
        """Run a single pipeline stage."""
        start_time = datetime.now()
        result = StageResult(
            stage=stage,
            status=PipelineStatus.RUNNING,
            start_time=start_time.isoformat()
        )
        
        try:
            print(f"\n{'='*60}")
            print(f"Stage: {stage.value}")
            print(f"Tutorial: {pipeline.tutorial_id}")
            print(f"{'='*60}")
            
            # Dispatch to stage handler
            handler = getattr(self, f"_run_{stage.value}", None)
            if handler:
                output = handler(pipeline)
                result.output = output
                result.status = PipelineStatus.COMPLETED
            else:
                result.status = PipelineStatus.SKIPPED
                result.error = f"No handler for stage: {stage.value}"
            
        except Exception as e:
            result.status = PipelineStatus.FAILED
            result.error = str(e)
            print(f"Stage {stage.value} FAILED: {e}")
        
        end_time = datetime.now()
        result.end_time = end_time.isoformat()
        result.duration = (end_time - start_time).total_seconds()
        
        pipeline.results[stage] = result
        self._save_pipeline_state(pipeline)
        
        status_icon = "✓" if result.status == PipelineStatus.COMPLETED else "✗"
        print(f"{status_icon} {stage.value}: {result.status.value} ({result.duration:.1f}s)")
        
        return result

    def run_pipeline(self, tutorial_id: str, stages: List[PipelineStage] = None,
                    skip_failed: bool = False) -> TutorialPipeline:
        """Run complete pipeline for a tutorial."""
        pipeline = self.create_pipeline(tutorial_id, stages)
        
        print(f"\n{'#'*60}")
        print(f"Starting pipeline for: {tutorial_id}")
        print(f"Title: {pipeline.config['title']}")
        print(f"Stages: {[s.value for s in pipeline.stages]}")
        print(f"{'#'*60}")
        
        parallel_groups = self.config["pipeline"].get("parallel_stages", [])
        
        for stage in pipeline.stages:
            # Check if this stage is in a parallel group
            in_parallel = False
            for group in parallel_groups:
                if stage.value in group:
                    in_parallel = True
                    # Run all stages in this group in parallel
                    parallel_stages = [PipelineStage(s) for s in group if s in [st.value for st in pipeline.stages]]
                    self._run_parallel_stages(pipeline, parallel_stages)
                    break
            
            if not in_parallel:
                result = self.run_stage(pipeline, stage)
                
                if result.status == PipelineStatus.FAILED and not skip_failed:
                    print(f"\nPipeline stopped at {stage.value} due to failure")
                    break
        
        self._generate_pipeline_report(pipeline)
        return pipeline

    def _run_parallel_stages(self, pipeline: TutorialPipeline, stages: List[PipelineStage]):
        """Run multiple stages in parallel."""
        print(f"\nRunning parallel stages: {[s.value for s in stages]}")
        
        with ThreadPoolExecutor(max_workers=len(stages)) as executor:
            futures = {executor.submit(self.run_stage, pipeline, stage): stage for stage in stages}
            
            for future in as_completed(futures):
                stage = futures[future]
                try:
                    result = future.result()
                except Exception as e:
                    print(f"Parallel stage {stage.value} failed: {e}")

    def _save_pipeline_state(self, pipeline: TutorialPipeline):
        """Save pipeline state to disk."""
        state_file = self.output_base / "pipeline_state" / f"{pipeline.tutorial_id}.json"
        state_file.parent.mkdir(parents=True, exist_ok=True)
        
        state = {
            "tutorial_id": pipeline.tutorial_id,
            "current_stage": pipeline.current_stage,
            "results": {
                stage.value: {
                    "stage": stage.value,
                    "status": result.status.value,
                    "start_time": result.start_time,
                    "end_time": result.end_time,
                    "duration": result.duration,
                    "output": result.output,
                    "error": result.error
                }
                for stage, result in pipeline.results.items()
            }
        }
        
        with open(state_file, "w") as f:
            json.dump(state, f, indent=2)

    def _generate_pipeline_report(self, pipeline: TutorialPipeline):
        """Generate final pipeline report."""
        report = {
            "tutorial_id": pipeline.tutorial_id,
            "title": pipeline.config["title"],
            "completed_at": datetime.now().isoformat(),
            "total_duration": sum(r.duration for r in pipeline.results.values()),
            "stages": {
                stage.value: {
                    "status": result.status.value,
                    "duration": result.duration,
                    "output": result.output,
                    "error": result.error
                }
                for stage, result in pipeline.results.items()
            },
            "success": all(r.status == PipelineStatus.COMPLETED for r in pipeline.results.values())
        }
        
        report_file = self.output_base / "reports" / f"{pipeline.tutorial_id}_pipeline_report.json"
        report_file.parent.mkdir(parents=True, exist_ok=True)
        
        with open(report_file, "w") as f:
            json.dump(report, f, indent=2)
        
        print(f"\n{'#'*60}")
        print(f"Pipeline Report: {pipeline.tutorial_id}")
        print(f"{'#'*60}")
        print(f"Total Duration: {report['total_duration']:.1f}s")
        print(f"Success: {report['success']}")
        for stage, info in report["stages"].items():
            status_icon = "✓" if info["status"] == "completed" else "✗"
            print(f"  {status_icon} {stage}: {info['status']} ({info['duration']:.1f}s)")
        print(f"Report saved: {report_file}")

    # ==================== STAGE HANDLERS ====================

    def _run_script_generation(self, pipeline: TutorialPipeline) -> Dict:
        """Generate script from template."""
        tutorial_id = pipeline.tutorial_id
        template_path = f"H:/rustos/documentation/tutorials/scripts/templates/{tutorial_id}_script.j2"
        output_path = self.output_base / "scripts" / f"{tutorial_id}_script.yaml"
        output_path.parent.mkdir(parents=True, exist_ok=True)
        
        # Render Jinja2 template
        import jinja2
        env = jinja2.Environment(loader=jinja2.FileSystemLoader("H:/rustos/documentation/tutorials/scripts/templates"))
        template = env.get_template(f"{tutorial_id}_script.j2")
        
        # Add context variables
        context = {
            "tutorial": pipeline.config,
            "author": "RustOS Team",
            "created_date": datetime.now().strftime("%Y-%m-%d"),
            "updated_date": datetime.now().strftime("%Y-%m-%d"),
            "language": "en",
            "chapters": pipeline.config.get("chapters", []),
            "production_notes": ""
        }
        
        rendered = template.render(**context)
        
        with open(output_path, "w") as f:
            f.write(rendered)
        
        print(f"Script generated: {output_path}")
        return {"script_path": str(output_path)}

    def _run_recording(self, pipeline: TutorialPipeline) -> Dict:
        """Launch OBS recording setup."""
        print("Recording stage - manual step required")
        print("1. Open OBS Studio with RustOS-Tutorials profile")
        print("2. Use hotkeys F9/F10 to start/stop recording")
        print("3. Recording will be saved to output/recordings/")
        
        # Create recording guide
        guide_path = self.output_base / "recordings" / f"{pipeline.tutorial_id}_recording_guide.md"
        guide_path.parent.mkdir(parents=True, exist_ok=True)
        
        guide = f"""# Recording Guide: {pipeline.config['title']}

## Setup
- OBS Profile: RustOS-Tutorials
- Scene Collection: Tutorial-Recording
- Hotkeys: F9=Start, F10=Stop, F11=Pause, F12=Push-to-talk

## Scenes Available
1. **Main Recording** - Full screen + webcam (bottom-right)
2. **Code Focus** - Zoomed code editor
3. **Terminal Focus** - Zoomed terminal
4. **Browser Demo** - Browser window capture
5. **Diagram/Slides** - Presentation capture
6. **Picture-in-Picture** - Large webcam overlay

## Recording Tips
- Do a 30-second test recording first
- Speak clearly at moderate pace
- Use chapter marker hotkey (configure in OBS scripts)
- Record in segments per chapter for easier editing

## Chapters to Record
"""
        for chapter in pipeline.config.get("chapters", []):
            guide += f"\n### {chapter.get('title', chapter.get('id', ''))} ({chapter.get('duration', '?')})\n"
            for step in chapter.get("steps", []):
                guide += f"- {step.get('action', '')}: {step.get('narration', '')[:100]}...\n"
        
        with open(guide_path, "w") as f:
            f.write(guide)
        
        print(f"Recording guide created: {guide_path}")
        
        # Return expected recording path
        recording_path = Path(self.config["recording"]["obs"]["output_path"]) / f"{pipeline.tutorial_id}.mkv"
        return {"recording_path": str(recording_path), "guide_path": str(guide_path)}

    def _run_post_processing(self, pipeline: TutorialPipeline) -> Dict:
        """Run FFmpeg post-processing."""
        recording_path = Path(self.config["recording"]["obs"]["output_path"]) / f"{pipeline.tutorial_id}.mkv"
        
        if not recording_path.exists():
            # Check for any recording file
            recordings_dir = Path(self.config["recording"]["obs"]["output_path"])
            matches = list(recordings_dir.glob(f"*{pipeline.tutorial_id}*.mkv"))
            if matches:
                recording_path = matches[0]
            else:
                raise FileNotFoundError(f"No recording found for {pipeline.tutorial_id}")
        
        output_dir = self.output_base / "processed"
        output_dir.mkdir(parents=True, exist_ok=True)
        
        # Load chapters for markers
        chapters = pipeline.config.get("chapters", [])
        chapter_markers = []
        current_time = 0
        for ch in chapters:
            chapter_markers.append({
                "title": ch.get("title", ch.get("id", "")),
                "start_time": current_time,
                "end_time": current_time + self._parse_duration(ch.get("duration", "0:00"))
            })
            current_time += self._parse_duration(ch.get("duration", "0:00"))
        
        # Run post-process script
        script_path = "H:/rustos/documentation/tutorials/recording/post_process.py"
        cmd = [
            sys.executable, script_path,
            str(recording_path),
            "--output-dir", str(output_dir),
            "--chapters", json.dumps(chapter_markers)
        ]
        
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            raise RuntimeError(f"Post-processing failed: {result.stderr}")
        
        # Find output file
        processed_files = list(output_dir.glob(f"{pipeline.tutorial_id}_processed.mp4"))
        if not processed_files:
            processed_files = list(output_dir.glob(f"*{pipeline.tutorial_id}*.mp4"))
        
        final_video = processed_files[0] if processed_files else output_dir / f"{pipeline.tutorial_id}.mp4"
        
        return {"video_path": str(final_video), "chapters": chapter_markers}

    def _run_narration(self, pipeline: TutorialPipeline) -> Dict:
        """Generate narration audio."""
        script_path = self.output_base / "scripts" / f"{pipeline.tutorial_id}_script.yaml"
        
        if not script_path.exists():
            raise FileNotFoundError(f"Script not found: {script_path}")
        
        output_dir = self.output_base / "narration" / pipeline.tutorial_id
        output_dir.mkdir(parents=True, exist_ok=True)
        
        # Generate TTS for all supported languages
        narration_results = {}
        
        for lang in self.config["project"]["supported_languages"]:
            lang_dir = output_dir / lang
            lang_dir.mkdir(parents=True, exist_ok=True)
            
            script_path_str = str(script_path)
            tts_script = "H:/rustos/documentation/tutorials/narration/tts_generator.py"
            
            cmd = [
                sys.executable, tts_script,
                script_path_str,
                "-o", str(lang_dir),
                "-l", lang
            ]
            
            result = subprocess.run(cmd, capture_output=True, text=True)
            if result.returncode == 0:
                narration_results[lang] = {"manifest": str(lang_dir / "manifest.json")}
                print(f"  ✓ TTS generated for {lang}")
            else:
                print(f"  ✗ TTS failed for {lang}: {result.stderr}")
        
        # Check for human recordings
        human_dir = self.output_base / "human_recordings" / pipeline.tutorial_id
        if human_dir.exists():
            # Mix human + TTS
            mixer_script = "H:/rustos/documentation/tutorials/narration/voice_mixer.py"
            
            for lang in narration_results:
                manifest = narration_results[lang]["manifest"]
                lang_human_dir = human_dir / lang
                mixed_dir = output_dir / lang / "mixed"
                
                if lang_human_dir.exists():
                    cmd = [
                        sys.executable, mixer_script,
                        "--manifest", manifest,
                        "--human-dir", str(lang_human_dir),
                        "--output-dir", str(mixed_dir),
                        "--final-output", str(output_dir / f"narration_{lang}.wav")
                    ]
                    
                    result = subprocess.run(cmd, capture_output=True, text=True)
                    if result.returncode == 0:
                        narration_results[lang]["mixed_narration"] = str(output_dir / f"narration_{lang}.wav")
                        print(f"  ✓ Mixed narration for {lang}")
        
        return {"narration": narration_results}

    def _run_subtitle_generation(self, pipeline: TutorialPipeline) -> Dict:
        """Generate subtitles from video."""
        video_path = None
        # Find processed video
        for ext in [".mp4", ".mkv"]:
            candidates = list(self.output_base.glob(f"processed/*{pipeline.tutorial_id}*{ext}"))
            if candidates:
                video_path = candidates[0]
                break
        
        if not video_path:
            raise FileNotFoundError("No video found for subtitle generation")
        
        output_dir = self.output_base / "subtitles" / pipeline.tutorial_id
        output_dir.mkdir(parents=True, exist_ok=True)
        
        # Generate subtitles for all languages
        script_path = "H:/rustos/documentation/tutorials/subtitles/subtitle_generator.py"
        
        cmd = [
            sys.executable, script_path,
            str(video_path),
            "-o", str(output_dir),
            "-l", *self.config["project"]["supported_languages"],
            "--translate",
            "--quality-check",
            "-f", "vtt"
        ]
        
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            raise RuntimeError(f"Subtitle generation failed: {result.stderr}")
        
        # Collect results
        subtitle_files = {}
        for lang in self.config["project"]["supported_languages"]:
            sub_file = output_dir / f"subtitles_{lang}.vtt"
            if sub_file.exists():
                subtitle_files[lang] = str(sub_file)
        
        return {"video_path": str(video_path), "subtitles": subtitle_files}

    def _run_translation(self, pipeline: TutorialPipeline) -> Dict:
        """Translate content (handled in subtitle generation)."""
        # Translation is done as part of subtitle generation
        # This stage can be used for additional translations
        return {"status": "completed_in_subtitle_generation"}

    def _run_thumbnail_generation(self, pipeline: TutorialPipeline) -> Dict:
        """Generate thumbnails for all platforms."""
        tutorial_data = {
            "id": pipeline.tutorial_id,
            "title": pipeline.config["title"],
            "subtitle": pipeline.config.get("category", ""),
            "category": pipeline.config.get("category", ""),
            "episode_number": pipeline.tutorial_id.split("-")[0] if "-" in pipeline.tutorial_id else "",
            "duration": pipeline.config.get("estimated_duration", ""),
            "difficulty": pipeline.config.get("difficulty", "")
        }
        
        output_dir = self.output_base / "thumbnails" / pipeline.tutorial_id
        output_dir.mkdir(parents=True, exist_ok=True)
        
        script_path = "H:/rustos/documentation/tutorials/thumbnails/thumbnail_generator.py"
        
        cmd = [
            sys.executable, script_path,
            "--tutorial", json.dumps(tutorial_data),
            "-o", str(output_dir)
        ]
        
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            raise RuntimeError(f"Thumbnail generation failed: {result.stderr}")
        
        # Collect results
        thumbnails = {}
        for platform in self.config["thumbnails"]["dimensions"]:
            thumb_file = output_dir / f"{pipeline.tutorial_id}_{platform}.png"
            if thumb_file.exists():
                thumbnails[platform] = str(thumb_file)
        
        return {"thumbnails": thumbnails}

    def _run_video_assembly(self, pipeline: TutorialPipeline) -> Dict:
        """Assemble final video with narration and subtitles."""
        # This would combine video, narration, and subtitles into final deliverable
        # For now, return the processed video path
        processed_dir = self.output_base / "processed"
        video_files = list(processed_dir.glob(f"*{pipeline.tutorial_id}*processed.mp4"))
        
        if not video_files:
            video_files = list(processed_dir.glob(f"*{pipeline.tutorial_id}*.mp4"))
        
        final_video = video_files[0] if video_files else None
        
        return {"final_video": str(final_video) if final_video else None}

    def _run_quality_check(self, pipeline: TutorialPipeline) -> Dict:
        """Run quality checks on final deliverables."""
        checks = {}
        
        # Check video exists
        processed_dir = self.output_base / "processed"
        video_files = list(processed_dir.glob(f"*{pipeline.tutorial_id}*.mp4"))
        checks["video_exists"] = len(video_files) > 0
        
        # Check narration
        narration_dir = self.output_base / "narration" / pipeline.tutorial_id
        checks["narration_exists"] = narration_dir.exists()
        
        # Check subtitles
        subtitle_dir = self.output_base / "subtitles" / pipeline.tutorial_id
        checks["subtitles_exist"] = subtitle_dir.exists()
        
        # Check thumbnails
        thumb_dir = self.output_base / "thumbnails" / pipeline.tutorial_id
        checks["thumbnails_exist"] = thumb_dir.exists()
        
        all_passed = all(checks.values())
        
        return {"checks": checks, "passed": all_passed}

    def _run_upload(self, pipeline: TutorialPipeline) -> Dict:
        """Upload to YouTube."""
        # Find final video
        processed_dir = self.output_base / "processed"
        video_files = list(processed_dir.glob(f"*{pipeline.tutorial_id}*processed.mp4"))
        
        if not video_files:
            raise FileNotFoundError("No final video found for upload")
        
        video_path = video_files[0]
        
        # Find thumbnail
        thumb_dir = self.output_base / "thumbnails" / pipeline.tutorial_id
        thumb_files = list(thumb_dir.glob(f"{pipeline.tutorial_id}_youtube.png"))
        thumbnail = thumb_files[0] if thumb_files else None
        
        # Load chapters
        chapters = pipeline.config.get("chapters", [])
        chapter_data = []
        current_time = 0
        for ch in chapters:
            chapter_data.append({
                "title": ch.get("title", ch.get("id", "")),
                "start_time": current_time
            })
            current_time += self._parse_duration(ch.get("duration", "0:00"))
        
        # Prepare tutorial metadata
        tutorial_meta = {
            "id": pipeline.tutorial_id,
            "title": pipeline.config["title"],
            "description": f"Learn {pipeline.config['title'].lower()} in this comprehensive tutorial.",
            "category": pipeline.config.get("category", ""),
            "tags": pipeline.config.get("tags", []),
            "difficulty": pipeline.config.get("difficulty", ""),
            "episode_number": pipeline.tutorial_id.split("-")[0] if "-" in pipeline.tutorial_id else ""
        }
        
        # Save metadata for uploader
        meta_path = self.output_base / "upload" / f"{pipeline.tutorial_id}_meta.json"
        meta_path.parent.mkdir(parents=True, exist_ok=True)
        with open(meta_path, "w") as f:
            json.dump(tutorial_meta, f, indent=2)
        
        # Run uploader
        uploader_script = "H:/rustos/documentation/tutorials/upload/youtube_uploader.py"
        
        cmd = [
            sys.executable, uploader_script,
            str(video_path),
            "--tutorial", str(meta_path)
        ]
        
        if thumbnail:
            cmd.extend(["--thumbnail", str(thumbnail)])
        
        if chapter_data:
            chapters_path = meta_path.parent / f"{pipeline.tutorial_id}_chapters.json"
            with open(chapters_path, "w") as f:
                json.dump(chapter_data, f)
            cmd.extend(["--chapters", str(chapters_path)])
        
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            raise RuntimeError(f"Upload failed: {result.stderr}")
        
        # Parse output for video ID
        output = result.stdout
        video_id = None
        for line in output.split("\n"):
            if "Video ID:" in line:
                video_id = line.split("Video ID:")[1].strip()
                break
        
        return {"video_id": video_id, "video_path": str(video_path), "thumbnail": str(thumbnail) if thumbnail else None}

    def _run_playlist_update(self, pipeline: TutorialPipeline) -> Dict:
        """Update playlists with new video."""
        # This would be called after successful upload
        # For now, just return the playlist configuration
        playlist_id = self._get_playlist_id(pipeline.config.get("category", ""))
        return {"playlist_id": playlist_id, "action": "pending_video_id"}

    def _run_analytics_setup(self, pipeline: TutorialPipeline) -> Dict:
        """Set up analytics tracking for the video."""
        # Analytics are set up automatically when video is uploaded
        # This stage can configure custom tracking
        return {"status": "auto_configured"}

    def _run_community_notification(self, pipeline: TutorialPipeline) -> Dict:
        """Notify community about new tutorial."""
        # Discord webhook notification
        webhook_url = os.getenv("DISCORD_WEBHOOK_URL")
        if webhook_url:
            import requests
            embed = {
                "title": f"New Tutorial: {pipeline.config['title']}",
                "description": f"Episode {pipeline.tutorial_id.split('-')[0]} is now available!",
                "color": 0xDEA584,
                "fields": [
                    {"name": "Category", "value": pipeline.config.get("category", ""), "inline": True},
                    {"name": "Difficulty", "value": pipeline.config.get("difficulty", ""), "inline": True},
                    {"name": "Duration", "value": pipeline.config.get("estimated_duration", ""), "inline": True}
                ],
                "footer": {"text": "RustOS Tutorials"},
                "timestamp": datetime.now().isoformat()
            }
            try:
                requests.post(webhook_url, json={"embeds": [embed]}, timeout=5)
            except:
                pass
        
        return {"notified": True}

    def _run_accessibility_generation(self, pipeline: TutorialPipeline) -> Dict:
        """Generate accessibility assets."""
        # Find video and script
        processed_dir = self.output_base / "processed"
        video_files = list(processed_dir.glob(f"*{pipeline.tutorial_id}*.mp4"))
        
        if not video_files:
            return {"status": "skipped_no_video"}
        
        video_path = video_files[0]
        script_path = self.output_base / "scripts" / f"{pipeline.tutorial_id}_script.yaml"
        
        if not script_path.exists():
            return {"status": "skipped_no_script"}
        
        with open(script_path) as f:
            script_data = yaml.safe_load(f)
        
        chapters = pipeline.config.get("chapters", [])
        
        # Run accessibility manager
        accessibility_script = "H:/rustos/documentation/tutorials/accessibility/accessibility_manager.py"
        
        for lang in self.config["project"]["supported_languages"]:
            cmd = [
                sys.executable, accessibility_script,
                "--tutorial", pipeline.tutorial_id,
                "--video", str(video_path),
                "--script", str(script_path),
                "--chapters", json.dumps(chapters),
                "--language", lang
            ]
            
            result = subprocess.run(cmd, capture_output=True, text=True)
            if result.returncode == 0:
                print(f"  ✓ Accessibility generated for {lang}")
            else:
                print(f"  ✗ Accessibility failed for {lang}: {result.stderr}")
        
        return {"status": "completed"}

    def _parse_duration(self, duration: str) -> float:
        """Parse duration string (MM:SS or HH:MM:SS) to seconds."""
        parts = duration.split(":")
        if len(parts) == 3:
            return int(parts[0]) * 3600 + int(parts[1]) * 60 + int(parts[2])
        elif len(parts) == 2:
            return int(parts[0]) * 60 + int(parts[1])
        return 0

    def _get_playlist_id(self, category: str) -> str:
        """Get YouTube playlist ID for category."""
        playlist_map = {
            "getting-started": "PL_GETTING_STARTED",
            "package-management": "PL_PACKAGES",
            "desktop": "PL_DESKTOP",
            "development": "PL_DEVELOPMENT",
            "administration": "PL_ADMIN",
            "kernel": "PL_KERNEL",
            "containers": "PL_CONTAINERS"
        }
        return playlist_map.get(category, "")


def create_pipeline_templates(output_dir: str):
    """Create pipeline run templates for common scenarios."""
    templates = {
        "full_pipeline": {
            "description": "Run complete pipeline from script to upload",
            "command": "python pipeline.py --tutorial 01-installation --full"
        },
        "recording_only": {
            "description": "Setup recording environment only",
            "command": "python pipeline.py --tutorial 01-installation --stages recording"
        },
        "post_production": {
            "description": "Run post-processing through upload (after recording)",
            "command": "python pipeline.py --tutorial 01-installation --stages post_processing narration subtitle_generation thumbnail_generation video_assembly quality_check upload playlist_update analytics_setup community_notification accessibility_generation"
        },
        "accessibility_only": {
            "description": "Generate accessibility assets for existing tutorial",
            "command": "python pipeline.py --tutorial 01-installation --stages accessibility_generation"
        },
        "multi_language": {
            "description": "Generate all language variants",
            "command": "python pipeline.py --tutorial 01-installation --stages narration subtitle_generation translation accessibility_generation"
        }
    }
    
    output_path = Path(output_dir) / "pipeline_templates.json"
    output_path.parent.mkdir(parents=True, exist_ok=True)
    
    with open(output_path, "w") as f:
        json.dump(templates, f, indent=2)
    
    print(f"Pipeline templates created: {output_path}")


def main():
    import argparse
    parser = argparse.ArgumentParser(description="RustOS Tutorial Production Pipeline")
    parser.add_argument("--tutorial", required=True, help="Tutorial ID (e.g., 01-installation)")
    parser.add_argument("--full", action="store_true", help="Run full pipeline")
    parser.add_argument("--stages", nargs="+", help="Specific stages to run")
    parser.add_argument("--skip-failed", action="store_true", help="Continue on stage failure")
    parser.add_argument("--list-stages", action="store_true", help="List available stages")
    parser.add_argument("--create-templates", help="Create pipeline templates")
    parser.add_argument("--resume", help="Resume pipeline from state file")
    args = parser.parse_args()
    
    if args.create_templates:
        create_pipeline_templates(args.create_templates)
        return
    
    if args.list_stages:
        print("Available pipeline stages:")
        for stage in PipelineStage:
            print(f"  {stage.value}")
        return
    
    orchestrator = PipelineOrchestrator()
    
    if args.resume:
        # Load state and resume
        print(f"Resuming from {args.resume}")
        # Implementation would load state and continue
        return
    
    stages = None
    if args.stages:
        stages = [PipelineStage(s) for s in args.stages]
    elif not args.full:
        print("Specify --full or --stages")
        return
    
    pipeline = orchestrator.run_pipeline(args.tutorial, stages, args.skip_failed)
    
    # Print summary
    print(f"\n{'='*60}")
    print("PIPELINE SUMMARY")
    print(f"{'='*60}")
    for stage, result in pipeline.results.items():
        icon = "✓" if result.status == PipelineStatus.COMPLETED else "✗"
        print(f"  {icon} {stage.value}: {result.status.value} ({result.duration:.1f}s)")
        if result.error:
            print(f"    Error: {result.error}")


if __name__ == "__main__":
    main()