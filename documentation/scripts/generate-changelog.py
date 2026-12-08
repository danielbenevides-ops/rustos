#!/usr/bin/env python3
"""
generate-changelog.py - Advanced changelog generator for RUSTOS

Generates changelogs from git history with support for:
- Conventional commits parsing
- Multiple output formats (Markdown, HTML, JSON)
- Component categorization
- Contributor statistics
- Release notes generation
- GitHub/GitLab integration
"""

import argparse
import json
import os
import re
import subprocess
import sys
from collections import defaultdict
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import List, Optional, Dict, Any


@dataclass
class Commit:
    hash: str
    subject: str
    author: str
    date: str
    type: str = ""
    scope: str = ""
    description: str = ""
    breaking: bool = False
    body: str = ""
    footer: str = ""

    def __post_init__(self):
        self._parse_conventional()

    def _parse_conventional(self):
        # Parse conventional commit format: type(scope): description
        pattern = r'^(\w+)(\(([^)]+)\))?(!)?: (.+)$'
        match = re.match(pattern, self.subject.strip())
        if match:
            self.type = match.group(1).lower()
            self.scope = match.group(3) or ""
            self.breaking = bool(match.group(4))
            self.description = match.group(5).strip()
        else:
            # Fallback: try to guess type from keywords
            self.type = "other"
            self.description = self.subject.strip()


@dataclass
class ChangelogConfig:
    version: str
    previous_version: str = ""
    repo_url: str = ""
    output_format: str = "markdown"
    include_stats: bool = True
    include_contributors: bool = True
    include_components: bool = True
    group_by_component: bool = False
    template: str = "default"


