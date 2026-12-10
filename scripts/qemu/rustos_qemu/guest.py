"""Guest-side checks. Success tokens are printed only after real checks pass."""

from __future__ import annotations

import re
import shlex

from .config import ConfigurationError


def gate_level(gate: str) -> int:
    try:
        level = int(gate.upper().removeprefix("G"))
    except ValueError as exc:
        raise ConfigurationError(f"invalid gate: {gate}") from exc
    if level not in {4, 5, 6}:
        raise ConfigurationError("gate must be G4, G5, or G6")
    return level


def build_guest_script(
    gate: str,
    *,
    xbps_package: str | None = None,
    xbps_repository: str | None = None,
) -> str:
    level = gate_level(gate)
    if level == 6:
        if not xbps_package or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9+_.-]*", xbps_package):
            raise ConfigurationError(
                "G6 requires --xbps-package with a package name (not an option)"
            )
        if not xbps_repository:
            raise ConfigurationError("G6 requires --xbps-repository; no host/default root is used")

    lines = [
        "# Marker text is split from its argument so echoed input cannot satisfy a marker.",
        "_rq_marker() { printf 'RUSTOS_QEMU_%s\\n' \"$1\"; }",
        "_rq_fail() { _rq_marker \"$1_FAIL\"; exit 1; }",
        "_rq_marker G4_SHELL_OK",
    ]
    if level >= 5:
        lines.extend(
            [
                "command -v pidof >/dev/null 2>&1 || _rq_fail G5_RUNIT",
                "_rq_runit_pid=$(pidof runsvdir 2>/dev/null)",
                "[ -n \"$_rq_runit_pid\" ] || _rq_fail G5_RUNIT",
                "_rq_marker G5_RUNIT_OK",
                "command -v ip >/dev/null 2>&1 || _rq_fail G5_DHCP",
                "command -v grep >/dev/null 2>&1 || _rq_fail G5_DHCP",
                "_rq_dhcp_pid=$(pidof dhcpcd 2>/dev/null)",
                "if [ -z \"$_rq_dhcp_pid\" ]; then _rq_dhcp_pid=$(pidof dhclient 2>/dev/null); fi",
                "if [ -z \"$_rq_dhcp_pid\" ]; then _rq_dhcp_pid=$(pidof udhcpc 2>/dev/null); fi",
                "[ -n \"$_rq_dhcp_pid\" ] || _rq_fail G5_DHCP",
                "ip -4 addr show scope global 2>/dev/null | grep -q 'inet ' || _rq_fail G5_DHCP",
                "ip -4 route show 2>/dev/null | grep -q '^default ' || _rq_fail G5_DHCP",
                "_rq_marker G5_DHCP_OK",
            ]
        )
    if level == 6:
        package = shlex.quote(xbps_package or "")
        repository = shlex.quote(xbps_repository or "")
        lines.extend(
            [
                "command -v xbps-install >/dev/null 2>&1 || _rq_fail G6_XBPS_INSTALL",
                "command -v xbps-query >/dev/null 2>&1 || _rq_fail G6_XBPS_INSTALL",
                "command -v xbps-remove >/dev/null 2>&1 || _rq_fail G6_XBPS_REMOVE",
                "umask 077",
                "_rq_root=\"/tmp/rustos-qemu-xbps-$$\"",
                "[ ! -e \"$_rq_root\" ] || _rq_fail G6_XBPS_ROOT",
                "mkdir -p \"$_rq_root\" || _rq_fail G6_XBPS_ROOT",
                # Installation uses a new isolated root inside the guest.
                # Local fixture repositories may be unsigned. This only relaxes
                # signature policy for the isolated root, never for the live root.
                f"XBPS_ALLOW_UNSIGNED=1 xbps-install -r \"$_rq_root\" -R {repository} -y {package} || _rq_fail G6_XBPS_INSTALL",
                f"XBPS_ALLOW_UNSIGNED=1 xbps-query -r \"$_rq_root\" -S {package} >/dev/null 2>&1 || _rq_fail G6_XBPS_INSTALL",
                "_rq_marker G6_XBPS_INSTALL_OK",
                f"XBPS_ALLOW_UNSIGNED=1 xbps-remove -r \"$_rq_root\" -y {package} || _rq_fail G6_XBPS_REMOVE",
                f"if XBPS_ALLOW_UNSIGNED=1 xbps-query -r \"$_rq_root\" -S {package} >/dev/null 2>&1; then _rq_fail G6_XBPS_REMOVE; else _rq_query_rc=$?; fi",
                # Upstream XBPS returns 2 for a missing installed package.
                "case \"${_rq_query_rc:-99}\" in 1|2) ;; *) _rq_fail G6_XBPS_REMOVE_QUERY ;; esac",
                "_rq_marker G6_XBPS_REMOVE_OK",
                "rm -rf -- \"$_rq_root\"",
            ]
        )
    return "\n".join(lines)
