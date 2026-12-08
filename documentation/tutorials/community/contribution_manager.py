#!/usr/bin/env python3
"""
Community Contribution Manager for RustOS Tutorials
====================================================
Manages community contributions: tutorial requests, script reviews,
translations, voice recordings, and thumbnail designs.
Integrates with GitHub Issues, Discord, and email.
"""

import json
import os
import sys
import subprocess
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
from enum import Enum
import yaml
import requests


class ContributionType(Enum):
    TUTORIAL_REQUEST = "tutorial-request"
    SCRIPT_REVIEW = "script-review"
    TRANSLATION = "translation"
    VOICE_RECORDING = "voice-contribution"
    THUMBNAIL_DESIGN = "thumbnail-design"
    CODE_EXAMPLE = "code-example"
    ACCESSIBILITY = "accessibility-improvement"


class ContributionStatus(Enum):
    SUBMITTED = "submitted"
    UNDER_REVIEW = "under-review"
    APPROVED = "approved"
    IN_PRODUCTION = "in-production"
    PUBLISHED = "published"
    REJECTED = "rejected"


class Platform(Enum):
    GITHUB = "github"
    DISCORD = "discord"
    EMAIL = "email"


@dataclass
class Contribution:
    id: str
    type: ContributionType
    title: str
    description: str
    author: str
    author_contact: str
    platform: Platform
    status: ContributionStatus = ContributionStatus.SUBMITTED
    created_at: str = ""
    updated_at: str = ""
    assigned_reviewers: List[str] = None
    tutorial_id: str = ""
    language: str = "en"
    files: List[str] = None
    metadata: Dict = None

    def __post_init__(self):
        if self.created_at == "":
            self.created_at = datetime.now().isoformat()
        if self.updated_at == "":
            self.updated_at = self.created_at
        if self.assigned_reviewers is None:
            self.assigned_reviewers = []
        if self.files is None:
            self.files = []
        if self.metadata is None:
            self.metadata = {}


@dataclass
class ContributorProfile:
    username: str
    platform: Platform
    platform_id: str
    contributions_count: int = 0
    tier: str = "Contributor"
    joined_at: str = ""
    roles: List[str] = None
    specialties: List[str] = None

    def __post_init__(self):
        if self.joined_at == "":
            self.joined_at = datetime.now().isoformat()
        if self.roles is None:
            self.roles = []
        if self.specialties is None:
            self.specialties = []


