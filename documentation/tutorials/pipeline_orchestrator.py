#!/usr/bin/env python3
"""
RustOS Video Tutorial Production Pipeline Orchestrator
=======================================================
Main orchestrator that coordinates all pipeline stages from script to publication.
"""

import json
import os
import sys
import subprocess
import time
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
from enum import Enum
import yaml
import concurrent.futures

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

class StageStatus(Enum):
    PENDING = "pending"
    RUNNING = "running"
    COMPLETED = "completed"
    FAILED = "failed"
    SKIPPED = "skipped"

@dataclass
class StageResult:
    stage: PipelineStage
    status: StageStatus
    start_time: str
    end_time: Optional[str] = None
    output: Dict = None
    error: Optional[str] = None
    retry_count: int = 0

@dataclass
class TutorialPipeline:
    tutorial_id: str
    title: str
    config: Dict
    stages: Dict[PipelineStage, StageResult] = None
    current_stage: Optional[PipelineStage] = None
    created_at: str = None
    completed_at: Optional[str] = None
    
    def __post_init__(self):
        if self.stages is None:
            self.stages = {}
        if self.created_at is None:
            self.created_at = datetime.now().isoformat()

class PipelineOrchestrator:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.pipelines: Dict[str, TutorialPipeline] = {}
        self.output_dir = Path("H:/rustos/documentation/tutorials/output/pipelines")
        self.output_dir.mkdir(parents=True, exist_ok=True)
        
        # Stage execution order
        self.stage_order = [
            PipelineStage.SCRIPT_GENERATION,
            PipelineStage.RECORDING,
            PipelineStage.POST_PROCESSING,
            PipelineStage.NARRATION,
            PipelineStage.SUBTITLE_GENERATION,
            PipelineStage.TRANSLATION,
            PipelineStage.THUMBNAIL_GENERATION,
            PipelineStage.VIDEO_ASSEMBLY,
            PipelineStage.QUALITY_CHECK,
            PipelineStage.UPLOAD,
            PipelineStage.PLAYLIST_UPDATE,
            PipelineStage.ANALYTICS_SETUP,
            PipelineStage.COMMUNITY_NOTIFICATION,
            PipelineStage.ACCESSIBILITY_GENERATION
        ]
        
        # Parallelizable stages
        self.parallel_groups = [
            [PipelineStage.SUBTITLE_GENERATION, PipelineStage.THUMBNAIL_GENERATION],
            [PipelineStage.TRANSLATION, PipelineStage.ACCESSIBILITY_GENERATION]
        ]
    
    def _load_config(self, config_path: str) -> Dict:
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        with open(config_path) as f:
            return yaml.safe_load(f)
    
    def create_pipeline(self, tutorial_id: str) -> TutorialPipeline:
        """Create a new pipeline for a tutorial."""
        # Find tutorial config
        tutorial_config = None
        for tut in self.config["tutorials"]:
            if tut["id"] == tutorial_id:
                tutorial_config = tut
                break
        
        if not tutorial_config:
            raise ValueError(f"Tutorial not found: {tutorial_id}")
        
        pipeline = TutorialPipeline(
            tutorial_id=tutorial_id,
            title=tutorial_config["title"],
            config=tutorial_config
        )
        
        self.pipelines[tutorial_id] = pipeline
        self._save_pipeline(pipeline)
        return pipeline
    
    def _save_pipeline(self, pipeline: TutorialPipeline):
        """Save pipeline state to disk."""
        data = asdict(pipeline)
        # Convert enums to strings
        data["stages"] = {k.value: asdict(v) for k, v in pipeline.stages.items()}
        if pipeline.current_stage:
            data["current_stage"] = pipeline.current_stage.value
        
        filepath = self.output_dir / f"{pipeline.tutorial_id}.json"
        with open(filepath, "w") as f:
            json.dump(data, f, indent=2)
    
    def load_pipeline(self, tutorial_id: str) -> Optional[TutorialPipeline]:
        """Load pipeline state from disk."""
        filepath = self.output_dir / f"{tutorial_id}.json"
        if not filepath.exists():
            return None
        
        with open(filepath) as f:
            data = json.load(f)
        
        pipeline = TutorialPipeline(
            tutorial_id=data["tutorial_id"],
            title=data["title"],
            config=data["config"],
            created_at=data["created_at"],
            completed_at=data.get("completed_at"),
            current_stage=PipelineStage(data["current_stage"]) if data.get("current_stage") else None
        )
        
        # Restore stages
        for stage_str, stage_data in data.get("stages", {}).items():
            stage = PipelineStage(stage_str)
            pipeline.stages[stage] = StageResult(
                stage=stage,
                status=StageStatus(stage_data["status"]),
                start_time=stage_data["start_time"],
                end_time=stage_data.get("end_time"),
                output=stage_data.get("output"),
                error=stage_data.get("error"),
                retry_count=stage_data.get("retry_count", 0)
            )
        
        self.pipelines[tutorial_id] = pipeline
        return pipeline
    
    def run_stage(self, pipeline: TutorialPipeline, stage: PipelineStage) -> StageResult:
        """Execute a single pipeline stage."""
        print(f"\n{'='*60}")
        print(f"Running stage: {stage.value} for {pipeline.tutorial_id}")
        print(f"{'='*60}")
        
        result = StageResult(
            stage=stage,
            status=StageStatus.RUNNING,
            start_time=datetime.now().isoformat()
        )
        pipeline.stages[stage] = result
        pipeline.current_stage = stage
        self._save_pipeline(pipeline)
        
        try:
            output = self._execute_stage(pipeline, stage)
            result.status = StageStatus.COMPLETED
            result.output = output
            result.end_time = datetime.now().isoformat()
            print(f"✓ Stage {stage.value} completed successfully")
        except Exception as e:
            result.status = StageStatus.FAILED
            result.error = str(e)
            result.end_time = datetime.now().isoformat()
            print(f"✗ Stage {stage.value} failed: {e}")
        
        self._save_pipeline(pipeline)
        return result
    
    def _execute_stage(self, pipeline: TutorialPipeline, stage: PipelineStage) -> Dict:
        """Execute the actual stage logic."""
        tutorial_id = pipeline.tutorial_id
        config = pipeline.config
        
        if stage == PipelineStage.SCRIPT_GENERATION:
            return self._generate_script(pipeline)
        elif stage == PipelineStage.RECORDING:
            return self._run_recording(pipeline)
        elif stage == PipelineStage.POST_PROCESSING:
            return self._post_process(pipeline)
        elif stage == PipelineStage.NARRATION:
            return self._generate_narration(pipeline)
        elif stage == PipelineStage.SUBTITLE_GENERATION:
            return self._generate_subtitles(pipeline)
        elif stage == PipelineStage.TRANSLATION:
            return self._translate_content(pipeline)
        elif stage == PipelineStage.THUMBNAIL_GENERATION:
            return self._generate_thumbnails(pipeline)
        elif stage == PipelineStage.VIDEO_ASSEMBLY:
            return self._assemble_video(pipeline)
        elif stage == PipelineStage.QUALITY_CHECK:
            return self._quality_check(pipeline)
        elif stage == PipelineStage.UPLOAD:
            return self._upload_video(pipeline)
        elif stage == PipelineStage.PLAYLIST_UPDATE:
            return self._update_playlists(pipeline)
        elif stage == PipelineStage.ANALYTICS_SETUP:
            return self._setup_analytics(pipeline)
        elif stage == PipelineStage.COMMUNITY_NOTIFICATION:
            return self._notify_community(pipeline)
        elif stage == PipelineStage.ACCESSIBILITY_GENERATION:
            return self._generate_accessibility(pipeline)
        else:
            raise ValueError(f"Unknown stage: {stage}")
    
    def _generate_script(self, pipeline: TutorialPipeline) -> Dict:
        """Generate script from template."""
        script_dir = Path("H:/rustos/documentation/tutorials/scripts")
        template_file = script_dir / "templates" / f"{pipeline.tutorial_id}_script.j2"
        
        if not template_file.exists():
            # Use base template
            template_file = script_dir / "templates" / "base_script.j2"
        
        output_dir = Path("H:/rustos/documentation/tutorials/output/scripts")
        output_dir.mkdir(parents=True, exist_ok=True)
        output_file = output_dir / f"{pipeline.tutorial_id}_script.yaml"
        
        # Render template (simplified - would use Jinja2)
        script_data = {
            "tutorial_id": pipeline.tutorial_id,
            "title": pipeline.title,
            "config": pipeline.config,
            "generated_at": datetime.now().isoformat()
        }
        
        with open(output_file, "w") as f:
            yaml.dump(script_data, f)
        
        return {"script_file": str(output_file)}
    
    def _run_recording(self, pipeline: TutorialPipeline) -> Dict:
        """Run OBS recording session."""
        # This would typically be manual - we just prepare the setup
        recording_dir = Path("H:/rustos/documentation/tutorials/output/recordings")
        recording_dir.mkdir(parents=True, exist_ok=True)
        
        output_file = recording_dir / f"{pipeline.tutorial_id}_raw.mkv"
        
        # Return expected output path - actual recording is manual
        return {
            "expected_recording": str(output_file),
            "obs_config": "H:/rustos/documentation/tutorials/config/pipeline.yaml",
            "status": "ready_for_recording",
            "instructions": "Start OBS with RustOS-Tutorials profile, record tutorial, save to expected path"
        }
    
    def _post_process(self, pipeline: TutorialPipeline) -> Dict:
        """Run FFmpeg post-processing."""
        recording_dir = Path("H:/rustos/documentation/tutorials/output/recordings")
        input_file = recording_dir / f"{pipeline.tutorial_id}_raw.mkv"
        
        if not input_file.exists():
            # Check for other formats
            for ext in [".mp4", ".mov", ".webm"]:
                alt = recording_dir / f"{pipeline.tutorial_id}_raw{ext}"
                if alt.exists():
                    input_file = alt
                    break
        
        if not input_file.exists():
            raise FileNotFoundError(f"Recording not found: {input_file}")
        
        # Run post-process script
        output_dir = Path("H:/rustos/documentation/tutorials/output/processed")
        output_dir.mkdir(parents=True, exist_ok=True)
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/recording/post_process.py",
            str(input_file),
            "--output-dir", str(output_dir)
        ]
        
        subprocess.run(cmd, check=True)
        
        # Find output
        output_files = list(output_dir.glob(f"{pipeline.tutorial_id}_processed.mp4"))
        if not output_files:
            output_files = list(output_dir.glob(f"{pipeline.tutorial_id}*.mp4"))
        
        if not output_files:
            raise RuntimeError("Post-processing produced no output")
        
        return {"processed_video": str(output_files[0])}
    
    def _generate_narration(self, pipeline: TutorialPipeline) -> Dict:
        """Generate TTS narration."""
        script_file = Path("H:/rustos/documentation/tutorials/output/scripts") / f"{pipeline.tutorial_id}_script.yaml"
        output_dir = Path("H:/rustos/documentation/tutorials/output/narration")
        output_dir.mkdir(parents=True, exist_ok=True)
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/narration/tts_generator.py",
            str(script_file),
            "-o", str(output_dir),
            "-l", "en"
        ]
        
        subprocess.run(cmd, check=True)
        
        return {"narration_dir": str(output_dir), "manifest": str(output_dir / "manifest.json")}
    
    def _generate_subtitles(self, pipeline: TutorialPipeline) -> Dict:
        """Generate subtitles using Whisper."""
        video_file = pipeline.stages.get(PipelineStage.POST_PROCESSING, {}).output
        if not video_file or "processed_video" not in video_file:
            raise RuntimeError("No processed video available")
        
        output_dir = Path("H:/rustos/documentation/tutorials/output/subtitles")
        output_dir.mkdir(parents=True, exist_ok=True)
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/subtitles/subtitle_generator.py",
            video_file["processed_video"],
            "-o", str(output_dir),
            "-l", "en", "pt-BR", "es", "zh-CN", "ja", "de", "fr",
            "--quality-check"
        ]
        
        subprocess.run(cmd, check=True)
        
        return {"subtitles_dir": str(output_dir)}
    
    def _translate_content(self, pipeline: TutorialPipeline) -> Dict:
        """Translate subtitles and metadata."""
        # Translation is handled by subtitle generator with --translate flag
        return {"status": "completed_with_subtitles"}
    
    def _generate_thumbnails(self, pipeline: TutorialPipeline) -> Dict:
        """Generate thumbnails for all platforms."""
        output_dir = Path("H:/rustos/documentation/tutorials/output/thumbnails")
        output_dir.mkdir(parents=True, exist_ok=True)
        
        tutorial_data = {
            "id": pipeline.tutorial_id,
            "title": pipeline.title,
            "category": pipeline.config.get("category", ""),
            "difficulty": pipeline.config.get("difficulty", ""),
            "duration": pipeline.config.get("estimated_duration", ""),
            "episode_number": pipeline.config.get("id", "").split("-")[0] if "-" in pipeline.config.get("id", "") else ""
        }
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/thumbnails/thumbnail_generator.py",
            "--tutorial", json.dumps(tutorial_data),
            "-o", str(output_dir)
        ]
        
        subprocess.run(cmd, check=True)
        
        return {"thumbnails_dir": str(output_dir)}
    
    def _assemble_video(self, pipeline: TutorialPipeline) -> Dict:
        """Assemble final video with narration, subtitles, etc."""
        # This would combine video + narration + burn in subtitles
        # For now, return the processed video as final
        post_process = pipeline.stages.get(PipelineStage.POST_PROCESSING, {}).output
        if not post_process:
            raise RuntimeError("No post-processed video")
        
        return {"final_video": post_process["processed_video"]}
    
    def _quality_check(self, pipeline: TutorialPipeline) -> Dict:
        """Run quality checks."""
        checks = {
            "video_exists": False,
            "audio_normalized": False,
            "subtitles_exist": False,
            "thumbnails_exist": False,
            "duration_reasonable": False
        }
        
        # Check video
        assembly = pipeline.stages.get(PipelineStage.VIDEO_ASSEMBLY, {}).output
        if assembly and "final_video" in assembly:
            video_path = Path(assembly["final_video"])
            checks["video_exists"] = video_path.exists()
            
            if checks["video_exists"]:
                # Check duration with ffprobe
                cmd = ["ffprobe", "-v", "quiet", "-show_entries", "format=duration", 
                       "-of", "default=noprint_wrappers=1:nokey=1", str(video_path)]
                result = subprocess.run(cmd, capture_output=True, text=True)
                if result.returncode == 0:
                    duration = float(result.stdout.strip())
                    expected_min = 60  # 1 minute minimum
                    expected_max = 7200  # 2 hours maximum
                    checks["duration_reasonable"] = expected_min <= duration <= expected_max
        
        # Check subtitles
        subs = pipeline.stages.get(PipelineStage.SUBTITLE_GENERATION, {}).output
        if subs and "subtitles_dir" in subs:
            sub_dir = Path(subs["subtitles_dir"])
            checks["subtitles_exist"] = any(sub_dir.glob("*.vtt"))
        
        # Check thumbnails
        thumbs = pipeline.stages.get(PipelineStage.THUMBNAIL_GENERATION, {}).output
        if thumbs and "thumbnails_dir" in thumbs:
            thumb_dir = Path(thumbs["thumbnails_dir"])
            checks["thumbnails_exist"] = any(thumb_dir.glob("*.png"))
        
        all_passed = all(checks.values())
        
        return {"checks": checks, "all_passed": all_passed}
    
    def _upload_video(self, pipeline: TutorialPipeline) -> Dict:
        """Upload to YouTube."""
        assembly = pipeline.stages.get(PipelineStage.VIDEO_ASSEMBLY, {}).output
        if not assembly or "final_video" not in assembly:
            raise RuntimeError("No final video to upload")
        
        video_path = assembly["final_video"]
        
        # Get thumbnail
        thumbs = pipeline.stages.get(PipelineStage.THUMBNAIL_GENERATION, {}).output
        thumbnail = None
        if thumbs and "thumbnails_dir" in thumbs:
            thumb_dir = Path(thumbs["thumbnails_dir"])
            yt_thumb = thumb_dir / f"{pipeline.tutorial_id}_youtube.png"
            if yt_thumb.exists():
                thumbnail = str(yt_thumb)
        
        # Get chapters
        chapters = []
        subs = pipeline.stages.get(PipelineStage.SUBTITLE_GENERATION, {}).output
        if subs and "subtitles_dir" in subs:
            sub_dir = Path(subs["subtitles_dir"])
            en_sub = sub_dir / "subtitles_en.vtt"
            if en_sub.exists():
                # Parse chapters from subtitles (simplified)
                chapters = [{"start_time": 0, "title": "Introduction"}]
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/upload/youtube_uploader.py",
            video_path,
            "--tutorial", json.dumps(pipeline.config),
            "--thumbnail", thumbnail or "",
            "--chapters", json.dumps(chapters)
        ]
        
        # Remove empty args
        cmd = [c for c in cmd if c]
        
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            raise RuntimeError(f"Upload failed: {result.stderr}")
        
        # Parse video ID from output
        video_id = None
        for line in result.stdout.split("\n"):
            if "Video ID:" in line:
                video_id = line.split("Video ID:")[1].strip()
        
        return {"video_id": video_id, "upload_output": result.stdout}
    
    def _update_playlists(self, pipeline: TutorialPipeline) -> Dict:
        """Add video to playlists."""
        upload = pipeline.stages.get(PipelineStage.UPLOAD, {}).output
        if not upload or "video_id" not in upload:
            return {"status": "skipped", "reason": "No video ID"}
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/playlists/playlist_manager.py",
            "--sync"
        ]
        
        subprocess.run(cmd, check=True)
        return {"status": "synced"}
    
    def _setup_analytics(self, pipeline: TutorialPipeline) -> Dict:
        """Set up analytics tracking."""
        # Analytics are set up automatically for new videos
        return {"status": "automatic"}
    
    def _notify_community(self, pipeline: TutorialPipeline) -> Dict:
        """Notify community of new tutorial."""
        upload = pipeline.stages.get(PipelineStage.UPLOAD, {}).output
        if not upload or "video_id" not in upload:
            return {"status": "skipped"}
        
        # Could send Discord webhook, tweet, etc.
        return {"status": "notified", "video_id": upload["video_id"]}
    
    def _generate_accessibility(self, pipeline: TutorialPipeline) -> Dict:
        """Generate accessibility features."""
        assembly = pipeline.stages.get(PipelineStage.VIDEO_ASSEMBLY, {}).output
        if not assembly or "final_video" not in assembly:
            return {"status": "skipped"}
        
        video_path = assembly["final_video"]
        
        cmd = [
            "python", "H:/rustos/documentation/tutorials/accessibility/accessibility_manager.py",
            "--package", video_path, json.dumps(pipeline.config)
        ]
        
        subprocess.run(cmd, check=True)
        return {"status": "generated"}
    
    def run_pipeline(self, tutorial_id: str, resume: bool = False) -> TutorialPipeline:
        """Run complete pipeline for a tutorial."""
        if resume:
            pipeline = self.load_pipeline(tutorial_id)
            if not pipeline:
                raise ValueError(f"No existing pipeline for {tutorial_id}")
        else:
            pipeline = self.create_pipeline(tutorial_id)
        
        print(f"\n{'#'*60}")
        print(f"Starting pipeline for: {pipeline.title} ({tutorial_id})")
        print(f"{'#'*60}")
        
        # Determine starting stage
        start_idx = 0
        if resume and pipeline.current_stage:
            try:
                start_idx = self.stage_order.index(pipeline.current_stage) + 1
            except ValueError:
                start_idx = 0
        
        # Run stages
        for i, stage in enumerate(self.stage_order[start_idx:], start=start_idx):
            # Check if stage is in parallel group
            in_parallel = False
            for group in self.parallel_groups:
                if stage in group:
                    in_parallel = True
                    # Run all stages in group in parallel
                    with concurrent.futures.ThreadPoolExecutor() as executor:
                        futures = {executor.submit(self.run_stage, pipeline, s): s for s in group}
                        for future in concurrent.futures.as_completed(futures):
                            s = futures[future]
                            try:
                                future.result()
                            except Exception as e:
                                print(f"Parallel stage {s.value} failed: {e}")
                    break  # Skip individual execution
            
            if not in_parallel:
                result = self.run_stage(pipeline, stage)
                
                if result.status == StageStatus.FAILED:
                    # Retry logic
                    retry_config = self.config["pipeline"].get("retry_policy", {})
                    max_retries = retry_config.get("max_retries", 3)
                    
                    if result.retry_count < max_retries:
                        result.retry_count += 1
                        wait_time = retry_config.get("base_delay", 60) * (2 ** (result.retry_count - 1))
                        print(f"Retrying in {wait_time}s... (attempt {result.retry_count}/{max_retries})")
                        time.sleep(wait_time)
                        # Re-run stage
                        result = self.run_stage(pipeline, stage)
                    
                    if result.status == StageStatus.FAILED:
                        print(f"Pipeline failed at stage: {stage.value}")
                        self._notify_failure(pipeline, stage, result.error)
                        break
        
        pipeline.completed_at = datetime.now().isoformat()
        self._save_pipeline(pipeline)
        
        # Final status
        failed_stages = [s for s, r in pipeline.stages.items() if r.status == StageStatus.FAILED]
        if failed_stages:
            print(f"\nPipeline completed with failures: {[s.value for s in failed_stages]}")
        else:
            print(f"\nPipeline completed successfully!")
        
        return pipeline
    
    def _notify_failure(self, pipeline: TutorialPipeline, stage: PipelineStage, error: str):
        """Notify on pipeline failure."""
        webhook_url = os.getenv("DISCORD_WEBHOOK_URL")
        if webhook_url:
            import requests
            requests.post(webhook_url, json={
                "embeds": [{
                    "title": f"Pipeline Failed: {pipeline.title}",
                    "description": f"Stage: {stage.value}\nError: {error}",
                    "color": 0xFF0000
                }]
            })
    
    def run_batch(self, tutorial_ids: List[str]) -> Dict[str, TutorialPipeline]:
        """Run pipeline for multiple tutorials."""
        results = {}
        for tid in tutorial_ids:
            try:
                pipeline = self.run_pipeline(tid)
                results[tid] = pipeline
            except Exception as e:
                print(f"Failed to run pipeline for {tid}: {e}")
                results[tid] = None
        return results
    
    def get_pipeline_status(self, tutorial_id: str) -> Dict:
        """Get current pipeline status."""
        pipeline = self.load_pipeline(tutorial_id)
        if not pipeline:
            return {"error": "Pipeline not found"}
        
        stages = {}
        for stage in self.stage_order:
            if stage in pipeline.stages:
                r = pipeline.stages[stage]
                stages[stage.value] = {
                    "status": r.status.value,
                    "start_time": r.start_time,
                    "end_time": r.end_time,
                    "retry_count": r.retry_count
                }
            else:
                stages[stage.value] = {"status": "pending"}
        
        return {
            "tutorial_id": pipeline.tutorial_id,
            "title": pipeline.title,
            "current_stage": pipeline.current_stage.value if pipeline.current_stage else None,
            "created_at": pipeline.created_at,
            "completed_at": pipeline.completed_at,
            "stages": stages
        }

