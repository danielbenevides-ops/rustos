"""Command-line interface for real QEMU runs and recorded-log validation."""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
from dataclasses import replace
from datetime import datetime, timezone
from pathlib import Path

from . import __version__
from .config import ConfigurationError, QemuConfig
from .guest import build_guest_script, gate_level
from .markers import (
    CONTROL_PATTERNS,
    DEFAULT_PATTERNS,
    FATAL_PATTERNS,
    compile_pattern,
    scan_log,
)
from .runner import run_acceptance, RunOptions


def _marker_override(value: str) -> tuple[str, str]:
    name, separator, pattern = value.partition("=")
    if not separator or not name or not pattern:
        raise argparse.ArgumentTypeError("marker override must be NAME=REGEX")
    if name not in set(DEFAULT_PATTERNS) | set(CONTROL_PATTERNS) | set(FATAL_PATTERNS):
        raise argparse.ArgumentTypeError(f"unknown marker name: {name}")
    try:
        compile_pattern(name, {name: pattern})
    except Exception as exc:
        raise argparse.ArgumentTypeError(f"invalid regex for {name}: {exc}") from exc
    return name, pattern


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Strict RUSTOS QEMU guest acceptance harness (G4/G5/G6, BIOS/UEFI)."
    )
    parser.add_argument("--version", action="version", version=__version__)
    parser.add_argument("--iso", type=Path, help="bootable RUSTOS ISO (required for a QEMU run)")
    parser.add_argument("--gate", default="G4", type=str.upper, choices=("G4", "G5", "G6"))
    parser.add_argument("--firmware", default="uefi", choices=("bios", "uefi", "both"))
    parser.add_argument("--qemu-binary", default="qemu-system-x86_64")
    parser.add_argument("--bios-path", type=Path)
    parser.add_argument("--ovmf-code", type=Path)
    parser.add_argument("--ovmf-vars", type=Path)
    parser.add_argument("--accel", default="auto", choices=("auto", "tcg", "kvm", "whpx", "hvf"))
    parser.add_argument("--cpu")
    parser.add_argument("--machine", default="q35")
    parser.add_argument("--memory", default="2G")
    parser.add_argument("--cpus", type=int, default=2)
    parser.add_argument("--network-device", default="virtio-net-pci")
    parser.add_argument("--qemu-arg", action="append", default=[], help="additional safe QEMU argument; repeatable")
    parser.add_argument("--timeout", type=float, default=300.0, help="overall deadline per firmware, seconds")
    parser.add_argument("--login-timeout", type=float, default=45.0)
    parser.add_argument("--login-username", default="root")
    parser.add_argument("--login-password-env", default="RUSTOS_QEMU_LOGIN_PASSWORD")
    parser.add_argument("--guest-script", type=Path, help="custom script injected after login instead of built-in checks")
    parser.add_argument("--xbps-package", help="package to really install/query/remove for G6")
    parser.add_argument("--xbps-repository", help="repository used only with a fresh isolated guest root for G6")
    parser.add_argument("--marker", action="append", type=_marker_override, default=[], metavar="NAME=REGEX")
    parser.add_argument("--artifact-dir", type=Path, default=Path("tests/qemu/artifacts/acceptance"))
    parser.add_argument("--run-id", help="artifact subdirectory name (default: UTC timestamp + PID)")
    parser.add_argument("--summary-json", type=Path, help="optional additional summary output path")
    parser.add_argument("--quiet-serial", action="store_true", help="capture serial without teeing it to stdout")
    parser.add_argument(
        "--validate-log",
        type=Path,
        metavar="SERIAL_LOG",
        help="only validate an existing recording; explicitly not a QEMU guest run",
    )
    return parser