class CommunityManager:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.contributions: Dict[str, Contribution] = {}
        self.contributors: Dict[str, ContributorProfile] = {}
        self.data_dir = Path("H:/rustos/documentation/tutorials/output/community")
        self.data_dir.mkdir(parents=True, exist_ok=True)
        self._load_data()

    def _load_config(self, config_path: str) -> Dict:
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        with open(config_path) as f:
            return yaml.safe_load(f)["community"]

    def _load_data(self):
        """Load contributions and contributors from disk."""
        contrib_file = self.data_dir / "contributions.json"
        if contrib_file.exists():
            with open(contrib_file) as f:
                data = json.load(f)
                for item in data:
                    item["type"] = ContributionType(item["type"])
                    item["platform"] = Platform(item["platform"])
                    item["status"] = ContributionStatus(item["status"])
                    contrib = Contribution(**item)
                    self.contributions[contrib.id] = contrib

        contrib_file = self.data_dir / "contributors.json"
        if contrib_file.exists():
            with open(contrib_file) as f:
                data = json.load(f)
                for item in data:
                    item["platform"] = Platform(item["platform"])
                    profile = ContributorProfile(**item)
                    self.contributors[profile.username] = profile

    def _save_data(self):
        """Save contributions and contributors to disk."""
        contrib_file = self.data_dir / "contributions.json"
        with open(contrib_file, "w") as f:
            json.dump([asdict(c) for c in self.contributions.values()], f, indent=2, default=str)

        contrib_file = self.data_dir / "contributors.json"
        with open(contrib_file, "w") as f:
            json.dump([asdict(c) for c in self.contributors.values()], f, indent=2, default=str)

    def submit_contribution(self, contribution: Contribution) -> str:
        """Submit a new contribution."""
        self.contributions[contribution.id] = contribution
        
        # Update contributor profile
        if contribution.author not in self.contributors:
            self.contributors[contribution.author] = ContributorProfile(
                username=contribution.author,
                platform=contribution.platform,
                platform_id=contribution.author_contact
            )
        
        self.contributors[contribution.author].contributions_count += 1
        self._update_contributor_tier(contribution.author)
        
        self._save_data()
        
        # Create GitHub issue if configured
        if self.config["contributions"]["enabled"] and Platform.GITHUB in self.config["contributions"]["platforms"]:
            self._create_github_issue(contribution)
        
        # Notify Discord if configured
        if self.config["contributions"]["enabled"] and Platform.DISCORD in self.config["contributions"]["platforms"]:
            self._notify_discord(contribution)
        
        return contribution.id

    def _update_contributor_tier(self, username: str):
        """Update contributor tier based on contribution count."""
        profile = self.contributors[username]
        count = profile.contributions_count
        
        tiers = self.config["rewards"]["tiers"]
        new_tier = "Contributor"
        for tier in reversed(tiers):
            if count >= tier["threshold"]:
                new_tier = tier["name"]
                break
        
        if new_tier != profile.tier:
            profile.tier = new_tier
            # Assign Discord role if applicable
            if Platform.DISCORD in self.config["contributions"]["platforms"]:
                self._assign_discord_role(username, new_tier)

    def _assign_discord_role(self, username: str, tier: str):
        """Assign Discord role based on tier (placeholder for bot integration)."""
        role_map = {
            "Contributor": "Tutorial Contributor",
            "Regular Contributor": "Regular Contributor",
            "Core Contributor": "Core Contributor"
        }
        role = role_map.get(tier)
        if role:
            print(f"Discord role assignment: {username} -> {role}")

    def _create_github_issue(self, contribution: Contribution):
        """Create GitHub issue for contribution."""
        repo = self.config["contributions"]["github"]["repo"]
        labels = self.config["contributions"]["github"]["labels"]
        
        issue_title = f"[{contribution.type.value}] {contribution.title}"
        issue_body = f"""
## Contribution Details
- **Type:** {contribution.type.value}
- **Author:** {contribution.author} ({contribution.platform.value})
- **Contact:** {contribution.author_contact}
- **Tutorial ID:** {contribution.tutorial_id or 'N/A'}
- **Language:** {contribution.language}

## Description
{contribution.description}

## Files
{chr(10).join(contribution.files) if contribution.files else 'None attached'}

## Metadata
```json
{json.dumps(contribution.metadata, indent=2)}
```

---
*Auto-generated from community contribution system*
"""
        
        # This would use GitHub API or CLI
        print(f"Would create GitHub issue in {repo}: {issue_title}")
        print(f"Labels: {', '.join([l for l in labels if contribution.type.value in l])}")

    def _notify_discord(self, contribution: Contribution):
        """Send Discord notification for new contribution."""
        webhook_url = os.getenv("DISCORD_WEBHOOK_URL")
        if not webhook_url:
            return
        
        embed = {
            "title": f"New Contribution: {contribution.type.value}",
            "description": contribution.title,
            "color": 0xDEA584,
            "fields": [
                {"name": "Author", "value": contribution.author, "inline": True},
                {"name": "Platform", "value": contribution.platform.value, "inline": True},
                {"name": "Tutorial", "value": contribution.tutorial_id or "General", "inline": True},
                {"name": "Language", "value": contribution.language, "inline": True},
            ],
            "footer": {"text": f"Contribution ID: {contribution.id}"},
            "timestamp": datetime.now().isoformat()
        }
        
        try:
            requests.post(webhook_url, json={"embeds": [embed]}, timeout=5)
        except:
            pass

    def review_contribution(self, contribution_id: str, reviewer: str, 
                           approved: bool, comments: str = "") -> bool:
        """Review a contribution."""
        if contribution_id not in self.contributions:
            return False
        
        contrib = self.contributions[contribution_id]
        
        if approved:
            contrib.status = ContributionStatus.APPROVED
            contrib.assigned_reviewers.append(reviewer)
        else:
            contrib.status = ContributionStatus.REJECTED
        
        contrib.updated_at = datetime.now().isoformat()
        contrib.metadata["review_comments"] = comments
        contrib.metadata["reviewed_by"] = reviewer
        contrib.metadata["reviewed_at"] = datetime.now().isoformat()
        
        self._save_data()
        
        # Notify contributor
        self._notify_contributor(contrib, approved, comments)
        
        return True

    def _notify_contributor(self, contribution: Contribution, approved: bool, comments: str):
        """Notify contributor of review result."""
        status = "approved" if approved else "rejected"
        print(f"Notification to {contribution.author}: Your contribution '{contribution.title}' was {status}")
        if comments:
            print(f"Reviewer comments: {comments}")

    def start_production(self, contribution_id: str) -> bool:
        """Move approved contribution to production."""
        if contribution_id not in self.contributions:
            return False
        
        contrib = self.contributions[contribution_id]
        if contrib.status != ContributionStatus.APPROVED:
            return False
        
        contrib.status = ContributionStatus.IN_PRODUCTION
        contrib.updated_at = datetime.now().isoformat()
        self._save_data()
        return True

    def mark_published(self, contribution_id: str, video_url: str = "") -> bool:
        """Mark contribution as published."""
        if contribution_id not in self.contributions:
            return False
        
        contrib = self.contributions[contribution_id]
        contrib.status = ContributionStatus.PUBLISHED
        contrib.updated_at = datetime.now().isoformat()
        contrib.metadata["published_url"] = video_url
        contrib.metadata["published_at"] = datetime.now().isoformat()
        
        self._save_data()
        
        # Notify contributor
        self._notify_contributor(contrib, True, f"Published at: {video_url}")
        
        return True

    def get_contributions(self, status: ContributionStatus = None, 
                         type: ContributionType = None) -> List[Contribution]:
        """Get filtered contributions."""
        results = list(self.contributions.values())
        
        if status:
            results = [c for c in results if c.status == status]
        if type:
            results = [c for c in results if c.type == type]
        
        return sorted(results, key=lambda c: c.created_at, reverse=True)

    def get_contributor_stats(self, username: str) -> Dict:
        """Get contributor statistics."""
        if username not in self.contributors:
            return {}
        
        profile = self.contributors[username]
        user_contribs = [c for c in self.contributions.values() if c.author == username]
        
        by_type = {}
        by_status = {}
        for c in user_contribs:
            by_type[c.type.value] = by_type.get(c.type.value, 0) + 1
            by_status[c.status.value] = by_status.get(c.status.value, 0) + 1
        
        return {
            "profile": asdict(profile),
            "total_contributions": len(user_contribs),
            "by_type": by_type,
            "by_status": by_status,
            "recent_contributions": [asdict(c) for c in sorted(user_contribs, key=lambda x: x.created_at, reverse=True)[:5]]
        }

    def generate_contribution_report(self, output_path: str = None) -> str:
        """Generate community contribution report."""
        if output_path is None:
            output_path = self.data_dir / f"contribution_report_{datetime.now().strftime('%Y%m%d')}.json"
        
        total = len(self.contributions)
        by_status = {}
        by_type = {}
        by_language = {}
        
        for c in self.contributions.values():
            by_status[c.status.value] = by_status.get(c.status.value, 0) + 1
            by_type[c.type.value] = by_type.get(c.type.value, 0) + 1
            by_language[c.language] = by_language.get(c.language, 0) + 1
        
        top_contributors = sorted(
            self.contributors.values(),
            key=lambda p: p.contributions_count,
            reverse=True
        )[:10]
        
        report = {
            "generated_at": datetime.now().isoformat(),
            "summary": {
                "total_contributions": total,
                "total_contributors": len(self.contributors),
                "by_status": by_status,
                "by_type": by_type,
                "by_language": by_language
            },
            "top_contributors": [
                {"username": c.username, "contributions": c.contributions_count, "tier": c.tier}
                for c in top_contributors
            ],
            "pending_review": len([c for c in self.contributions.values() if c.status == ContributionStatus.UNDER_REVIEW]),
            "in_production": len([c for c in self.contributions.values() if c.status == ContributionStatus.IN_PRODUCTION])
        }
        
        with open(output_path, "w") as f:
            json.dump(report, f, indent=2, default=str)
        
        print(f"Contribution report saved: {output_path}")
        return str(output_path)

    def export_for_github(self, output_dir: str):
        """Export contributions as GitHub issue templates."""
        output_dir = Path(output_dir)
        output_dir.mkdir(parents=True, exist_ok=True)
        
        templates = self.config["contributions"]["github"]["issue_templates"]
        
        for template in templates:
            template_path = output_dir / template
            # Create basic template structure
            content = self._generate_issue_template(template.replace(".yml", ""))
            with open(template_path, "w") as f:
                f.write(content)
        
        print(f"GitHub issue templates exported to {output_dir}")

    def _generate_issue_template(self, template_type: str) -> str:
        """Generate GitHub issue template YAML."""
        templates = {
            "tutorial-request": {
                "name": "Tutorial Request",
                "about": "Request a new tutorial topic",
                "labels": ["tutorial-request"],
                "body": [
                    {"type": "input", "id": "topic", "attributes": {"label": "Tutorial Topic", "description": "What should the tutorial cover?"}, "validations": {"required": True}},
                    {"type": "textarea", "id": "description", "attributes": {"label": "Detailed Description", "description": "Explain what you want to learn and why"}, "validations": {"required": True}},
                    {"type": "dropdown", "id": "difficulty", "attributes": {"label": "Target Difficulty", "options": ["beginner", "intermediate", "advanced", "expert"]}},
                    {"type": "input", "id": "prerequisites", "attributes": {"label": "Prerequisites", "description": "What should viewers know before watching?"}},
                    {"type": "checkboxes", "id": "contribution", "attributes": {"label": "Contribution", "options": [{"label": "I can help write the script", "required": False}, {"label": "I can record narration", "required": False}, {"label": "I can create thumbnails", "required": False}]}}
                ]
            },
            "script-improvement": {
                "name": "Script Improvement",
                "about": "Suggest improvements to existing tutorial script",
                "labels": ["script-review"],
                "body": [
                    {"type": "input", "id": "tutorial_id", "attributes": {"label": "Tutorial ID", "description": "e.g., 01-installation"}, "validations": {"required": True}},
                    {"type": "textarea", "id": "suggestion", "attributes": {"label": "Improvement Suggestion", "description": "What should be changed and why?"}, "validations": {"required": True}},
                    {"type": "dropdown", "id": "priority", "attributes": {"label": "Priority", "options": ["low", "medium", "high", "critical"]}}
                ]
            },
            "translation": {
                "name": "Translation Contribution",
                "about": "Contribute translations for subtitles or narration",
                "labels": ["translation"],
                "body": [
                    {"type": "input", "id": "tutorial_id", "attributes": {"label": "Tutorial ID", "description": "e.g., 01-installation"}, "validations": {"required": True}},
                    {"type": "dropdown", "id": "language", "attributes": {"label": "Target Language", "options": ["pt-BR", "es", "zh-CN", "ja", "de", "fr", "other"]}, "validations": {"required": True}},
                    {"type": "dropdown", "id": "type", "attributes": {"label": "Translation Type", "options": ["subtitles", "narration_script", "both"]}, "validations": {"required": True}},
                    {"type": "textarea", "id": "content", "attributes": {"label": "Translated Content", "description": "Paste your translation here or link to file"}, "validations": {"required": True}}
                ]
            },
            "voice-recording": {
                "name": "Voice Recording Contribution",
                "about": "Contribute human voice narration for a tutorial",
                "labels": ["voice-contribution"],
                "body": [
                    {"type": "input", "id": "tutorial_id", "attributes": {"label": "Tutorial ID", "description": "e.g., 01-installation"}, "validations": {"required": True}},
                    {"type": "dropdown", "id": "language", "attributes": {"label": "Language", "options": ["en", "pt-BR", "es", "zh-CN", "ja", "de", "fr"]}, "validations": {"required": True}},
                    {"type": "input", "id": "audio_link", "attributes": {"label": "Audio File Link", "description": "Link to your recording (Google Drive, Dropbox, etc.)"}, "validations": {"required": True}},
                    {"type": "textarea", "id": "notes", "attributes": {"label": "Notes", "description": "Any notes about your recording setup or preferences"}}
                ]
            }
        }
        
        template = templates.get(template_type, templates["tutorial-request"])
        
        yaml_content = f"""name: "{template['name']}"
about: "{template['about']}"
labels: {template['labels']}
body:
"""
        for field in template["body"]:
            yaml_content += f"  - type: {field['type']}\n"
            if "id" in field:
                yaml_content += f"    id: {field['id']}\n"
            yaml_content += f"    attributes:\n"
            for k, v in field["attributes"].items():
                if isinstance(v, list):
                    yaml_content += f"      {k}:\n"
                    for item in v:
                        yaml_content += f"        - {item}\n"
                else:
                    yaml_content += f"      {k}: {v}\n"
            if "validations" in field:
                yaml_content += f"    validations:\n"
                for k, v in field["validations"].items():
                    yaml_content += f"      {k}: {str(v).lower()}\n"
        
        return yaml_content


