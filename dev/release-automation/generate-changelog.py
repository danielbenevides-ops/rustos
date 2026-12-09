#!/usr/bin/env python3
"""
rustOS Changelog Generator
Generates CHANGELOG.md from git history following Keep a Changelog format
"""

import argparse
import subprocess
import sys
import re
from datetime import datetime
from pathlib import Path
from typing import List, Dict, Optional, Tuple
from collections import defaultdict


class ChangelogGenerator:
    def __init__(self, repo_path: Path, config: Dict):
        self.repo_path = repo_path
        self.config = config
        self.type_order = config.get('type_order', [
            'feat', 'fix', 'security', 'perf', 'refactor', 'deps',
            'build', 'ci', 'docs', 'test', 'chore', 'style', 'revert'
        ])
        self.type_labels = config.get('type_labels', {
            'feat': '### Added',
            'fix': '### Fixed',
            'security': '### Security',
            'perf': '### Performance',
            'refactor': '### Changed',
            'deps': '### Dependencies',
            'build': '### Build',
            'ci': '### CI',
            'docs': '### Documentation',
            'test': '### Tests',
            'chore': '### Maintenance',
            'style': '### Style',
            'revert': '### Reverted'
        })
        self.scope_map = config.get('scope_map', {})

    def run_git(self, args: List[str]) -> str:
        """Run git command and return output."""
        result = subprocess.run(
            ['git'] + args,
            cwd=self.repo_path,
            capture_output=True,
            text=True,
            check=True
        )
        return result.stdout.strip()

    def get_tags(self) -> List[str]:
        """Get all version tags sorted by version."""
        output = self.run_git(['tag', '-l', 'v*', '--sort=-v:refname'])
        return output.split('\n') if output else []

    def get_commits(self, since: str = '', until: str = 'HEAD') -> List[Dict]:
        """Get commits between tags."""
        range_spec = f'{since}..{until}' if since else until
        format_str = '%H|%s|%b|%an|%ae|%ad|%s'
        output = self.run_git([
            'log', range_spec,
            '--pretty=format:' + format_str,
            '--date=short',
            '--no-merges'
        ])

        commits = []
        for line in output.split('\n'):
            if not line:
                continue
            parts = line.split('|', 5)
            if len(parts) >= 6:
                commit_hash, subject, body, author, email, date = parts
                commits.append({
                    'hash': commit_hash[:8],
                    'subject': subject,
                    'body': body,
                    'author': author,
                    'email': email,
                    'date': date,
                    'full_message': subject + ('\n\n' + body if body else '')
                })
        return commits

    def parse_conventional_commit(self, message: str) -> Optional[Dict]:
        """Parse conventional commit message."""
        # Pattern: type(scope): description
        pattern = r'^(?P<type>feat|fix|docs|style|refactor|perf|test|chore|build|ci|revert|security|deps|release)(\((?P<scope>[^)]+)\))?(?P<breaking>!)?: (?P<description>.+)$'
        match = re.match(pattern, message.strip())
        if match:
            return match.groupdict()
        return None

    def categorize_commits(self, commits: List[Dict]) -> Dict[str, List[Dict]]:
        """Categorize commits by type."""
        categorized = defaultdict(list)
        for commit in commits:
            parsed = self.parse_conventional_commit(commit['subject'])
            if parsed:
                commit_type = parsed['type']
                commit['parsed'] = parsed
                categorized[commit_type].append(commit)
            else:
                # Non-conventional commit
                commit['parsed'] = {
                    'type': 'chore',
                    'scope': None,
                    'breaking': None,
                    'description': commit['subject']
                }
                categorized['chore'].append(commit)
        return categorized

    def format_commit(self, commit: Dict) -> str:
        """Format a single commit for changelog."""
        parsed = commit['parsed']
        description = parsed['description']
        scope = parsed['scope']
        hash_short = commit['hash']
        author = commit['author']

        # Add scope if present
        if scope:
            description = f"**{scope}:** {description}"

        # Add commit hash link
        if self.config.get('commit_links', True):
            description += f" ([`{hash_short}`](https://github.com/rustos/rustos/commit/{commit['hash']}))"

        # Add author if configured
        if self.config.get('author_format'):
            description += f" ({author})"

        return f"- {description}"

    def generate_version_section(self, version: str, date: str, categorized: Dict, breaking: List[Dict]) -> str:
        """Generate changelog section for a version."""
        lines = []

        # Version header
        if self.config.get('version_template'):
            lines.append(self.config['version_template'].format(version=version, date=date))
        else:
            lines.append(f"## [{version}] - {date}")

        # Breaking changes
        if breaking and self.config.get('breaking_changes', True):
            lines.append(self.config.get('breaking_label', '### ⚠ BREAKING CHANGES'))
            for commit in breaking:
                lines.append(self.format_commit(commit))
            lines.append('')

        # Regular changes by type
        for commit_type in self.type_order:
            if commit_type not in categorized:
                continue
            commits = categorized[commit_type]
            if not commits:
                continue

            label = self.type_labels.get(commit_type, f'### {commit_type.title()}')
            lines.append(label)
            for commit in commits:
                lines.append(self.format_commit(commit))
            lines.append('')

        return '\n'.join(lines).rstrip()

    def generate_unreleased(self, categorized: Dict, breaking: List[Dict]) -> str:
        """Generate unreleased section."""
        lines = [self.config.get('unreleased_label', '## [Unreleased]'), '']

        if breaking and self.config.get('breaking_changes', True):
            lines.append(self.config.get('breaking_label', '### ⚠ BREAKING CHANGES'))
            for commit in breaking:
                lines.append(self.format_commit(commit))
            lines.append('')

        for commit_type in self.type_order:
            if commit_type not in categorized:
                continue
            commits = categorized[commit_type]
            if not commits:
                continue

            label = self.type_labels.get(commit_type, f'### {commit_type.title()}')
            lines.append(label)
            for commit in commits:
                lines.append(self.format_commit(commit))
            lines.append('')

        return '\n'.join(lines).rstrip()

    def get_tag_date(self, tag: str) -> str:
        """Get tag date."""
        try:
            output = self.run_git(['log', '-1', '--format=%ad', '--date=short', tag])
            return output
        except:
            return datetime.now().strftime('%Y-%m-%d')

    def generate(self, from_tag: str = '', to_tag: str = 'HEAD', output_file: str = 'CHANGELOG.md') -> str:
        """Generate full changelog."""
        tags = self.get_tags()

        # Determine version range
        if from_tag:
            if from_tag not in tags:
                print(f"Warning: tag {from_tag} not found")
            start_idx = tags.index(from_tag) if from_tag in tags else 0
        else:
            start_idx = 0

        # Build changelog
        output_lines = []

        # Header
        output_lines.append(self.config.get('header', '# Changelog\n\nAll notable changes to this project will be documented in this file.\n\nThe format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),\nand this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).\n'))

        # Unreleased section
        if self.config.get('unreleased', True):
            commits = self.get_commits(tags[0] if tags else '', to_tag)
            categorized = self.categorize_commits(commits)
            breaking = [c for c in commits if c['parsed'].get('breaking')]
            output_lines.append(self.generate_unreleased(categorized, breaking))
            output_lines.append('')

        # Version sections
        for i, tag in enumerate(tags[start_idx:], start=start_idx):
            if i == 0:
                since = ''
            else:
                since = tags[i - 1]

            until = tag
            commits = self.get_commits(since, until)
            if not commits:
                continue

            categorized = self.categorize_commits(commits)
            breaking = [c for c in commits if c['parsed'].get('breaking')]

            version = tag.lstrip('v')
            date = self.get_tag_date(tag)

            section = self.generate_version_section(version, date, categorized, breaking)
            output_lines.append(section)
            output_lines.append('')

        # Footer
        if self.config.get('footnotes'):
            for footnote in self.config['footnotes']:
                output_lines.append(footnote.format(
                    compare_url=f"https://github.com/rustos/rustos/compare/v{version}...v{tags[start_idx].lstrip('v')}" if tags else ""
                ))

        changelog = '\n'.join(output_lines).rstrip() + '\n'

        # Write to file
        output_path = self.repo_path / output_file
        output_path.write_text(changelog)
        print(f"Changelog written to {output_path}")

        return changelog