class ChangelogGenerator:
    CATEGORY_ORDER = [
        ("feat", "Features", "🚀"),
        ("fix", "Bug Fixes", "🐛"),
        ("perf", "Performance", "⚡"),
        ("refactor", "Refactoring", "♻️"),
        ("docs", "Documentation", "📚"),
        ("test", "Tests", "✅"),
        ("build", "Build System", "🔨"),
        ("ci", "CI/CD", "🤖"),
        ("chore", "Maintenance", "🔧"),
        ("style", "Code Style", "💄"),
        ("revert", "Reverts", "⏪"),
        ("other", "Other Changes", "📝"),
    ]

    TYPE_EMOJI = {t: e for t, _, e in CATEGORY_ORDER}

    def __init__(self, config: ChangelogConfig):
        self.config = config
        self.commits: List[Commit] = []
        self.repo_root = self._get_repo_root()

    def _get_repo_root(self) -> Path:
        try:
            root = subprocess.run(
                ["git", "rev-parse", "--show-toplevel"],
                capture_output=True, text=True, check=True
            ).stdout.strip()
            return Path(root)
        except subprocess.CalledProcessError:
            return Path.cwd()

    def _get_repo_url(self) -> str:
        try:
            url = subprocess.run(
                ["git", "config", "--get", "remote.origin.url"],
                capture_output=True, text=True, check=True
            ).stdout.strip()
            # Normalize to HTTPS GitHub URL
            url = url.replace(".git", "")
            url = url.replace("git@github.com:", "https://github.com/")
            url = url.replace("ssh://git@github.com/", "https://github.com/")
            return url
        except subprocess.CalledProcessError:
            return ""

    def load_commits(self) -> List[Commit]:
        """Load commits from git history."""
        if self.config.previous_version:
            commit_range = f"{self.config.previous_version}..HEAD"
        else:
            commit_range = "HEAD"

        try:
            result = subprocess.run(
                ["git", "log", "--pretty=format:%H|%s|%an|%ad|%b", "--date=short", commit_range, "--reverse"],
                capture_output=True, text=True, check=True, cwd=self.repo_root
            )
        except subprocess.CalledProcessError as e:
            print(f"Error getting git log: {e}", file=sys.stderr)
            return []

        commits = []
        for line in result.stdout.strip().split('\n'):
            if not line:
                continue
            parts = line.split('|', 4)
            if len(parts) >= 4:
                commit = Commit(
                    hash=parts[0][:8],
                    subject=parts[1],
                    author=parts[2],
                    date=parts[3],
                    body=parts[4] if len(parts) > 4 else ""
                )
                commits.append(commit)

        self.commits = commits
        return commits

    def categorize_commits(self) -> Dict[str, List[Commit]]:
        """Group commits by type."""
        categories = defaultdict(list)
        for commit in self.commits:
            categories[commit.type].append(commit)
        return dict(categories)

    def get_contributors(self) -> Dict[str, int]:
        """Get contributor statistics."""
        contributors = defaultdict(int)
        for commit in self.commits:
            contributors[commit.author] += 1
        return dict(sorted(contributors.items(), key=lambda x: -x[1]))

    def get_components(self) -> Dict[str, int]:
        """Get component statistics from scopes."""
        components = defaultdict(int)
        for commit in self.commits:
            if commit.scope:
                components[commit.scope] += 1
            else:
                # Try to infer from subject
                for keyword in ['xbps', 'runit', 'udev', 'kernel', 'mkiso', 'installer', 'desktop', 'docs', 'ci', 'scripts']:
                    if keyword in commit.subject.lower():
                        components[keyword] += 1
                        break
        return dict(sorted(components.items(), key=lambda x: -x[1]))

    def generate_markdown(self) -> str:
        """Generate Markdown changelog."""
        lines = []

        # Header
        lines.append(f"# Changelog")
        lines.append("")
        lines.append(f"## [{self.config.version}] - {datetime.now().strftime('%Y-%m-%d')}")
        lines.append("")

        # Statistics
        if self.config.include_stats:
            total = len(self.commits)
            authors = len(self.get_contributors())
            prev = self.config.previous_version or "initial release"
            lines.append(f"> **{total} commits** by **{authors} contributors** since {prev}")
            lines.append("")

        # Categories
        categories = self.categorize_commits()

        for type_key, type_name, emoji in self.CATEGORY_ORDER:
            if type_key not in categories:
                continue

            commits = categories[type_key]
            lines.append(f"### {emoji} {type_name}")
            lines.append("")

            for commit in commits:
                # Format commit line
                scope_part = f"**{commit.scope}**: " if commit.scope else ""
                breaking = " **BREAKING**" if commit.breaking else ""
                line = f"- {scope_part}{commit.description}{breaking} ([`{commit.hash}`]({self.config.repo_url}/commit/{commit.hash}))"
                lines.append(line)

                # Add body if present
                if commit.body.strip():
                    for body_line in commit.body.strip().split('\n'):
                        if body_line.strip():
                            lines.append(f"  {body_line.strip()}")

            lines.append("")

        # Contributors
        if self.config.include_contributors:
            lines.append("## Contributors")
            lines.append("")
            for author, count in self.get_contributors().items():
                lines.append(f"- {author} ({count} commit{'s' if count > 1 else ''})")
            lines.append("")

        # Components
        if self.config.include_components:
            lines.append("## Components Affected")
            lines.append("")
            for component, count in self.get_components().items():
                lines.append(f"- {component} ({count} commit{'s' if count > 1 else ''})")
            lines.append("")

        return "\n".join(lines)

    def generate_short_markdown(self) -> str:
        """Generate short release notes."""
        lines = []
        categories = self.categorize_commits()

        lines.append(f"# RUSTOS {self.config.version} Release Notes")
        lines.append("")
        lines.append(f"Released: {datetime.now().strftime('%Y-%m-%d')}")
        lines.append("")

        # Only major categories
        for type_key, type_name, emoji in [("feat", "New Features", "🚀"), ("fix", "Bug Fixes", "🐛"), ("perf", "Performance", "⚡")]:
            if type_key not in categories:
                continue
            commits = categories[type_key]
            lines.append(f"## {emoji} {type_name}")
            lines.append("")
            for commit in commits:
                scope_part = f"**{commit.scope}**: " if commit.scope else ""
                lines.append(f"- {scope_part}{commit.description}")
            lines.append("")

        lines.append("## Contributors")
        lines.append("")
        for author, count in self.get_contributors().items():
            lines.append(f"- {author} ({count})")
        lines.append("")

        return "\n".join(lines)

    def generate_json(self) -> str:
        """Generate JSON changelog."""
        data = {
            "version": self.config.version,
            "date": datetime.now().isoformat(),
            "previous_version": self.config.previous_version,
            "total_commits": len(self.commits),
            "contributors": self.get_contributors(),
            "components": self.get_components(),
            "categories": {}
        }

        categories = self.categorize_commits()
        for type_key, type_name, emoji in self.CATEGORY_ORDER:
            if type_key in categories:
                data["categories"][type_key] = {
                    "name": type_name,
                    "emoji": emoji,
                    "commits": [
                        {
                            "hash": c.hash,
                            "subject": c.subject,
                            "type": c.type,
                            "scope": c.scope,
                            "description": c.description,
                            "breaking": c.breaking,
                            "author": c.author,
                            "date": c.date,
                            "url": f"{self.config.repo_url}/commit/{c.hash}"
                        }
                        for c in categories[type_key]
                    ]
                }

        return json.dumps(data, indent=2)

    def generate_html(self) -> str:
        """Generate HTML changelog."""
        md = self.generate_markdown()
        # Simple markdown to HTML conversion
        html = md.replace("# ", "<h1>").replace("\n# ", "</h1>\n<h1>") \
                 .replace("## ", "<h2>").replace("\n## ", "</h2>\n<h2>") \
                 .replace("### ", "<h3>").replace("\n### ", "</h3>\n<h3>") \
                 .replace("**", "<strong>").replace("__", "<strong>") \
                 .replace("`", "<code>") \
                 .replace("\n", "<br>\n")
        return f"""<!DOCTYPE html>
<html>
<head>
    <title>RUSTOS {self.config.version} Changelog</title>
    <style>
        body {{ font-family: system-ui, sans-serif; max-width: 800px; margin: 2em auto; padding: 0 1em; }}
        h1 {{ color: #1a1a2e; border-bottom: 2px solid #0078D4; padding-bottom: 0.5em; }}
        h2 {{ color: #16213e; margin-top: 2em; }}
        h3 {{ color: #0f3460; }}
        code {{ background: #f4f4f4; padding: 0.2em 0.4em; border-radius: 3px; }}
        a {{ color: #0078D4; }}
        ul {{ line-height: 1.6; }}
        .emoji {{ font-size: 1.2em; }}
    </style>
</head>
<body>
{html}
</body>
</html>"""

    def write_output(self, content: str, filepath: Path):
        """Write output to file."""
        filepath.parent.mkdir(parents=True, exist_ok=True)
        filepath.write_text(content, encoding='utf-8')
        print(f"Written: {filepath}")