def create_contribution_templates(output_dir: str):
    """Create contribution template files."""
    manager = CommunityManager()
    manager.export_for_github(output_dir)
    
    # Create README
    readme = """# RustOS Tutorial Community Contributions

## How to Contribute

### 1. Tutorial Requests
Have an idea for a tutorial? [Open a tutorial request](https://github.com/rustos/rustos-tutorials/issues/new?template=tutorial-request.yml)

### 2. Script Reviews
Found an error or want to improve a script? [Submit a script review](https://github.com/rustos/rustos-tutorials/issues/new?template=script-improvement.yml)

### 3. Translations
Help us reach a global audience by translating subtitles or narration scripts!
- [Submit a translation](https://github.com/rustos/rustos-tutorials/issues/new?template=translation.yml)

### 4. Voice Recordings
Want to lend your voice? Record narration segments for tutorials!
- [Submit a voice recording](https://github.com/rustos/rustos-tutorials/issues/new?template=voice-recording.yml)

### 5. Thumbnail Design
Design eye-catching thumbnails for tutorials!
- [Submit a thumbnail design](https://github.com/rustos/rustos-tutorials/issues/new?template=thumbnail-design.yml)

## Contribution Tiers

| Tier | Contributions | Perks |
|------|---------------|-------|
| Contributor | 1+ | Contributor badge, Discord role |
| Regular Contributor | 5+ | Early access, Name in credits |
| Core Contributor | 20+ | Revenue share, Direct input on roadmap |

## Recognition

All contributors are credited in:
- Video descriptions
- GitHub contributors list
- Discord hall of fame
- Annual community report

## Getting Started

1. Join our [Discord](https://discord.gg/rustos) #tutorial-contributions channel
2. Check existing [issues](https://github.com/rustos/rustos-tutorials/issues)
3. Pick a contribution type above
4. Submit your contribution!

## Guidelines

- Be respectful and constructive
- Follow the existing style guides
- Test your contributions (commands, translations, recordings)
- Respond to review feedback promptly
"""
    
    with open(Path(output_dir) / "README.md", "w") as f:
        f.write(readme)
    
    print(f"Contribution templates and README created in {output_dir}")