def _write_json(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    temporary.replace(path)


def _validate_recorded_log(args: argparse.Namespace) -> int:
    if not args.validate_log.is_file():
        print(f"ERROR: serial log not found: {args.validate_log}", file=sys.stderr)
        return 2
    content = args.validate_log.read_text(encoding="utf-8", errors="replace")
    scan = scan_log(content, args.gate, dict(args.marker))
    payload = {
        "schema_version": 1,
        "kind": "recorded_log_validation",
        "guest_integration_executed": False,
        "source_log": str(args.validate_log),
        **scan.as_dict(),
    }
    summary = args.summary_json or args.artifact_dir / "log-validation.json"
    _write_json(summary, payload)
    if scan.ok:
        print(f"PASS recorded-log validation only ({args.gate}); NOT a QEMU guest run: {summary}")
        return 0
    print(f"FAIL recorded-log validation ({args.gate}): {summary}", file=sys.stderr)
    return 1


def _config_error(artifact_dir: Path, gate: str, firmware: str, message: str) -> dict:
    payload = {
        "schema_version": 1,
        "kind": "qemu_guest_acceptance",
        "status": "configuration_error",
        "passed": False,
        "guest_integration_executed": False,
        "gate": gate,
        "firmware": firmware,
        "reason": message,
        "serial_log": str(artifact_dir / "serial.log"),
    }
    _write_json(artifact_dir / "result.json", payload)
    return payload


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if args.validate_log:
            return _validate_recorded_log(args)
        if not args.iso:
            print("ERROR: --iso is required unless --validate-log is used", file=sys.stderr)
            return 2
        gate_level(args.gate)
        if args.timeout <= 0 or args.login_timeout <= 0:
            raise ConfigurationError("timeouts must be positive")
        if any(char in args.login_username for char in "\r\n"):
            raise ConfigurationError("login username must be one line")
        login_password = os.environ.get(args.login_password_env)
        if login_password and any(char in login_password for char in "\r\n"):
            raise ConfigurationError("login password environment value must be one line")
        if args.guest_script:
            if not args.guest_script.is_file():
                raise ConfigurationError(f"guest script not found: {args.guest_script}")
            guest_script = args.guest_script.read_text(encoding="utf-8")
        else:
            guest_script = build_guest_script(
                args.gate,
                xbps_package=args.xbps_package,
                xbps_repository=args.xbps_repository,
            )
    except (ConfigurationError, ValueError, OSError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 2

    run_id = args.run_id or datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S") + f"-{os.getpid()}"
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,127}", run_id):
        print("ERROR: --run-id must be a non-empty path-safe name", file=sys.stderr)
        return 2
    run_root = args.artifact_dir / run_id
    base = QemuConfig(
        iso=args.iso,
        qemu_binary=args.qemu_binary,
        bios_path=args.bios_path,
        ovmf_code=args.ovmf_code,
        ovmf_vars=args.ovmf_vars,
        accelerator=args.accel,
        cpu=args.cpu,
        machine=args.machine,
        memory=args.memory,
        cpus=args.cpus,
        network_device=args.network_device,
        extra_args=tuple(args.qemu_arg),
    )
    firmwares = ("bios", "uefi") if args.firmware == "both" else (args.firmware,)
    results: list[dict] = []
    exit_code = 0
    for firmware in firmwares:
        destination = run_root / firmware
        options = RunOptions(
            gate=args.gate,
            timeout=args.timeout,
            login_timeout=args.login_timeout,
            login_username=args.login_username,
            login_password=login_password,
            guest_script=guest_script,
            marker_overrides=dict(args.marker),
            echo_serial=not args.quiet_serial,
        )
        try:
            outcome = run_acceptance(replace(base, firmware=firmware), options, destination)
            payload = outcome.as_dict()
            payload["guest_integration_executed"] = True
            _write_json(destination / "result.json", payload)
            results.append(payload)
            print(
                f"{'PASS' if outcome.passed else 'FAIL'} {firmware} {args.gate}: "
                f"{outcome.reason}; result={destination / 'result.json'}"
            )
            if not outcome.passed:
                exit_code = max(exit_code, 1)
        except ConfigurationError as exc:
            payload = _config_error(destination, args.gate, firmware, str(exc))
            results.append(payload)
            print(f"ERROR {firmware}: {exc}", file=sys.stderr)
            exit_code = 2
        except KeyboardInterrupt:
            print("Interrupted; QEMU cleanup was requested", file=sys.stderr)
            return 130
        except Exception as exc:
            payload = _config_error(
                destination, args.gate, firmware, f"internal error: {type(exc).__name__}: {exc}"
            )
            payload["status"] = "internal_error"
            _write_json(destination / "result.json", payload)
            results.append(payload)
            print(f"INTERNAL ERROR {firmware}: {type(exc).__name__}: {exc}", file=sys.stderr)
            exit_code = 3

    summary = {
        "schema_version": 1,
        "kind": "qemu_acceptance_summary",
        "run_id": run_id,
        "gate": args.gate,
        "status": "passed" if exit_code == 0 else "failed",
        "passed": exit_code == 0,
        "guest_integration_executed": any(
            item.get("guest_integration_executed", False) for item in results
        ),
        "g7_passed": len(results) == 2 and all(item.get("passed") for item in results),
        "results": results,
    }
    summary_path = args.summary_json or run_root / "summary.json"
    _write_json(summary_path, summary)
    print(f"Summary: {summary_path}")
    return exit_code
