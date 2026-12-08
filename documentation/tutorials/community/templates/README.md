# Community Contribution Templates

This directory contains GitHub issue templates and contribution guides for community members.

## Templates

| Template | Purpose |
|----------|---------|
| `tutorial-request.yml` | Request new tutorial topics |
| `script-improvement.yml` | Suggest improvements to existing scripts |
| `translation.yml` | Contribute translations for subtitles/narration |
| `voice-recording.yml` | Submit human voice recordings |
| `thumbnail-design.yml` | Contribute custom thumbnail designs |

## Generating Templates

```bash
python community/contribution_manager.py --create-templates community/templates
```

## Contribution Workflow

1. **Submit**: Community member creates issue from template
2. **Triage**: Maintainers review and label (tutorial-request, script-review, etc.)
3. **Assign**: Issue assigned to reviewers (2 required approvals)
4. **Review**: Reviewers provide feedback via issue comments
5. **Approve**: Contribution approved → moves to production
6. **Produce**: Content integrated into pipeline
7. **Publish**: Video published, contributor credited
8. **Reward**: Contributor tier updated based on contributions

## Contributor Tiers

| Tier | Threshold | Perks |
|------|-----------|-------|
| Contributor | 1+ | Badge, Discord role |
| Regular Contributor | 5+ | Early access, Name in credits |
| Core Contributor | 20+ | Revenue share, Roadmap input |

## Recognition

All contributors receive:
- Credit in video description
- GitHub contributors list
- Discord hall of fame
- Annual community report mention

## Guidelines

- Be respectful and constructive
- Follow existing style guides
- Test contributions (commands, translations, recordings)
- Respond to review feedback promptly
- One contribution per issue for clear tracking