def main():
    import argparse
    parser = argparse.ArgumentParser(description="Manage community contributions")
    parser.add_argument("--submit", nargs=5, metavar=("TYPE", "TITLE", "DESCRIPTION", "AUTHOR", "CONTACT"), help="Submit contribution")
    parser.add_argument("--review", nargs=3, metavar=("ID", "REVIEWER", "APPROVE"), help="Review contribution")
    parser.add_argument("--start-production", help="Move to production")
    parser.add_argument("--publish", nargs=2, metavar=("ID", "URL"), help="Mark as published")
    parser.add_argument("--list", action="store_true", help="List contributions")
    parser.add_argument("--status", choices=[s.value for s in ContributionStatus], help="Filter by status")
    parser.add_argument("--type", choices=[t.value for t in ContributionType], help="Filter by type")
    parser.add_argument("--stats", help="Get contributor stats")
    parser.add_argument("--report", help="Generate contribution report")
    parser.add_argument("--create-templates", help="Create GitHub issue templates")
    args = parser.parse_args()
    
    manager = CommunityManager()
    
    if args.create_templates:
        create_contribution_templates(args.create_templates)
        return
    
    if args.submit:
        ctype, title, desc, author, contact = args.submit
        contribution = Contribution(
            id=f"contrib_{datetime.now().strftime('%Y%m%d_%H%M%S')}",
            type=ContributionType(ctype),
            title=title,
            description=desc,
            author=author,
            author_contact=contact,
            platform=Platform.GITHUB
        )
        cid = manager.submit_contribution(contribution)
        print(f"Submitted contribution: {cid}")
        return
    
    if args.review:
        cid, reviewer, approve = args.review
        if manager.review_contribution(cid, reviewer, approve.lower() == "true"):
            print(f"Reviewed {cid}: {'Approved' if approve.lower() == 'true' else 'Rejected'}")
        else:
            print(f"Failed to review {cid}")
        return
    
    if args.start_production:
        if manager.start_production(args.start_production):
            print(f"Moved to production: {args.start_production}")
        else:
            print(f"Failed to start production")
        return
    
    if args.publish:
        cid, url = args.publish
        if manager.mark_published(cid, url):
            print(f"Published: {cid}")
        else:
            print(f"Failed to publish")
        return
    
    if args.list:
        status = ContributionStatus(args.status) if args.status else None
        ctype = ContributionType(args.type) if args.type else None
        contribs = manager.get_contributions(status, ctype)
        for c in contribs:
            print(f"{c.id} | {c.type.value} | {c.status.value} | {c.title} | {c.author}")
        return
    
    if args.stats:
        stats = manager.get_contributor_stats(args.stats)
        print(json.dumps(stats, indent=2, default=str))
        return
    
    if args.report:
        manager.generate_contribution_report(args.report)
        return
    
    print("No action specified. Use --help for options.")


if __name__ == "__main__":
    main()