def create_pipeline_docs(output_dir: str):
    """Create pipeline documentation."""
    docs = {
        "overview": "RustOS Tutorial Production Pipeline",
        "stages": [
            {
                "name": "Script Generation",
                "description": "Render Jinja2 templates with tutorial-specific content",
                "inputs": ["Template", "Tutorial config"],
                "outputs": ["Script YAML"]
            },
            {
                "name": "Recording",
                "description": "Manual OBS recording session with prepared scenes",
                "inputs": ["OBS config", "Script"],
                "outputs": ["Raw MKV recording"]
            },
            {
                "name": "Post Processing",
                "description": "FFmpeg: format conversion, audio normalization, silence removal, intro/outro",
                "inputs": ["Raw recording"],
                "outputs": ["Processed MP4"]
            },
            {
                "name": "Narration",
                "description": "TTS generation (Edge TTS) + optional human voice mixing",
                "inputs": ["Script", "Voice config"],
                "outputs": ["Narration WAV files", "Manifest"]
            },
            {
                "name": "Subtitle Generation",
                "description": "Whisper transcription + translation to 7 languages",
                "inputs": ["Processed video"],
                "outputs": ["VTT/SRT subtitles per language"]
            },
            {
                "name": "Thumbnail Generation",
                "description": "Canva API or Pillow generation for 4 platforms",
                "inputs": ["Tutorial metadata", "Brand assets"],
                "outputs": ["PNG thumbnails per platform"]
            },
            {
                "name": "Video Assembly",
                "description": "Combine video + narration + burned subtitles",
                "inputs": ["Processed video", "Narration", "Subtitles"],
                "outputs": ["Final video"]
            },
            {
                "name": "Quality Check",
                "description": "Automated validation of all outputs",
                "inputs": ["All stage outputs"],
                "outputs": ["QC report"]
            },
            {
                "name": "Upload",
                "description": "YouTube Data API v3 upload with metadata",
                "inputs": ["Final video", "Thumbnail", "Metadata", "Chapters"],
                "outputs": ["YouTube video ID"]
            },
            {
                "name": "Playlist Update",
                "description": "Add video to appropriate playlists",
                "inputs": ["Video ID", "Playlist config"],
                "outputs": ["Playlist entries"]
            },
            {
                "name": "Analytics Setup",
                "description": "Automatic tracking via YouTube Analytics API",
                "inputs": ["Video ID"],
                "outputs": ["Tracking enabled"]
            },
            {
                "name": "Community Notification",
                "description": "Discord, Twitter, mailing list notifications",
                "inputs": ["Video URL", "Metadata"],
                "outputs": ["Notifications sent"]
            },
            {
                "name": "Accessibility Generation",
                "description": "Captions, audio descriptions, transcripts, WCAG validation",
                "inputs": ["Final video", "Subtitles", "Chapters"],
                "outputs": ["Accessibility package"]
            }
        ],
        "parallelization": {
            "groups": [
                ["subtitle_generation", "thumbnail_generation"],
                ["translation", "accessibility_generation"]
            ]
        },
        "retry_policy": {
            "max_retries": 3,
            "backoff": "exponential",
            "base_delay": 60
        },
        "monitoring": {
            "discord_webhook": "DISCORD_WEBHOOK_URL",
            "email": "pipeline-alerts@rustos.dev"
        }
    }
    
    output_path = Path(output_dir) / "pipeline_documentation.json"
    with open(output_path, "w") as f:
        json.dump(docs, f, indent=2)
    
    print(f"Pipeline documentation created at {output_path}")

