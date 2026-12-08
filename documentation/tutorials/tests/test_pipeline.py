#!/usr/bin/env python3
"""
Tests for RustOS Tutorial Pipeline
===================================
Unit tests for pipeline components.
"""

import sys
import os
import json
import tempfile
from pathlib import Path

# Add parent directory to path
sys.path.insert(0, str(Path(__file__).parent.parent))

import pytest
import yaml


class TestConfig:
    """Test configuration loading."""
    
    def test_pipeline_config_loads(self):
        """Test that pipeline.yaml loads correctly."""
        config_path = Path(__file__).parent.parent / "config" / "pipeline.yaml"
        assert config_path.exists(), "pipeline.yaml not found"
        
        with open(config_path) as f:
            config = yaml.safe_load(f)
        
        # Check required sections
        required_sections = [
            "project", "tutorials", "recording", "narration",
            "subtitles", "thumbnails", "upload", "playlists",
            "analytics", "community", "accessibility", "assets", "pipeline"
        ]
        for section in required_sections:
            assert section in config, f"Missing section: {section}"
    
    def test_tutorial_configs_exist(self):
        """Test that all tutorial configs exist."""
        config_path = Path(__file__).parent.parent / "config" / "pipeline.yaml"
        with open(config_path) as f:
            config = yaml.safe_load(f)
        
        tutorial_ids = [t["id"] for t in config["tutorials"]]
        expected = [
            "01-installation", "02-packages", "03-desktop",
            "04-dev", "05-admin", "06-kernel", "07-containers"
        ]
        
        for tid in expected:
            assert tid in tutorial_ids, f"Missing tutorial: {tid}"
    
    def test_individual_tutorial_configs(self):
        """Test individual tutorial JSON configs."""
        config_dir = Path(__file__).parent.parent / "config"
        for tid in ["01-installation", "02-packages", "03-desktop", 
                    "04-dev", "05-admin", "06-kernel", "07-containers"]:
            json_path = config_dir / f"tutorial_{tid}.json"
            assert json_path.exists(), f"Missing {json_path}"
            
            with open(json_path) as f:
                data = json.load(f)
            
            assert data["id"] == tid
            assert "title" in data
            assert "category" in data
            assert "chapters" in data


class TestScriptTemplates:
    """Test script template rendering."""
    
    def test_base_template_exists(self):
        """Test base script template exists."""
        path = Path(__file__).parent.parent / "scripts" / "templates" / "base_script.j2"
        assert path.exists()
    
    def test_all_tutorial_templates_exist(self):
        """Test all tutorial-specific templates exist."""
        template_dir = Path(__file__).parent.parent / "scripts" / "templates"
        expected = [
            "01_installation_script.j2",
            "02_packages_script.j2",
            "03_desktop_script.j2",
            "04_dev_script.j2",
            "05_admin_script.j2",
            "06_kernel_script.j2",
            "07_containers_script.j2"
        ]
        
        for template in expected:
            path = template_dir / template
            assert path.exists(), f"Missing template: {template}"


class TestPipelineOrchestrator:
    """Test pipeline orchestrator."""
    
    def test_stage_order(self):
        """Test stage execution order is correct."""
        from pipeline_orchestrator import PipelineOrchestrator, PipelineStage
        
        orchestrator = PipelineOrchestrator()
        
        # Check all stages are in order
        expected_order = [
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
        
        assert orchestrator.stage_order == expected_order
    
    def test_parallel_groups(self):
        """Test parallel stage groups."""
        from pipeline_orchestrator import PipelineOrchestrator, PipelineStage
        
        orchestrator = PipelineOrchestrator()
        
        # Check parallel groups exist
        assert len(orchestrator.parallel_groups) == 2
        
        # Subtitle + Thumbnail
        group1 = orchestrator.parallel_groups[0]
        assert PipelineStage.SUBTITLE_GENERATION in group1
        assert PipelineStage.THUMBNAIL_GENERATION in group1
        
        # Translation + Accessibility
        group2 = orchestrator.parallel_groups[1]
        assert PipelineStage.TRANSLATION in group2
        assert PipelineStage.ACCESSIBILITY_GENERATION in group2


class TestRequirements:
    """Test requirements.txt."""
    
    def test_requirements_exist(self):
        """Test requirements.txt exists."""
        path = Path(__file__).parent.parent / "requirements.txt"
        assert path.exists()
    
    def test_key_dependencies(self):
        """Test key dependencies are listed."""
        path = Path(__file__).parent.parent / "requirements.txt"
        content = path.read_text()
        
        required = [
            "ffmpeg-python", "Pillow", "edge-tts", "openai-whisper",
            "google-api-python-client", "google-auth-oauthlib",
            "deepl", "PyYAML", "pandas", "aiohttp", "PyGithub"
        ]
        
        for dep in required:
            assert dep.lower() in content.lower(), f"Missing dependency: {dep}"


class TestDirectoryStructure:
    """Test directory structure."""
    
    def test_all_directories_exist(self):
        """Test all required directories exist."""
        base = Path(__file__).parent.parent
        required_dirs = [
            "config", "scripts/templates", "recording", "narration",
            "subtitles", "thumbnails", "upload", "playlists",
            "analytics", "community", "accessibility",
            "assets/fonts", "assets/music", "assets/sfx"
        ]
        
        for d in required_dirs:
            path = base / d
            assert path.exists(), f"Missing directory: {d}"
            assert path.is_dir(), f"Not a directory: {d}"


if __name__ == "__main__":
    pytest.main([__file__, "-v"])