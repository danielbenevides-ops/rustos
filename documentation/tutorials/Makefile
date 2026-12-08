# RustOS Tutorial Pipeline Makefile
# ==================================

.PHONY: help install setup test clean pipeline-status pipeline-run pipeline-resume \
        subtitles thumbnails upload narration accessibility analytics community \
        docs lint format

# Default target
help:
	@echo "RustOS Video Tutorial Production Pipeline"
	@echo ""
	@echo "Usage:"
	@echo "  make install          Install Python dependencies"
	@echo "  make setup            Initial setup (config, auth, directories)"
	@echo "  make pipeline-run ID=<tutorial_id>    Run full pipeline for tutorial"
	@echo "  make pipeline-resume ID=<tutorial_id> Resume failed pipeline"
	@echo "  make pipeline-status ID=<tutorial_id> Check pipeline status"
	@echo "  make pipeline-batch IDS=\"id1 id2\"     Run multiple tutorials"
	@echo ""
	@echo "Individual stages:"
	@echo "  make script ID=<tutorial_id>          Generate script"
	@echo "  make record ID=<tutorial_id>          Prepare OBS recording"
	@echo "  make postprocess ID=<tutorial_id>     FFmpeg post-processing"
	@echo "  make narration ID=<tutorial_id>       Generate TTS narration"
	@echo "  make subtitles ID=<tutorial_id>       Generate subtitles (7 languages)"
	@echo "  make thumbnails ID=<tutorial_id>      Generate thumbnails (4 platforms)"
	@echo "  make assemble ID=<tutorial_id>        Assemble final video"
	@echo "  make quality ID=<tutorial_id>         Run quality checks"
	@echo "  make upload ID=<tutorial_id>          Upload to YouTube"
	@echo "  make playlists                        Sync playlists"
	@echo "  make analytics                        Generate analytics reports"
	@echo "  make accessibility ID=<tutorial_id>   Generate accessibility package"
	@echo "  make community-report                 Generate contribution report"
	@echo ""
	@echo "Utilities:"
	@echo "  make test             Run all tests"
	@echo "  make lint             Lint Python code"
	@echo "  make format           Format with black/ruff"
	@echo "  make clean            Clean output directories"
	@echo "  make docs             Generate documentation"

# Install dependencies
install:
	pip install -r requirements.txt
	pip install -e .

# Initial setup
setup: install
	mkdir -p output/{recordings,processed,narration,subtitles,thumbnails,analytics,accessibility,community,scripts,pipelines}
	mkdir -p config assets/{fonts,music,sfx}
	@echo "Setup complete. Next steps:"
	@echo "1. Edit config/pipeline.yaml with your API keys and paths"
	@echo "2. Place client_secrets.json in config/"
	@echo "3. Run 'make pipeline-run ID=01-installation' to test"

# Pipeline orchestration
pipeline-run:
	@if [ -z "$(ID)" ]; then echo "Usage: make pipeline-run ID=<tutorial_id>"; exit 1; fi
	python pipeline_orchestrator.py $(ID)

pipeline-resume:
	@if [ -z "$(ID)" ]; then echo "Usage: make pipeline-resume ID=<tutorial_id>"; exit 1; fi
	python pipeline_orchestrator.py $(ID) --resume

pipeline-status:
	@if [ -z "$(ID)" ]; then echo "Usage: make pipeline-status ID=<tutorial_id>"; exit 1; fi
	python pipeline_orchestrator.py --status $(ID)

pipeline-batch:
	@if [ -z "$(IDS)" ]; then echo "Usage: make pipeline-batch IDS=\"id1 id2 id3\""; exit 1; fi
	python pipeline_orchestrator.py --batch $(IDS)

# Individual stages
script:
	@if [ -z "$(ID)" ]; then echo "Usage: make script ID=<tutorial_id>"; exit 1; fi
	python -c "
import yaml, jinja2
with open('config/pipeline.yaml') as f: config = yaml.safe_load(f)
tut = next(t for t in config['tutorials'] if t['id'] == '$(ID)')
env = jinja2.Environment(loader=jinja2.FileSystemLoader('scripts/templates'))
template = env.get_template('$(ID)_script.j2')
output = template.render(tutorial=tut, config=config)
import os; os.makedirs('output/scripts', exist_ok=True)
with open(f'output/scripts/$(ID)_script.yaml', 'w') as f: f.write(output)
print(f'Script generated: output/scripts/$(ID)_script.yaml')
"