def find_previous_version() -> str:
    """Find the previous version tag."""
    try:
        result = subprocess.run(
            ["git", "tag", "--sort=-v:refname"],
            capture_output=True, text=True, check=True
        )
        tags = result.stdout.strip().split('\n')
        for tag in tags:
            if re.match(r'^\d{4}\.\d{2}(\.\d+)?$', tag.strip()):
                return tag.strip()
    except subprocess.CalledProcessError:
        pass
    return ""


def main():
    parser = argparse.ArgumentParser(
        description="Generate changelog from git history",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  %(prog)s                          # Auto-detect version, output to CHANGELOG.md
  %(prog)s 2026.12                  # Specific version
  %(prog)s --format json            # JSON output
  %(prog)s --short                  # Short release notes
  %(prog)s --from 2026.10 --to 2026.12  # Custom range
        """
    )

    parser.add_argument("version", nargs="?", help="Version string (default: YYYY.MM)")
    parser.add_argument("-o", "--output", help="Output file (default: CHANGELOG.md)")
    parser.add_argument("--format", choices=["markdown", "html", "json"], default="markdown",
                        help="Output format")
    parser.add_argument("--short", action="store_true", help="Generate short release notes")
    parser.add_argument("--from", dest="from_version", help="Start version/tag")
    parser.add_argument("--to", dest="to_version", help="End version/tag (default: HEAD)")
    parser.add_argument("--repo-url", help="Repository URL for commit links")
    parser.add_argument("--no-stats", action="store_true", help="Disable statistics")
    parser.add_argument("--no-contributors", action="store_true", help="Disable contributor list")
    parser.add_argument("--no-components", action="store_true", help="Disable component breakdown")
    parser.add_argument("--template", choices=["default", "keepachangelog"], default="default",
                        help="Changelog template style")

    args = parser.parse_args()

    # Determine version
    version = args.version or datetime.now().strftime("%Y.%m")

    # Determine previous version
    previous_version = args.from_version or find_previous_version()

    # Determine repo URL
    repo_url = args.repo_url
    if not repo_url:
        try:
            result = subprocess.run(
                ["git", "config", "--get", "remote.origin.url"],
                capture_output=True, text=True, check=True
            )
            repo_url = result.stdout.strip().replace(".git", "")
            repo_url = repo_url.replace("git@github.com:", "https://github.com/")
        except subprocess.CalledProcessError:
            repo_url = "https://github.com/rustos/rustos"

    # Create config
    config = ChangelogConfig(
        version=version,
        previous_version=previous_version,
        repo_url=repo_url,
        output_format=args.format,
        include_stats=not args.no_stats,
        include_contributors=not args.no_contributors,
        include_components=not args.no_components,
    )

    # Generate
    generator = ChangelogGenerator(config)
    generator.load_commits()

    if not generator.commits:
        print("No commits found in range", file=sys.stderr)
        sys.exit(1)

    # Generate content
    if args.short:
        content = generator.generate_short_markdown()
    elif args.format == "json":
        content = generator.generate_json()
    elif args.format == "html":
        content = generator.generate_html()
    else:
        content = generator.generate_markdown()

    # Determine output file
    if args.output:
        output_file = Path(args.output)
    elif args.short:
        output_file = Path(f"RELEASE-NOTES-{version}.md")
    elif args.format == "html":
        output_file = Path(f"CHANGELOG-{version}.html")
    elif args.format == "json":
        output_file = Path(f"CHANGELOG-{version}.json")
    else:
        output_file = Path("CHANGELOG.md")

    generator.write_output(content, output_file)

    # Also write short version if not already short
    if not args.short and args.format == "markdown":
        short_content = generator.generate_short_markdown()
        short_file = Path(f"RELEASE-NOTES-{version}.md")
        generator.write_output(short_content, short_file)

    print(f"\nDone! Generated changelog for version {version}")


if __name__ == "__main__":
    main()