"""Ordered, explicit serial markers used by the acceptance harness.

The boot/access patterns only locate a place to interact with the guest. Gate G4
is not satisfied until the guest executes a command and emits SHELL_OK. G5/G6
use similarly explicit markers emitted only after checks succeed in the guest.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Dict, Mapping, Optional, Tuple

GATE_STAGES: Dict[str, Tuple[str, ...]] = {
    "G4": ("boot", "access", "shell"),
    "G5": ("boot", "access", "shell", "runit", "dhcp"),
    "G6": (
        "boot",
        "access",
        "shell",
        "runit",
        "dhcp",
        "xbps_install",
        "xbps_remove",
    ),
}

DEFAULT_PATTERNS: Dict[str, str] = {
    # This is boot evidence, never sufficient evidence of a shell by itself.
    # An initramfs device discovery line also proves the kernel/initramfs ran;
    # minimal live images may suppress all earlier kernel log messages.
    "boot": r"(?i)(?:Linux version\s|Booting Linux|Starting kernel|Unpacking initramfs|Found ISO device:\s*/dev/)",
    # login: or a prompt at the beginning of a serial line. The active SHELL_OK
    # probe below prevents this deliberately broad interaction pattern passing G4.
    "access": r"(?m)^[^\n]*?(?:[^\n]*login:[^\n]*|(?:[A-Za-z0-9_.-]+@[^\n#$]*[#$]|~ [#$]|/ [#$]|[#$])(?:[ \t][^\n]*)?[ \t]*)$",
    "shell": r"(?m)^RUSTOS_QEMU_G4_SHELL_OK[ \t]*$",
    "runit": r"(?m)^RUSTOS_QEMU_G5_RUNIT_OK[ \t]*$",
    "dhcp": r"(?m)^RUSTOS_QEMU_G5_DHCP_OK[ \t]*$",
    "xbps_install": r"(?m)^RUSTOS_QEMU_G6_XBPS_INSTALL_OK[ \t]*$",
    "xbps_remove": r"(?m)^RUSTOS_QEMU_G6_XBPS_REMOVE_OK[ \t]*$",
}

CONTROL_PATTERNS: Dict[str, str] = {
    # Pattern used during the interactive run (login or a prompt with nothing
    # after it on the same line). Kept narrower than final-log access.
    "interaction_access": r"(?m)^[^\n]*?(?:[^\n]*login:[ \t]*|(?:[A-Za-z0-9_.-]+@[^\n#$]*[#$]|~ [#$]|/ [#$]|[#$]))[ \t]*$",
    "login_prompt": r"(?m)^[^\n]*login:[ \t]*$",
    "password_prompt": r"(?im)^[^\n]*password:[ \t]*$",
    "shell_prompt": r"(?m)^[^\n]*[#$][ \t]*$",
}

FATAL_PATTERNS: Dict[str, str] = {
    "kernel_panic": r"(?i)(?:kernel\s+panic|not syncing:\s*attempted to kill init)",
    "guest_failure": r"(?m)^RUSTOS_QEMU_[A-Z0-9_]+_FAIL[ \t]*$",
}

# Deliberately checked independently of success markers: even a forged or stale
# pair of install/remove markers cannot make a dry-run log pass G6.
DRY_RUN_PATTERN = (
    r"(?i)(?:dry[- ]?run|simulation\s+mode|"
    r"xbps-(?:install|remove)[^\n]*(?:^|\s)-n(?:\s|$))"
)

_ANSI_ESCAPE = re.compile(r"(?:\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07]*(?:\x07|\x1b\\))")


def normalize(content: str) -> str:
    """Remove terminal escapes and normalize serial CRLF/lone CR line endings."""
    content = _ANSI_ESCAPE.sub("", content)
    return content.replace("\r\n", "\n").replace("\r", "\n")


@dataclass(frozen=True)
class MarkerMatch:
    name: str
    start: int
    end: int
    excerpt: str

    def as_dict(self) -> dict:
        return {
            "name": self.name,
            "start": self.start,
            "end": self.end,
            "excerpt": self.excerpt,
        }


@dataclass
class ScanResult:
    gate: str
    matches: Dict[str, MarkerMatch]
    missing: list[str]
    out_of_order: list[str]
    fatal: Dict[str, MarkerMatch]
    dry_run: bool = False

    @property
    def ok(self) -> bool:
        return not (self.missing or self.out_of_order or self.fatal or self.dry_run)

    def as_dict(self) -> dict:
        return {
            "gate": self.gate,
            "ok": self.ok,
            "matches": {name: match.as_dict() for name, match in self.matches.items()},
            "missing": self.missing,
            "out_of_order": self.out_of_order,
            "fatal": {name: match.as_dict() for name, match in self.fatal.items()},
            "dry_run": self.dry_run,
        }


def _match(name: str, regex: re.Pattern[str], content: str) -> Optional[MarkerMatch]:
    found = regex.search(content)
    if not found:
        return None
    excerpt = found.group(0).strip()
    if len(excerpt) > 200:
        excerpt = excerpt[:197] + "..."
    return MarkerMatch(name, found.start(), found.end(), excerpt)


def compile_pattern(name: str, overrides: Mapping[str, str] | None = None) -> re.Pattern[str]:
    patterns = dict(DEFAULT_PATTERNS)
    patterns.update(CONTROL_PATTERNS)
    patterns.update(FATAL_PATTERNS)
    patterns["dry_run"] = DRY_RUN_PATTERN
    if overrides and name in overrides:
        return re.compile(overrides[name])
    if name not in patterns:
        raise KeyError(f"unknown marker: {name}")
    return re.compile(patterns[name])


def scan_log(
    content: str,
    gate: str = "G4",
    overrides: Mapping[str, str] | None = None,
) -> ScanResult:
    """Validate all required markers and their order in a serial transcript."""
    gate = gate.upper()
    if gate not in GATE_STAGES:
        raise ValueError(f"unsupported gate {gate!r}; choose G4, G5, or G6")
    text = normalize(content)
    patterns = dict(DEFAULT_PATTERNS)
    if overrides:
        unknown = set(overrides) - set(patterns) - set(CONTROL_PATTERNS) - set(FATAL_PATTERNS)
        if unknown:
            raise ValueError(f"unknown marker override(s): {', '.join(sorted(unknown))}")
        patterns.update(overrides)

    matches: Dict[str, MarkerMatch] = {}
    missing: list[str] = []
    out_of_order: list[str] = []
    previous_name: Optional[str] = None
    previous_end = -1
    for name in GATE_STAGES[gate]:
        found = _match(name, re.compile(patterns[name]), text)
        if found is None:
            missing.append(name)
            continue
        matches[name] = found
        if found.start < previous_end:
            out_of_order.append(f"{name} occurs before {previous_name} completes")
        previous_name = name
        previous_end = found.end

    fatal: Dict[str, MarkerMatch] = {}
    for name, pattern in FATAL_PATTERNS.items():
        if overrides and name in overrides:
            pattern = overrides[name]
        found = _match(name, re.compile(pattern), text)
        if found:
            fatal[name] = found
    dry_run = gate == "G6" and bool(re.search(DRY_RUN_PATTERN, text))
    return ScanResult(gate, matches, missing, out_of_order, fatal, dry_run)