record:
	@if [ -z "$(ID)" ]; then echo "Usage: make record ID=<tutorial_id>"; exit 1; fi
	python recording/obs_setup.py
	@echo "OBS configured. Start recording with F9, stop with F10."
	@echo "Save recording to output/recordings/$(ID)_raw.mkv"

postprocess:
	@if [ -z "$(ID)" ]; then echo "Usage: make postprocess ID=<tutorial_id>"; exit 1; fi
	python recording/post_process.py output/recordings/$(ID)_raw.mkv \
		--output-dir output/processed

narration:
	@if [ -z "$(ID)" ]; then echo "Usage: make narration ID=<tutorial_id>"; exit 1; fi
	python narration/tts_generator.py output/scripts/$(ID)_script.yaml \
		-o output/narration -l en

subtitles:
	@if [ -z "$(ID)" ]; then echo "Usage: make subtitles ID=<tutorial_id>"; exit 1; fi
	python subtitles/subtitle_generator.py output/processed/$(ID)_processed.mp4 \
		-o output/subtitles -l en pt-BR es zh-CN ja de fr --quality-check

thumbnails:
	@if [ -z "$(ID)" ]; then echo "Usage: make thumbnails ID=<tutorial_id>"; exit 1; fi
	python thumbnails/thumbnail_generator.py \
		--tutorial config/tutorial_$(ID).json \
		-o output/thumbnails

assemble:
	@if [ -z "$(ID)" ]; then echo "Usage: make assemble ID=<tutorial_id>"; exit 1; fi
	@echo "Video assembly - combines narration, subtitles, video"
	@echo "Implement with ffmpeg filter_complex in pipeline_orchestrator.py"

quality:
	@if [ -z "$(ID)" ]; then echo "Usage: make quality ID=<tutorial_id>"; exit 1; fi
	@echo "Running quality checks..."
	python -c "
from subtitles.subtitle_generator import SubtitleGenerator, SubtitleConfig
gen = SubtitleGenerator(SubtitleConfig())
for lang in ['en', 'pt-BR', 'es', 'zh-CN', 'ja', 'de', 'fr']:
    path = f'output/subtitles/subtitles_\${lang}.vtt'
    if os.path.exists(path):
        result = gen.quality_check(path)
        print(f'\${lang}: {\"PASS\" if result[\"passed\"] else \"FAIL\"} - {len(result[\"issues\"])} issues')
"

upload:
	@if [ -z "$(ID)" ]; then echo "Usage: make upload ID=<tutorial_id>"; exit 1; fi
	python upload/youtube_uploader.py output/processed/$(ID)_processed.mp4 \
		--tutorial config/tutorial_$(ID).json \
		--thumbnail output/thumbnails/$(ID)_youtube.png

playlists:
	python playlists/playlist_manager.py --create-all --sync

analytics:
	python analytics/analytics_tracker.py --daily --weekly --insights

accessibility:
	@if [ -z "$(ID)" ]; then echo "Usage: make accessibility ID=<tutorial_id>"; exit 1; fi
	python accessibility/accessibility_manager.py \
		--package output/processed/$(ID)_processed.mp4 config/tutorial_$(ID).json

community-report:
	python community/contribution_manager.py --report

# Testing and quality
test:
	pytest tests/ -v

lint:
	ruff check .
	mypy .

format:
	black .
	ruff check --fix .

# Documentation
docs:
	python pipeline_orchestrator.py --create-docs docs/
	python analytics/analytics_tracker.py --create-dashboard docs/dashboard_spec.json
	python thumbnails/thumbnail_generator.py --create-templates docs/canva_templates.json
	python community/contribution_manager.py --create-guide docs/contributor_guide.json
	python community/contribution_manager.py --create-templates docs/github_templates/
	python accessibility/accessibility_manager.py --create-checklist docs/accessibility_checklist.json
	@echo "Documentation generated in docs/"

# Cleanup
clean:
	rm -rf output/*
	rm -rf __pycache__ */__pycache__ */*/__pycache__
	find . -name "*.pyc" -delete
	find . -name "*.pyo" -delete

# Tutorial-specific shortcuts
install-tutorial: pipeline-run ID=01-installation
packages-tutorial: pipeline-run ID=02-packages
desktop-tutorial: pipeline-run ID=03-desktop
dev-tutorial: pipeline-run ID=04-dev
admin-tutorial: pipeline-run ID=05-admin
kernel-tutorial: pipeline-run ID=06-kernel
containers-tutorial: pipeline-run ID=07-containers

# Run all tutorials sequentially
all-tutorials:
	python pipeline_orchestrator.py --batch 01-installation 02-packages 03-desktop 04-dev 05-admin 06-kernel 07-containers