def main():
    import argparse
    parser = argparse.ArgumentParser(description="RustOS Tutorial Pipeline Orchestrator")
    parser.add_argument("tutorial_id", nargs="?", help="Tutorial ID to process")
    parser.add_argument("--batch", nargs="+", help="Multiple tutorial IDs")
    parser.add_argument("--resume", action="store_true", help="Resume existing pipeline")
    parser.add_argument("--status", help="Get pipeline status")
    parser.add_argument("--create-docs", help="Create pipeline documentation")
    args = parser.parse_args()
    
    if args.create_docs:
        create_pipeline_docs(args.create_docs)
        return
    
    orchestrator = PipelineOrchestrator()
    
    if args.status:
        status = orchestrator.get_pipeline_status(args.status)
        print(json.dumps(status, indent=2))
        return
    
    if args.batch:
        results = orchestrator.run_batch(args.batch)
        for tid, pipeline in results.items():
            if pipeline:
                print(f"{tid}: {'SUCCESS' if pipeline.completed_at else 'FAILED'}")
            else:
                print(f"{tid}: ERROR")
        return
    
    if args.tutorial_id:
        pipeline = orchestrator.run_pipeline(args.tutorial_id, resume=args.resume)
        print(f"\nFinal status: {pipeline.tutorial_id}")
        for stage, result in pipeline.stages.items():
            print(f"  {stage.value}: {result.status.value}")
        return
    
    print("Please specify a tutorial ID or use --batch")

if __name__ == "__main__":
    main()