def load_config(config_file: Path) -> Dict:
    """Load configuration from TOML file."""
    import tomli
    if config_file.exists():
        with open(config_file, 'rb') as f:
            return tomli.load(f).get('changelog', {})
    return {}


def main():
    parser = argparse.ArgumentParser(description='Generate CHANGELOG.md from git history')
    parser.add_argument('--repo', default='.', help='Repository path')
    parser.add_argument('--config', help='Config file (cargo-release.toml)')
    parser.add_argument('--from-tag', help='Start tag')
    parser.add_argument('--to-tag', default='HEAD', help='End tag')
    parser.add_argument('--output', default='CHANGELOG.md', help='Output file')
    parser.add_argument('--header', help='Custom header')
    parser.add_argument('--unreleased', action='store_true', default=True, help='Include unreleased section')
    parser.add_argument('--no-unreleased', action='store_false', dest='unreleased', help='Skip unreleased section')

    args = parser.parse_args()

    repo_path = Path(args.repo).resolve()

    # Load config
    config = {}
    if args.config:
        config = load_config(Path(args.config))
    else:
        # Try default location
        default_config = repo_path / 'cargo-release.toml'
        if default_config.exists():
            config = load_config(default_config)

    # Override with CLI args
    if args.header:
        config['header'] = args.header
    config['unreleased'] = args.unreleased

    generator = ChangelogGenerator(repo_path, config)
    generator.generate(args.from_tag, args.to_tag, args.output)


if __name__ == '__main__':
    main()